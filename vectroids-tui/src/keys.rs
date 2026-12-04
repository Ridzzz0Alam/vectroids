//! Terminal keyboard → core [`Action`] translation, including the key-release fallback (§3.7).

use std::{
    fmt, io,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use crossterm::{
    event::{
        Event, KeyCode, KeyEventKind, KeyModifiers, KeyboardEnhancementFlags, ModifierKeyCode,
        PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    },
    execute, terminal,
};
use vectroids_core::{Action, InputState};

/// How long a key stays held after its first press when the terminal sends no releases.
/// Longer than [`REPEAT_HOLD`] to bridge the OS auto-repeat delay before the first repeat.
const INITIAL_HOLD: Duration = Duration::from_millis(250);
/// How long a key stays held after each auto-repeat when the terminal sends no releases.
const REPEAT_HOLD: Duration = Duration::from_millis(120);

/// Local newtype around crossterm's key code, so we may implement `TryFrom` for it (orphan rule).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(pub KeyCode);

/// Error for a key that has no game action bound to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnboundKey(pub KeyCode);

impl fmt::Display for UnboundKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no action is bound to key {}", self.0)
    }
}

impl std::error::Error for UnboundKey {}

impl TryFrom<Key> for Action {
    type Error = UnboundKey;

    fn try_from(Key(code): Key) -> Result<Self, Self::Error> {
        let action = match code {
            KeyCode::Left => Action::RotateLeft,
            KeyCode::Right => Action::RotateRight,
            KeyCode::Up => Action::Thrust,
            KeyCode::Down => Action::Reverse,
            KeyCode::Enter => Action::Confirm,
            KeyCode::Esc => Action::Quit,
            KeyCode::Modifier(ModifierKeyCode::LeftShift | ModifierKeyCode::RightShift) => {
                Action::Hyperspace
            }
            KeyCode::Char(c) => match c.to_ascii_lowercase() {
                'a' => Action::RotateLeft,
                'd' => Action::RotateRight,
                'w' => Action::Thrust,
                's' => Action::Reverse,
                ' ' => Action::Fire,
                'h' => Action::Hyperspace,
                'p' => Action::Pause,
                'q' => Action::Quit,
                'f' => Action::ToggleFps,
                _ => return Err(UnboundKey(code)),
            },
            _ => return Err(UnboundKey(code)),
        };
        Ok(action)
    }
}

/// Whether the terminal tells us when keys are released.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseMode {
    /// Real release events arrive (kitty protocol, or the Windows console).
    Reported,
    /// No releases: a key counts as held for a short time after its last press/repeat.
    Timed,
}

/// Whether our keyboard enhancement flags are currently pushed. Global so the panic hook can pop
/// them too, and so they are popped exactly once whichever path (drop or panic) gets there first.
static FLAGS_PUSHED: AtomicBool = AtomicBool::new(false);

/// Pops the keyboard enhancement flags if they are still pushed. Safe to call any number of times;
/// call it before leaving the alternate screen (kitty keeps a separate flag stack per screen).
pub fn pop_enhancement_flags() {
    if FLAGS_PUSHED.swap(false, Ordering::SeqCst) {
        // Nothing useful to do if this fails while shutting down.
        let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags);
    }
}

/// Pops the keyboard enhancement flags again when dropped (also during a panic unwind).
pub struct EnhancementGuard;

impl Drop for EnhancementGuard {
    fn drop(&mut self) {
        pop_enhancement_flags();
    }
}

/// Turns on key-release reporting where the terminal supports it and reports the resulting mode.
///
/// Call after the terminal is in raw mode. The Windows console always reports releases.
pub fn enable_release_events() -> (EnhancementGuard, ReleaseMode) {
    let supported = terminal::supports_keyboard_enhancement().unwrap_or(false);
    let pushed = supported
        && execute!(
            io::stdout(),
            PushKeyboardEnhancementFlags(
                KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                    | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
            )
        )
        .is_ok();
    FLAGS_PUSHED.store(pushed, Ordering::SeqCst);
    let mode = if pushed || cfg!(windows) {
        ReleaseMode::Reported
    } else {
        ReleaseMode::Timed
    };
    (EnhancementGuard, mode)
}

/// Turns terminal events into an [`InputState`], handling both release modes.
pub struct Keyboard {
    mode: ReleaseMode,
    input: InputState,
    /// When each action (indexed like [`Action::ALL`]) times out in [`ReleaseMode::Timed`].
    deadlines: [Option<Instant>; Action::COUNT],
}

