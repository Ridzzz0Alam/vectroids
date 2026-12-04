//! Browser keyboard events → core [`Action`] edges for the physics thread.
//!
//! Unlike most terminals, the webview reports real key-up events, so there is no "hold for a
//! while" fallback here (compare `vectroids-tui/src/keys.rs`). Keys are matched by physical
//! [`Code`] (position on the keyboard), so WASD stays in place on AZERTY or Dvorak layouts.

use std::fmt;

use dioxus::html::Code;
use vectroids_core::{Action, Scene};

/// Local newtype around the webview's key code, so we may implement `TryFrom` for it (orphan rule).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(pub Code);

/// Error for a key that has no game action bound to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnboundKey(pub Code);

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
            Code::ArrowLeft | Code::KeyA => Action::RotateLeft,
            Code::ArrowRight | Code::KeyD => Action::RotateRight,
            Code::ArrowUp | Code::KeyW => Action::Thrust,
            Code::ArrowDown | Code::KeyS => Action::Reverse,
            Code::Space => Action::Fire,
            Code::ShiftLeft | Code::ShiftRight | Code::KeyH => Action::Hyperspace,
            Code::KeyP => Action::Pause,
            Code::Escape | Code::KeyQ => Action::Quit,
            Code::Enter | Code::NumpadEnter => Action::Confirm,
            Code::KeyF => Action::ToggleFps,
            _ => return Err(UnboundKey(code)),
        };
        Ok(action)
    }
}

/// What a Quit key (Esc or Q) does on the current screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuitKey {
    /// Open the pause menu, or close it again.
    TogglePause,
    /// Close the window.
    Quit,
    /// Nothing (e.g. while respawning, so a stray Esc can't throw a game away).
    Ignore,
}

/// Esc and Q never end a running game at once: during play they open the pause menu, where
/// Esc resumes and Q quits. Outside a game (title, table, game over) they quit.
#[must_use]
pub fn quit_key(scene: &Scene, code: Code) -> QuitKey {
    match scene {
        Scene::Playing => QuitKey::TogglePause,
        Scene::Paused if code == Code::Escape => QuitKey::TogglePause,
        Scene::Paused => QuitKey::Quit,
        Scene::LifeLost { .. }
        | Scene::GameOver {
            enter_name: Some(_),
        } => QuitKey::Ignore,
        Scene::Title | Scene::HighScores | Scene::GameOver { enter_name: None } => QuitKey::Quit,
    }
}

/// Which bound keys are down, turning raw key events into clean action edges.
///
/// Auto-repeat keydowns are dropped (the key is already down), and an action bound to two keys
/// (e.g. `←` and `A`) only goes up when the last of them is released.
#[derive(Clone, Debug, Default)]
pub struct HeldKeys {
    /// Bound keys currently down, each with the action it maps to.
    down: Vec<(Code, Action)>,
}

impl HeldKeys {
    /// No keys down.
    pub fn new() -> Self {
        Self::default()
    }

    /// A keydown: returns the action that just went down, or `None` for an unbound key, an
    /// auto-repeat, or an action another key already holds.
    pub fn press(&mut self, code: Code) -> Option<Action> {
        let action = Action::try_from(Key(code)).ok()?;
        if self.down.iter().any(|&(c, _)| c == code) {
            return None;
        }
        let already_held = self.is_held(action);
        self.down.push((code, action));
        (!already_held).then_some(action)
    }

    /// A keyup: returns the action that just went up, or `None` if another key still holds it
    /// (or the key was never down, e.g. it was pressed before the window had focus).
    pub fn release(&mut self, code: Code) -> Option<Action> {
        let i = self.down.iter().position(|&(c, _)| c == code)?;
        let (_, action) = self.down.swap_remove(i);
        (!self.is_held(action)).then_some(action)
    }

    /// Lets go of every key (the window lost focus, so key-ups would never arrive) and returns
    /// each action that was held, once.
    pub fn release_all(&mut self) -> Vec<Action> {
        let mut released: Vec<Action> = Vec::new();
        for (_, action) in self.down.drain(..) {
            if !released.contains(&action) {
                released.push(action);
            }
        }
        released
    }

