use std::{
    io,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crossterm::{
    event,
    event::{Event, KeyEventKind},
};
use ratatui::{DefaultTerminal, Frame};
use vectroids_core::{Action, GameState, HighScores, InputState, config};

use crate::{
    draw, hud,
    keys::{self, Key, Keyboard, ReleaseMode},
    physics::{self, PhysicsThread, Snapshot},
    screens,
};

/// The high-score table, next to where the game is started.
const SCORES_FILE: &str = "scores.txt";
/// Longest a frame waits before redrawing (~60 FPS).
const FRAME_DURATION: Duration = Duration::from_micros(16_667);

/// Initialises the terminal, runs the app, and always restores the terminal afterwards:
/// on a normal exit, on an I/O error, and on a panic (via the hooks installed here).
pub fn run() -> io::Result<()> {
    // `try_init` installs ratatui's panic hook (restore, then report) and returns setup errors
    // instead of panicking like `ratatui::init` would. Undo a half-finished setup on error.
    let mut terminal = match ratatui::try_init() {
        Ok(terminal) => terminal,
        Err(err) => {
            ratatui::restore();
            return Err(err);
        }
    };
    let (enhancement, release_mode) = keys::enable_release_events();
    pop_flags_on_panic();
    let result = run_loop(&mut terminal, release_mode);
    drop(enhancement);
    ratatui::restore();
    result
}

/// Chains a panic hook that pops the keyboard flags *before* ratatui's hook leaves the alternate
/// screen, so a panic can't leave the shell with key-release reporting still switched on.
fn pop_flags_on_panic() {
    let restore_and_report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        keys::pop_enhancement_flags();
        restore_and_report(info);
    }));
}

fn run_loop(terminal: &mut DefaultTerminal, release_mode: ReleaseMode) -> io::Result<()> {
    let mut fps = FpsCounter::new(Instant::now());
    let mut keyboard = Keyboard::new(release_mode);
    let mut show_fps = true;
    // Difficulty sets saucer frequency; starfield/theme wait for the A2 settings panel.
    let (settings, config_warning) = config::load(config::CONFIG_FILE);
    let mut game = GameState::title(clock_seed());
    game.difficulty = settings.difficulty;
    let mut notice = load_scores(&mut game);
    if let Some(error) = config_warning {
        push_notice(&mut notice, format!("config: {error}"));
    }
    // The core runs unchanged on its own thread (Phase 9.2); this loop only draws.
    let physics = PhysicsThread::spawn(game)?;

    loop {
        let frame_started = Instant::now();

        while event::poll(Duration::ZERO)? {
            let event = event::read()?;
            keyboard.handle_event(&event, Instant::now());
            // Forward every key edge to the thread: it owns its own input state.
            if let Event::Key(key) = &event
                && let Ok(action) = Action::try_from(Key(key.code))
            {
                let down = key.kind != KeyEventKind::Release;
                physics.send(physics::Cmd::Input(action, down));
            }
        }
        let now = Instant::now();
        // Timed mode: the thread learns that a key "came up" when its hold ran out.
        for action in keyboard.expire(now) {
            physics.send(physics::Cmd::Input(action, false));
        }
        if keyboard.input().was_pressed(Action::Quit) {
            // Stop and join the thread, then write a table it finished in its last steps.
            if let Some(scores) = physics.finish() {
                let _ = scores.save(SCORES_FILE); // quitting: no screen left to report it on
            }
            return Ok(());
        }
        if toggles_fps(keyboard.input()) {
            show_fps = !show_fps;
        }
        keyboard.end_step();

        if let Some(scores) = physics.take_scores_to_save()
            && let Err(err) = scores.save(SCORES_FILE)
        {
            notice = Some(format!("could not save scores: {err}"));
        }

        // Copy the frame out so terminal I/O never holds the lock the physics thread swaps under.
        let snapshot = physics.snapshot().clone();
        terminal.draw(|frame| {
            render_frame(frame, &snapshot, notice.as_deref(), fps.value(), show_fps);
        })?;
        fps.record(Instant::now());

        std::thread::sleep(FRAME_DURATION.saturating_sub(frame_started.elapsed()));
    }
}

/// Draws one whole frame from the snapshot: the playfield, then any scene overlay on top.
fn render_frame(
    frame: &mut Frame,
    snapshot: &Snapshot,
    notice: Option<&str>,
    fps: f32,
    show_fps: bool,
) {
    draw::render(frame, &snapshot.cmds, snapshot.shake);
    hud::render(frame, snapshot, fps, show_fps);
    screens::render(frame, snapshot, notice);
}