impl Keyboard {
    /// A keyboard with nothing held.
    pub fn new(mode: ReleaseMode) -> Self {
        Self {
            mode,
            input: InputState::new(),
            deadlines: [None; Action::COUNT],
        }
    }

    /// The current input, to pass to the game's `step`.
    pub fn input(&self) -> &InputState {
        &self.input
    }

    /// Clears one-shot presses; call after each physics step.
    pub fn end_step(&mut self) {
        self.input.end_step();
    }

    /// Feeds one terminal event received at `now`. Unbound keys and other events are ignored.
    pub fn handle_event(&mut self, event: &Event, now: Instant) {
        match event {
            // Raw mode turns Ctrl+C into an ordinary key, so treat it as Quit ourselves.
            Event::Key(key)
                if key.code == KeyCode::Char('c')
                    && key.modifiers.contains(KeyModifiers::CONTROL)
                    && key.kind != KeyEventKind::Release =>
            {
                self.handle_key(Action::Quit, key.kind, now);
            }
            Event::Key(key) => {
                if let Ok(action) = Action::try_from(Key(key.code)) {
                    self.handle_key(action, key.kind, now);
                }
            }
            Event::FocusLost => {
                self.input.release_all();
                self.deadlines = [None; Action::COUNT];
            }
            _ => {}
        }
    }

    /// In [`ReleaseMode::Timed`], releases keys whose hold time ran out before `now`,
    /// returning what was released so the physics thread can be told a key went up.
    pub fn expire(&mut self, now: Instant) -> Vec<Action> {
        let mut released = Vec::new();
        for (action, deadline) in Action::ALL.into_iter().zip(self.deadlines.iter_mut()) {
            if deadline.is_some_and(|d| now >= d) {
                *deadline = None;
                self.input.release(action);
                released.push(action);
            }
        }
        released
    }