    /// True while any key bound to `action` is down.
    pub fn is_held(&self, action: Action) -> bool {
        self.down.iter().any(|&(_, a)| a == action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esc_opens_and_closes_the_pause_menu_instead_of_quitting_a_game() {
        assert_eq!(
            quit_key(&Scene::Playing, Code::Escape),
            QuitKey::TogglePause
        );
        assert_eq!(quit_key(&Scene::Playing, Code::KeyQ), QuitKey::TogglePause);
        assert_eq!(quit_key(&Scene::Paused, Code::Escape), QuitKey::TogglePause);
        assert_eq!(quit_key(&Scene::Paused, Code::KeyQ), QuitKey::Quit);
    }

    #[test]
    fn esc_quits_outside_a_game_and_does_nothing_mid_respawn_or_name_entry() {
        assert_eq!(quit_key(&Scene::Title, Code::Escape), QuitKey::Quit);
        assert_eq!(quit_key(&Scene::HighScores, Code::KeyQ), QuitKey::Quit);
        let over = Scene::GameOver { enter_name: None };
        assert_eq!(quit_key(&over, Code::Escape), QuitKey::Quit);
        let respawn = Scene::LifeLost { timer: 1.0 };
        assert_eq!(quit_key(&respawn, Code::Escape), QuitKey::Ignore);
        let naming = Scene::GameOver {
            enter_name: Some(String::new()),
        };
        assert_eq!(quit_key(&naming, Code::Escape), QuitKey::Ignore);
    }

    #[test]
    fn arrows_wasd_and_space_map_to_flight_actions() {
        let cases = [
            (Code::ArrowLeft, Action::RotateLeft),
            (Code::KeyA, Action::RotateLeft),
            (Code::ArrowRight, Action::RotateRight),
            (Code::KeyD, Action::RotateRight),
            (Code::ArrowUp, Action::Thrust),
            (Code::KeyW, Action::Thrust),
            (Code::ArrowDown, Action::Reverse),
            (Code::KeyS, Action::Reverse),
            (Code::Space, Action::Fire),
            (Code::ShiftLeft, Action::Hyperspace),
            (Code::ShiftRight, Action::Hyperspace),
            (Code::KeyH, Action::Hyperspace),
            (Code::KeyP, Action::Pause),
            (Code::Escape, Action::Quit),
            (Code::KeyQ, Action::Quit),
            (Code::Enter, Action::Confirm),
            (Code::KeyF, Action::ToggleFps),
        ];
        for (code, action) in cases {
            assert_eq!(Action::try_from(Key(code)), Ok(action), "{code}");
        }
    }

    #[test]
    fn unbound_key_is_an_error_naming_the_key() {
        let err = Action::try_from(Key(Code::KeyZ)).unwrap_err();
        assert_eq!(err, UnboundKey(Code::KeyZ));
        assert!(err.to_string().contains("KeyZ"));
    }

    #[test]
    fn press_then_release_gives_one_down_and_one_up_edge() {
        let mut keys = HeldKeys::new();
        assert_eq!(keys.press(Code::Space), Some(Action::Fire));
        assert!(keys.is_held(Action::Fire));
        assert_eq!(keys.release(Code::Space), Some(Action::Fire));
        assert!(!keys.is_held(Action::Fire));
    }

    #[test]
    fn auto_repeat_keydowns_are_ignored() {
        let mut keys = HeldKeys::new();
        assert_eq!(keys.press(Code::ArrowUp), Some(Action::Thrust));
        assert_eq!(keys.press(Code::ArrowUp), None);
        assert_eq!(keys.press(Code::ArrowUp), None);
        assert_eq!(keys.release(Code::ArrowUp), Some(Action::Thrust));
    }

    #[test]
    fn action_on_two_keys_stays_held_until_both_are_up() {
        let mut keys = HeldKeys::new();
        assert_eq!(keys.press(Code::ArrowLeft), Some(Action::RotateLeft));
        assert_eq!(keys.press(Code::KeyA), None);
        assert_eq!(keys.release(Code::ArrowLeft), None);
        assert!(keys.is_held(Action::RotateLeft));
        assert_eq!(keys.release(Code::KeyA), Some(Action::RotateLeft));
    }

    #[test]
    fn unbound_and_unknown_keys_produce_no_edges() {
        let mut keys = HeldKeys::new();
        assert_eq!(keys.press(Code::KeyZ), None);
        assert_eq!(keys.release(Code::KeyZ), None);
        // Released without a press we saw (pressed before the window had focus).
        assert_eq!(keys.release(Code::Space), None);
    }

    #[test]
    fn release_all_reports_each_held_action_once() {
        let mut keys = HeldKeys::new();
        keys.press(Code::ArrowUp);
        keys.press(Code::ArrowLeft);
        keys.press(Code::KeyA);
        let mut released = keys.release_all();
        released.sort_by_key(|a| Action::ALL.iter().position(|b| b == a));
        assert_eq!(released, vec![Action::RotateLeft, Action::Thrust]);
        assert!(!keys.is_held(Action::Thrust));
        assert_eq!(keys.press(Code::ArrowUp), Some(Action::Thrust));
    }
}