/// Loads `scores.txt` into `game`; on error keeps a fresh table and returns the message to show.
fn load_scores(game: &mut GameState) -> Option<String> {
    match HighScores::load(SCORES_FILE) {
        Ok(scores) => {
            game.high_scores = scores;
            None
        }
        Err(err) => Some(format!("{err}; starting a fresh table")),
    }
}

/// Joins `message` onto whatever notices are already collected.
fn push_notice(notice: &mut Option<String>, message: String) {
    match notice {
        Some(existing) => *existing = format!("{existing}  {message}"),
        None => *notice = Some(message),
    }
}

/// True if F should flip the FPS readout this frame. Each frame's `end_step` clears the
/// one-shot press, so a single F press toggles exactly once even when frames run no physics
/// (the thread steps, this loop does not) and even in the presence of auto-repeat.
fn toggles_fps(input: &InputState) -> bool {
    input.was_pressed(Action::ToggleFps)
}

/// A different seed each run; the front-end may read the clock, the core may not.
fn clock_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64)
}

struct FpsCounter {
    sample_started: Instant,
    frames: u32,
    value: f32,
}

impl FpsCounter {
    fn new(now: Instant) -> Self {
        Self {
            sample_started: now,
            frames: 0,
            value: 0.0,
        }
    }

    fn value(&self) -> f32 {
        self.value
    }

    fn record(&mut self, now: Instant) {
        self.frames += 1;
        let elapsed = now.duration_since(self.sample_started);
        if elapsed >= Duration::from_secs(1) {
            self.value = self.frames as f32 / elapsed.as_secs_f32();
            self.frames = 0;
            self.sample_started = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend, layout::Rect};
    use vectroids_core::Scene;

    use super::*;

    #[test]
    fn one_fps_press_toggles_once_across_many_frames() {
        let mut input = InputState::new();
        input.press(Action::ToggleFps);
        let mut toggles = 0;
        // Frames pass with no physics in between; each frame still ends a step.
        for _ in 0..5 {
            toggles += u8::from(toggles_fps(&input));
            input.end_step();
        }
        assert_eq!(toggles, 1);
    }

    /// Every scene, including a qualifying game over with name entry, as snapshots.
    fn every_snapshot() -> Vec<Snapshot> {
        let mut snapshots = Vec::new();
        for scene in [
            Scene::Title,
            Scene::HighScores,
            Scene::Playing,
            Scene::Paused,
            Scene::LifeLost { timer: 1.0 },
            Scene::GameOver { enter_name: None },
            Scene::GameOver {
                enter_name: Some("AB".to_string()),
            },
        ] {
            let mut game = GameState::new(7);
            game.scene = scene;
            snapshots.push(Snapshot::of(&game, 0));
        }
        snapshots
    }

    #[test]
    fn rendering_never_panics_at_any_terminal_size() {
        let sizes = [
            (0, 0),
            (1, 1),
            (2, 1),
            (1, 3),
            (5, 2),
            (20, 4),
            (80, 24),
            (300, 90),
        ];
        for (width, height) in sizes {
            for snapshot in every_snapshot() {
                let mut terminal = Terminal::new(TestBackend::new(width, height))
                    .unwrap_or_else(|err| match err {});
                terminal
                    .draw(|frame| render_frame(frame, &snapshot, Some("a long notice"), 60.0, true))
                    .unwrap_or_else(|err| match err {});
            }
        }
    }

    #[test]
    fn resizing_between_frames_never_panics() {
        let mut terminal =
            Terminal::new(TestBackend::new(80, 24)).unwrap_or_else(|err| match err {});
        for (i, (width, height)) in [(80, 24), (3, 1), (0, 0), (200, 60), (1, 40)]
            .into_iter()
            .enumerate()
        {
            terminal.backend_mut().resize(width, height);
            terminal
                .resize(Rect::new(0, 0, width, height))
                .unwrap_or_else(|err| match err {});
            let snapshot = &every_snapshot()[i];
            terminal
                .draw(|frame| render_frame(frame, snapshot, None, 30.0, false))
                .unwrap_or_else(|err| match err {});
        }
    }

    #[test]
    fn fps_counter_averages_frames_over_each_sample() {
        let started = Instant::now();
        let mut counter = FpsCounter::new(started);

        for _ in 0..59 {
            counter.record(started);
        }
        assert_eq!(counter.value(), 0.0);

        counter.record(started + Duration::from_secs(1));
        assert_eq!(counter.value(), 60.0);
    }
}
