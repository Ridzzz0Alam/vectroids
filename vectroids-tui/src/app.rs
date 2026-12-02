use std::{
    io,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crossterm::event;
use ratatui::{DefaultTerminal, Frame};
use vectroids_core::{
    Action, DT, DrawCmd, GameState, HighScores, InputState, config, draw_list, hud_draw_list,
    shake_offset,
};

use crate::{
    draw, hud,
    keys::{self, Keyboard, ReleaseMode},
    screens,
};

const STEP: Duration = Duration::from_nanos(8_333_333);
const MAX_ELAPSED: Duration = Duration::from_millis(250);
const FRAME_DURATION: Duration = Duration::from_micros(16_667);
/// The high-score table, next to where the game is started.
const SCORES_FILE: &str = "scores.txt";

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
    let mut fixed_step = FixedStepAccumulator::default();
    let mut previous = Instant::now();
    let mut fps = FpsCounter::new(previous);
    let mut game = GameState::title(clock_seed());
    let mut keyboard = Keyboard::new(release_mode);
    let mut show_fps = true;
    // Difficulty sets saucer frequency; starfield/theme wait for the A2 settings panel.
    let (settings, config_warning) = config::load(config::CONFIG_FILE);
    game.difficulty = settings.difficulty;
    let mut notice = load_scores(&mut game);
    if let Some(error) = config_warning {
        push_notice(&mut notice, format!("config: {error}"));
    }

    loop {
        let frame_started = Instant::now();

        while event::poll(Duration::ZERO)? {
            keyboard.handle_event(&event::read()?, Instant::now());
        }
        let now = Instant::now();
        keyboard.expire(now);
        if keyboard.input().was_pressed(Action::Quit) {
            return Ok(());
        }

        let steps = fixed_step.advance(now.duration_since(previous));
        previous = now;
        if toggles_fps(keyboard.input(), steps) {
            show_fps = !show_fps;
        }
        for _ in 0..steps {
            game.step(DT, keyboard.input());
            keyboard.end_step();
        }
        if let Some(scores) = game.take_scores_to_save()
            && let Err(err) = scores.save(SCORES_FILE)
        {
            notice = Some(format!("could not save scores: {err}"));
        }

        let mut draw_cmds = draw_list(&game);
        // Vector-font score/title last, so it stays on top in shared Braille cells.
        draw_cmds.extend(hud_draw_list(&game));

        terminal.draw(|frame| {
            render_frame(
                frame,
                &game,
                &draw_cmds,
                notice.as_deref(),
                fps.value(),
                show_fps,
            );
        })?;
        fps.record(Instant::now());

        std::thread::sleep(FRAME_DURATION.saturating_sub(frame_started.elapsed()));
    }
}

/// Draws one whole frame: the playfield, then the HUD, then any scene overlay on top.
fn render_frame(
    frame: &mut Frame,
    game: &GameState,
    draw_cmds: &[DrawCmd],
    notice: Option<&str>,
    fps: f32,
    show_fps: bool,
) {
    draw::render(frame, draw_cmds, shake_offset(game));
    hud::render(frame, game, fps, show_fps);
    screens::render(frame, game, notice);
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

/// True if F should flip the FPS readout this frame. A press stays "pressed" until a physics
/// step clears it, so only frames that run a step count it; otherwise one press would toggle
/// on every frame until the next step and could cancel itself out.
fn toggles_fps(input: &InputState, steps: u32) -> bool {
    steps > 0 && input.was_pressed(Action::ToggleFps)
}

/// A different seed each run; the front-end may read the clock, the core may not.
fn clock_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64)
}

#[derive(Default)]
struct FixedStepAccumulator {
    accumulated: Duration,
}

impl FixedStepAccumulator {
    fn advance(&mut self, elapsed: Duration) -> u32 {
        self.accumulated += elapsed.min(MAX_ELAPSED);
        let mut steps = 0;
        while self.accumulated >= STEP {
            self.accumulated -= STEP;
            steps += 1;
        }
        steps
    }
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
    fn one_fps_press_toggles_once_even_across_frames_without_steps() {
        let mut input = InputState::new();
        input.press(Action::ToggleFps);
        let mut toggles = 0;
        for steps in [0, 0, 2, 1, 0] {
            toggles += u32::from(toggles_fps(&input, steps));
            for _ in 0..steps {
                input.end_step();
            }
        }
        assert_eq!(toggles, 1);
    }

    /// Every scene, including a qualifying game over with name entry.
    fn every_scene() -> Vec<GameState> {
        let mut scenes = Vec::new();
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
            scenes.push(game);
        }
        scenes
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
            for mut game in every_scene() {
                game.step(DT, &InputState::new());
                let mut cmds = draw_list(&game);
                cmds.extend(hud_draw_list(&game));
                let mut terminal = Terminal::new(TestBackend::new(width, height))
                    .unwrap_or_else(|err| match err {});
                terminal
                    .draw(|frame| {
                        render_frame(frame, &game, &cmds, Some("a long notice"), 60.0, true)
                    })
                    .unwrap_or_else(|err| match err {});
            }
        }
    }

    #[test]
    fn resizing_between_frames_never_panics() {
        let mut terminal =
            Terminal::new(TestBackend::new(80, 24)).unwrap_or_else(|err| match err {});
        let mut game = GameState::new(3);
        for (i, (width, height)) in [(80, 24), (3, 1), (0, 0), (200, 60), (1, 40)]
            .into_iter()
            .enumerate()
        {
            terminal.backend_mut().resize(width, height);
            terminal
                .resize(Rect::new(0, 0, width, height))
                .unwrap_or_else(|err| match err {});
            for _ in 0..=i * 30 {
                game.step(DT, &InputState::new());
            }
            let cmds = draw_list(&game);
            terminal
                .draw(|frame| render_frame(frame, &game, &cmds, None, 30.0, false))
                .unwrap_or_else(|err| match err {});
        }
    }

    #[test]
    fn fixed_step_accumulator_runs_whole_steps_and_keeps_the_remainder() {
        let mut accumulator = FixedStepAccumulator::default();

        assert_eq!(accumulator.advance(STEP - Duration::from_nanos(1)), 0);
        assert_eq!(accumulator.advance(Duration::from_nanos(1)), 1);
        assert_eq!(accumulator.advance(STEP * 3 + STEP / 2), 3);
        assert_eq!(accumulator.advance(Duration::ZERO), 0);
    }

    #[test]
    fn fixed_step_accumulator_clamps_long_frames() {
        let mut accumulator = FixedStepAccumulator::default();

        assert_eq!(accumulator.advance(Duration::from_secs(10)), 30);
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