    fn handle_key(&mut self, action: Action, kind: KeyEventKind, now: Instant) {
        let slot = Action::ALL.iter().position(|a| *a == action);
        match kind {
            KeyEventKind::Release => {
                // A real release proves the terminal reports them: stop guessing from timers.
                self.mode = ReleaseMode::Reported;
                self.deadlines = [None; Action::COUNT];
                self.input.release(action);
            }
            KeyEventKind::Press | KeyEventKind::Repeat => {
                if let (ReleaseMode::Timed, Some(i)) = (self.mode, slot) {
                    let hold = if self.input.is_held(action) {
                        REPEAT_HOLD
                    } else {
                        INITIAL_HOLD
                    };
                    self.deadlines[i] = Some(now + hold);
                }
                self.input.press(action);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyEvent, KeyModifiers};

    use super::*;

    fn key(code: KeyCode, kind: KeyEventKind) -> Event {
        Event::Key(KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind))
    }

    #[test]
    fn default_keys_map_to_actions() {
        let cases = [
            (KeyCode::Left, Action::RotateLeft),
            (KeyCode::Char('a'), Action::RotateLeft),
            (KeyCode::Right, Action::RotateRight),
            (KeyCode::Char('D'), Action::RotateRight),
            (KeyCode::Up, Action::Thrust),
            (KeyCode::Char('w'), Action::Thrust),
            (KeyCode::Down, Action::Reverse),
            (KeyCode::Char('S'), Action::Reverse),
            (KeyCode::Char(' '), Action::Fire),
            (KeyCode::Char('h'), Action::Hyperspace),
            (
                KeyCode::Modifier(ModifierKeyCode::LeftShift),
                Action::Hyperspace,
            ),
            (KeyCode::Char('p'), Action::Pause),
            (KeyCode::Esc, Action::Quit),
            (KeyCode::Char('Q'), Action::Quit),
            (KeyCode::Char('f'), Action::ToggleFps),
            (KeyCode::Char('F'), Action::ToggleFps),
            (KeyCode::Enter, Action::Confirm),
        ];
        for (code, expected) in cases {
            assert_eq!(Action::try_from(Key(code)), Ok(expected), "{code:?}");
        }
    }

    #[test]
    fn unknown_key_is_unbound_error() {
        let result = Action::try_from(Key(KeyCode::Char('z')));
        assert_eq!(result, Err(UnboundKey(KeyCode::Char('z'))));
        assert!(Action::try_from(Key(KeyCode::F(5))).is_err());
    }

    #[test]
    fn quit_press_is_seen_but_quit_release_is_not_a_press() {
        let now = Instant::now();
        let mut keyboard = Keyboard::new(ReleaseMode::Reported);
        keyboard.handle_event(&key(KeyCode::Esc, KeyEventKind::Release), now);
        assert!(!keyboard.input().was_pressed(Action::Quit));

        keyboard.handle_event(&key(KeyCode::Esc, KeyEventKind::Press), now);
        assert!(keyboard.input().was_pressed(Action::Quit));
    }

    #[test]
    fn reported_mode_holds_until_release() {
        let t0 = Instant::now();
        let mut keyboard = Keyboard::new(ReleaseMode::Reported);
        keyboard.handle_event(&key(KeyCode::Up, KeyEventKind::Press), t0);
        keyboard.expire(t0 + Duration::from_secs(5));
        assert!(keyboard.input().is_held(Action::Thrust));

        keyboard.handle_event(&key(KeyCode::Up, KeyEventKind::Release), t0);
        assert!(!keyboard.input().is_held(Action::Thrust));
    }

    #[test]
    fn timed_mode_releases_after_initial_hold() {
        let t0 = Instant::now();
        let mut keyboard = Keyboard::new(ReleaseMode::Timed);
        keyboard.handle_event(&key(KeyCode::Up, KeyEventKind::Press), t0);

        keyboard.expire(t0 + INITIAL_HOLD - Duration::from_millis(1));
        assert!(keyboard.input().is_held(Action::Thrust));
        let released = keyboard.expire(t0 + INITIAL_HOLD);
        assert_eq!(released, vec![Action::Thrust]);
        assert!(!keyboard.input().is_held(Action::Thrust));
    }

    #[test]
    fn timed_mode_repeats_keep_key_held_without_new_presses() {
        let t0 = Instant::now();
        let mut keyboard = Keyboard::new(ReleaseMode::Timed);
        keyboard.handle_event(&key(KeyCode::Char(' '), KeyEventKind::Press), t0);
        keyboard.end_step();

        let mut t = t0;
        for _ in 0..10 {
            t += Duration::from_millis(30);
            keyboard.handle_event(&key(KeyCode::Char(' '), KeyEventKind::Press), t);
            keyboard.expire(t);
            assert!(keyboard.input().is_held(Action::Fire));
            assert!(!keyboard.input().was_pressed(Action::Fire));
        }

        keyboard.expire(t + REPEAT_HOLD);
        assert!(!keyboard.input().is_held(Action::Fire));
    }

    #[test]
    fn a_release_event_switches_timed_mode_to_reported() {
        let t0 = Instant::now();
        let mut keyboard = Keyboard::new(ReleaseMode::Timed);
        keyboard.handle_event(&key(KeyCode::Left, KeyEventKind::Release), t0);
        keyboard.handle_event(&key(KeyCode::Left, KeyEventKind::Press), t0);

        keyboard.expire(t0 + Duration::from_secs(1));
        assert!(keyboard.input().is_held(Action::RotateLeft));
    }

    #[test]
    fn focus_lost_releases_everything() {
        let t0 = Instant::now();
        let mut keyboard = Keyboard::new(ReleaseMode::Reported);
        keyboard.handle_event(&key(KeyCode::Up, KeyEventKind::Press), t0);
        keyboard.handle_event(&key(KeyCode::Left, KeyEventKind::Press), t0);
        keyboard.handle_event(&Event::FocusLost, t0);

        assert_eq!(keyboard.input().held_actions().count(), 0);
    }

    #[test]
    fn ctrl_c_quits_but_plain_c_does_not() {
        let mut keyboard = Keyboard::new(ReleaseMode::Reported);
        keyboard.handle_event(
            &key(KeyCode::Char('c'), KeyEventKind::Press),
            Instant::now(),
        );
        assert!(!keyboard.input().was_pressed(Action::Quit));

        let ctrl_c = KeyEvent::new_with_kind(
            KeyCode::Char('c'),
            KeyModifiers::CONTROL,
            KeyEventKind::Press,
        );
        keyboard.handle_event(&Event::Key(ctrl_c), Instant::now());
        assert!(keyboard.input().was_pressed(Action::Quit));
    }

    #[test]
    fn popping_enhancement_flags_twice_is_harmless() {
        pop_enhancement_flags();
        pop_enhancement_flags();
        assert!(!FLAGS_PUSHED.load(Ordering::SeqCst));
    }

    #[test]
    fn unbound_keys_and_resizes_are_ignored() {
        let t0 = Instant::now();
        let mut keyboard = Keyboard::new(ReleaseMode::Reported);
        keyboard.handle_event(&key(KeyCode::Char('z'), KeyEventKind::Press), t0);
        keyboard.handle_event(&Event::Resize(80, 24), t0);

        assert_eq!(keyboard.input(), &InputState::new());
    }
}
