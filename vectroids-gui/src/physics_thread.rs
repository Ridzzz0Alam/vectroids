//! The physics thread (A2): the game runs on its own thread, the GUI only reads snapshots.
//!
//! The thread owns the [`GameState`] and steps it at a fixed 120 Hz (§3.3). The GUI talks to it
//! in two directions:
//! - **in:** [`Cmd`]s over an `mpsc` channel, drained each tick with `while let`;
//! - **out:** a [`Snapshot`] behind `Arc<RwLock<_>>`. A new snapshot is built *outside* the lock;
//!   the write lock is held only for the swap, never during `step`, so a reader never waits for physics.
//!
//! Finished high-score tables ([`PhysicsThread::take_scores_to_save`]) and sound cues
//! ([`PhysicsThread::take_sound_cues`]) come back over their own channels: file I/O stays on the
//! GUI side, and a one-off event is never lost when two snapshots replace each other between two
//! GUI frames (the thread publishes at 120 Hz, the GUI reads at ~60 Hz).

use std::{
    io,
    sync::{
        Arc, PoisonError, RwLock, RwLockReadGuard,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use vectroids_core::starfield::new_field;
use vectroids_core::{
    Action, DT, Difficulty, DrawCmd, GameState, HighScores, InputState, Scene, Screen, Vec2,
    draw_list, hud_draw_list, shake_offset,
};

/// One physics step as a `Duration` (1/120 s).
pub const STEP: Duration = Duration::from_nanos(8_333_333);
/// Longest stretch of time one tick catches up on, so a stalled thread doesn't fast-forward.
const MAX_CATCH_UP: Duration = Duration::from_millis(250);
/// Longest sleep between ticks: bounds how late the thread notices `running == false`.
const MAX_SLEEP: Duration = Duration::from_millis(5);

/// A command from the GUI to the physics thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// An action's key went down (`true`) or up (`false`).
    Input(Action, bool),
    /// Toggle pause (only has an effect while playing).
    Pause,
    /// Stop the thread.
    Quit,
    /// Throw the current game away and start a fresh one (high scores and difficulty are kept).
    NewGame,
    /// Abandon the current game (its score is not recorded) and go back to the title screen;
    /// high scores, difficulty and the starfield setting are kept.
    MainMenu,
    /// Apply a settings-panel difficulty to the running game (and to every later one).
    Difficulty(Difficulty),
    /// Show or hide the parallax starfield (applies immediately and after `NewGame`).
    Starfield(bool),
    /// A full name typed for a new high score (the GUI checks it with `validate_name` first).
    SubmitName(String),
}

/// Which sounds one physics step asked for, read off the world's public state.
///
/// Core consumes its real `GameEvent`s inside `step`, so the worker diffs the counts it sees
/// before and after the step (bullets go up when the gun fires, rocks go down when one breaks,
/// and so on). A batch of several steps ORs its cues together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundCue {
    /// The gun fired (a player bullet appeared).
    pub fired: bool,
    /// An asteroid broke (or blew apart in the saucer's path).
    pub rock_broke: bool,
    /// The player lost a ship.
    pub ship_crashed: bool,
    /// A saucer was destroyed (not merely left the screen).
    pub saucer_destroyed: bool,
}

impl SoundCue {
    /// Merges another step's cues into this one (a batch of steps keeps everything).
    pub fn merge(&mut self, other: Self) {
        self.fired |= other.fired;
        self.rock_broke |= other.rock_broke;
        self.ship_crashed |= other.ship_crashed;
        self.saucer_destroyed |= other.saucer_destroyed;
    }

    /// True when nothing happened this frame (nothing to play).
    #[must_use]
    pub fn is_empty(self) -> bool {
        !(self.fired || self.rock_broke || self.ship_crashed || self.saucer_destroyed)
    }
}

/// Everything the renderer needs for one frame, copied out of the [`GameState`].
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    /// The world (`draw_list`) followed by the vector-font HUD (`hud_draw_list`).
    pub cmds: Vec<DrawCmd>,
    /// Screen-shake offset to slide the whole picture by.
    pub shake: Vec2<Screen>,
    /// The scene, for HTML overlays (title, pause, game over, name entry, table).
    pub scene: Scene,
    /// Seconds in the current scene, for blinking prompts.
    pub scene_time: f32,
    /// The player's score.
    pub score: u32,
    /// The score to beat.
    pub high_score: u32,
    /// Lives left.
    pub lives: u32,
    /// Current wave.
    pub wave: u32,
    /// Seconds left before the next wave starts.
    pub wave_time: f32,
    /// The high-score table, for the table screen.
    pub high_scores: HighScores,
    /// Physics steps run so far: changes whenever the snapshot is replaced.
    pub tick: u64,
    /// The game's difficulty (kept live across `NewGame`).
    pub difficulty: Difficulty,
    /// Whether the engine fired during the last step (drives the thrust loop).
    pub thrusting: bool,
    /// How many asteroids are on screen (drives the heartbeat's tempo).
    pub rocks: u32,
}

impl Snapshot {
    /// Copies the frame out of `game` after `tick` steps.
    #[must_use]
    pub fn of(game: &GameState, tick: u64) -> Self {
        let mut cmds = draw_list(game);
        cmds.extend(hud_draw_list(game));
        Self {
            cmds,
            shake: shake_offset(game),
            scene: game.scene.clone(),
            scene_time: game.scene_time,
            score: game.score,
            high_score: game.high_score(),
            lives: game.lives,
            wave: game.wave,
            wave_time: game.wave_time,
            high_scores: game.high_scores.clone(),
            tick,
            difficulty: game.difficulty,
            thrusting: game.ship.is_some_and(|ship| ship.thrusting),
            rocks: game.asteroids.len() as u32,
        }
    }
}

/// The state both threads share.
#[derive(Clone, Debug)]
pub struct Shared {
    /// The latest frame. The physics thread swaps it in; the GUI only reads it.
    pub snapshot: Arc<RwLock<Snapshot>>,
    /// Cleared to stop the physics thread.
    pub running: Arc<AtomicBool>,
}

/// Handle to a running physics thread. Dropping it stops and joins the thread.
pub struct PhysicsThread {
    shared: Shared,
    commands: Sender<Cmd>,
    saves: Receiver<HighScores>,
    sounds: Receiver<SoundCue>,
    handle: Option<JoinHandle<()>>,
}

impl PhysicsThread {
    /// Starts stepping `game` on a new thread.
    ///
    /// # Errors
    /// Returns the OS error if the thread can't be spawned.
    pub fn spawn(game: GameState) -> io::Result<Self> {
        let shared = Shared {
            snapshot: Arc::new(RwLock::new(Snapshot::of(&game, 0))),
            running: Arc::new(AtomicBool::new(true)),
        };
        let (commands, inbox) = mpsc::channel();
        let (save_tx, saves) = mpsc::channel();
        let (sound_tx, sounds) = mpsc::channel();
        let seen = Counts::of(&game);
        let starfield_on = !game.stars.is_empty();
        let worker = Worker {
            game,
            input: InputState::new(),
            tick: 0,
            shared: shared.clone(),
            inbox,
            saves: save_tx,
            sounds: sound_tx,
            starfield_on,
            cues: SoundCue::default(),
            seen,
        };
        let handle = thread::Builder::new()
            .name("physics".into())
            .spawn(move || worker.run())?;
        Ok(Self {
            shared,
            commands,
            saves,
            sounds,
            handle: Some(handle),
        })
    }

    /// Sends `cmd` to the thread. Returns `false` if the thread has already stopped.
    pub fn send(&self, cmd: Cmd) -> bool {
        self.commands.send(cmd).is_ok()
    }

    /// The shared snapshot and running flag (clone the `Arc`s to hand them to the renderer).
    #[must_use]
    pub fn shared(&self) -> &Shared {
        &self.shared
    }

    /// Read access to the latest snapshot. Keep the guard short: it blocks the next swap.
    pub fn snapshot(&self) -> RwLockReadGuard<'_, Snapshot> {
        read_snapshot(&self.shared.snapshot)
    }

    /// Whether the thread is still stepping.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.shared.running.load(Ordering::Acquire)
            && self.handle.as_ref().is_some_and(|h| !h.is_finished())
    }

    /// The latest high-score table that needs writing to disk, if a game added an entry.
    pub fn take_scores_to_save(&self) -> Option<HighScores> {
        let mut latest = None;
        while let Ok(scores) = self.saves.try_recv() {
            latest = Some(scores);
        }
        latest
    }

    /// Every sound cue published since the last call, merged (empty if nothing happened).
    pub fn take_sound_cues(&self) -> SoundCue {
        let mut cues = SoundCue::default();
        while let Ok(cue) = self.sounds.try_recv() {
            cues.merge(cue);
        }
        cues
    }

    /// Stops the thread and waits for it. Returns `false` if the thread had panicked.
    pub fn stop(mut self) -> bool {
        self.shutdown()
    }

    fn shutdown(&mut self) -> bool {
        self.shared.running.store(false, Ordering::Release);
        let _ = self.commands.send(Cmd::Quit); // fails only if the thread already ended
        self.handle.take().is_none_or(|h| h.join().is_ok())
    }
}

impl Drop for PhysicsThread {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Reads `snapshot`. A poisoned lock still holds a whole snapshot (the swap is one assignment),
/// so it is read anyway instead of panicking.
pub fn read_snapshot(snapshot: &RwLock<Snapshot>) -> RwLockReadGuard<'_, Snapshot> {
    snapshot.read().unwrap_or_else(PoisonError::into_inner)
}

/// The physics thread's own state; lives entirely on that thread.
struct Worker {
    game: GameState,
    input: InputState,
    tick: u64,
    shared: Shared,
    inbox: Receiver<Cmd>,
    saves: Sender<HighScores>,
    sounds: Sender<SoundCue>,
    /// Settings that survive a `NewGame`: whether the starfield should exist.
    starfield_on: bool,
    /// Sound cues of the current batch of steps, sent with the next publish.
    cues: SoundCue,
    /// The counts the last diff was made from ([`step`](Worker::step) turns changes into cues).
    seen: Counts,
}

/// The handful of numbers [`Worker::step`] diffs to find out what happened.
#[derive(Clone, Copy)]
struct Counts {
    player_bullets: usize,
    rocks: usize,
    lives: u32,
    saucer: bool,
    score: u32,
}

impl Counts {
    fn of(game: &GameState) -> Self {
        Self {
            player_bullets: game.player_bullets(),
            rocks: game.asteroids.len(),
            lives: game.lives,
            saucer: game.saucer.is_some(),
            score: game.score,
        }
    }

    /// What changed between the two states, as sound cues.
    fn diff(&self, next: &Self) -> SoundCue {
        let score_jump = next.score > self.score;
        SoundCue {
            fired: next.player_bullets > self.player_bullets,
            rock_broke: next.rocks < self.rocks,
            ship_crashed: next.lives < self.lives,
            // A saucer vanishing without leaving any score behind just left the screen;
            // a destroyed one was shot or rammed (scored), or hit a rock (one broke too).
            saucer_destroyed: self.saucer
                && !next.saucer
                && (score_jump || next.rocks < self.rocks),
        }
    }
}

impl Worker {
    fn run(mut self) {
        let mut accumulated = Duration::ZERO;
        let mut previous = Instant::now();
        while self.shared.running.load(Ordering::Acquire) {
            while let Ok(cmd) = self.inbox.try_recv() {
                self.apply(cmd);
            }
            if !self.shared.running.load(Ordering::Acquire) {
                break;
            }

            let now = Instant::now();
            accumulated += now.duration_since(previous).min(MAX_CATCH_UP);
            previous = now;
            let mut stepped = false;
            while accumulated >= STEP {
                accumulated -= STEP;
                self.step();
                stepped = true;
            }
            if stepped {
                self.publish();
            }
            thread::sleep((STEP - accumulated).min(MAX_SLEEP));
        }
    }

    /// Applies one GUI command to the input state or the game.
    fn apply(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Input(action, true) => self.input.press(action),
            Cmd::Input(action, false) => self.input.release(action),
            Cmd::Pause => {
                // A tap: `was_pressed` stays set until the next step clears it.
                self.input.press(Action::Pause);
                self.input.release(Action::Pause);
            }
            Cmd::Quit => self.shared.running.store(false, Ordering::Release),
            Cmd::NewGame | Cmd::MainMenu => {
                let make = if matches!(cmd, Cmd::MainMenu) {
                    GameState::title
                } else {
                    GameState::new
                };
                self.game = fresh_game(&mut self.game, make);
                self.settings_apply_starfield();
                self.seen = Counts::of(&self.game);
                self.cues = SoundCue::default();
            }
            Cmd::Difficulty(difficulty) => {
                // Saucer cadence reads this when the next one is scheduled; no restart needed.
                self.game.difficulty = difficulty;
            }
            Cmd::Starfield(on) => {
                self.starfield_on = on;
                self.settings_apply_starfield();
            }
            Cmd::SubmitName(name) => {
                // Checked in the GUI already; a bad name would just leave the box asking.
                let _ = self.game.submit_name(&name);
            }
        }
    }

    /// Lines the world back up with the remembered starfield setting.
    fn settings_apply_starfield(&mut self) {
        if self.starfield_on {
            if self.game.stars.is_empty() {
                self.game.stars = new_field(&mut self.game.rng);
            }
        } else {
            self.game.stars.clear();
        }
    }

    fn step(&mut self) {
        self.game.step(DT, &self.input);
        self.input.end_step();
        self.tick += 1;
        let next = Counts::of(&self.game);
        self.cues.merge(self.seen.diff(&next));
        self.seen = next;
        if let Some(scores) = self.game.take_scores_to_save() {
            let _ = self.saves.send(scores.clone()); // the GUI may already be gone: nothing to save to
        }
    }

    /// Builds the snapshot outside the lock, then holds the write lock only for the swap.
    fn publish(&mut self) {
        let cues = std::mem::take(&mut self.cues);
        if !cues.is_empty() {
            let _ = self.sounds.send(cues); // the GUI may already be gone: nobody to hear it
        }
        let next = Snapshot::of(&self.game, self.tick);
        let old = {
            let mut slot = self
                .shared
                .snapshot
                .write()
                .unwrap_or_else(PoisonError::into_inner);
            std::mem::replace(&mut *slot, next)
        };
        drop(old); // freeing the old frame's buffers happens after the lock is released
    }
}

/// A new game from `make` (`GameState::new` to play, `GameState::title` for the title screen),
/// seeded from the old game's RNG, keeping its scores and difficulty.
fn fresh_game(old: &mut GameState, make: fn(u64) -> GameState) -> GameState {
    let seed = u64::from(old.rng.next_u32()) << 32 | u64::from(old.rng.next_u32());
    let mut game = make(seed);
    game.high_scores = std::mem::take(&mut old.high_scores);
    game.difficulty = old.difficulty;
    game
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Polls `check` for up to two seconds (threads get scheduled late on busy CI machines).
    fn eventually(mut check: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if check() {
                return true;
            }
            thread::sleep(Duration::from_millis(2));
        }
        false
    }

    fn tick(physics: &PhysicsThread) -> u64 {
        physics.snapshot().tick
    }

    #[test]
    fn the_first_snapshot_exists_before_any_step() {
        let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));
        let snapshot = physics.snapshot();
        assert_eq!(snapshot.scene, Scene::Playing);
        assert!(!snapshot.cmds.is_empty());
    }

    #[test]
    fn the_thread_keeps_publishing_new_snapshots() {
        let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));
        let first = tick(&physics);
        assert!(eventually(|| tick(&physics) >= first + 10));
    }

    #[test]
    fn stopping_joins_the_thread_promptly() {
        let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));
        assert!(physics.is_running());
        let started = Instant::now();
        assert!(physics.stop());
        assert!(started.elapsed() < Duration::from_millis(100));
    }

    #[test]
    fn clearing_running_stops_the_thread_without_a_command() {
        let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));
        physics.shared().running.store(false, Ordering::Release);
        assert!(eventually(|| !physics.is_running()));
    }

    #[test]
    fn quit_stops_the_thread() {
        let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));
        assert!(physics.send(Cmd::Quit));
        assert!(eventually(|| !physics.is_running()));
    }

    #[test]
    fn pause_toggles_the_scene() {
        let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));
        physics.send(Cmd::Pause);
        assert!(eventually(|| physics.snapshot().scene == Scene::Paused));
        physics.send(Cmd::Pause);
        assert!(eventually(|| physics.snapshot().scene == Scene::Playing));
    }

    #[test]
    fn a_typed_name_lands_in_the_table_and_is_handed_out_for_saving() {
        let mut game = GameState::new(42);
        game.score = 700;
        game.ship = None;
        game.set_scene(Scene::GameOver {
            enter_name: Some(String::new()),
        });
        let physics = PhysicsThread::spawn(game).unwrap_or_else(|e| panic!("{e}"));

        physics.send(Cmd::SubmitName("Ridwan Alam".to_string()));
        assert!(eventually(|| physics.snapshot().scene == Scene::HighScores));
        let mut saved = None;
        assert!(eventually(|| {
            saved = saved.take().or_else(|| physics.take_scores_to_save());
            saved.is_some()
        }));
        let saved = saved.unwrap_or_default();
        assert_eq!(saved.entries()[0].name, "Ridwan Alam");
        assert_eq!(saved.entries()[0].score, 700);
    }

    #[test]
    fn input_commands_reach_the_game() {
        let physics = PhysicsThread::spawn(GameState::title(42)).unwrap_or_else(|e| panic!("{e}"));
        physics.send(Cmd::Input(Action::Confirm, true));
        physics.send(Cmd::Input(Action::Confirm, false));
        assert!(eventually(|| physics.snapshot().scene == Scene::Playing));
    }

    #[test]
    fn new_game_starts_over_but_keeps_the_high_scores() {
        let mut game = GameState::new(42);
        game.score = 900;
        game.wave = 3;
        let _ = game.high_scores.insert("ANN", 5_000);
        let physics = PhysicsThread::spawn(game).unwrap_or_else(|e| panic!("{e}"));

        physics.send(Cmd::NewGame);
        assert!(eventually(|| {
            let s = physics.snapshot();
            s.score == 0 && s.wave == 1
        }));
        let snapshot = physics.snapshot();
        assert_eq!(snapshot.high_scores.best(), 5_000);
        assert_eq!(snapshot.scene, Scene::Playing);
    }

    #[test]
    fn main_menu_abandons_the_game_for_the_title_but_keeps_scores_and_difficulty() {
        let mut game = GameState::new(42);
        game.score = 900;
        game.wave = 3;
        game.difficulty = Difficulty::Hard;
        let _ = game.high_scores.insert("ANN", 5_000);
        let physics = PhysicsThread::spawn(game).unwrap_or_else(|e| panic!("{e}"));

        physics.send(Cmd::Pause);
        physics.send(Cmd::MainMenu);
        assert!(eventually(|| physics.snapshot().scene == Scene::Title));
        let snapshot = physics.snapshot();
        assert_eq!((snapshot.score, snapshot.wave), (0, 1));
        assert_eq!(snapshot.high_scores.best(), 5_000);
        assert_eq!(
            snapshot.high_scores.entries().len(),
            1,
            "the abandoned game's score is not entered"
        );
        assert_eq!(snapshot.difficulty, Difficulty::Hard);
    }

    #[test]
    fn a_slow_reader_delays_only_the_swap_never_the_steps() {
        let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));
        let before = {
            let guard = physics.snapshot();
            thread::sleep(Duration::from_millis(50)); // physics keeps stepping; only the swap waits
            guard.tick
        };
        // The swap waited for the reader, but the steps were not lost: they all show up at once.
        assert!(eventually(|| tick(&physics) >= before + 6));
    }

    #[test]
    fn snapshot_draws_the_world_then_the_hud() {
        let game = GameState::new(7);
        let snapshot = Snapshot::of(&game, 0);
        let world = draw_list(&game);
        assert_eq!(&snapshot.cmds[..world.len()], world.as_slice());
        assert_eq!(
            snapshot.cmds.len(),
            world.len() + hud_draw_list(&game).len()
        );
    }

    /// How many background-star dots a snapshot shows (the starfield toggle's signal).
    fn star_dots(snapshot: &Snapshot) -> usize {
        snapshot
            .cmds
            .iter()
            .filter(|cmd| match cmd {
                DrawCmd::Point { color, .. } => {
                    *color == vectroids_core::theme::STAR_FAR
                        || *color == vectroids_core::theme::STAR_NEAR
                }
                _ => false,
            })
            .count()
    }

    #[test]
    fn difficulty_command_changes_the_running_game() {
        let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));
        physics.send(Cmd::Difficulty(Difficulty::Hard));
        assert!(eventually(|| {
            physics.snapshot().difficulty == Difficulty::Hard
        }));
        physics.send(Cmd::Difficulty(Difficulty::Easy));
        assert!(eventually(|| {
            physics.snapshot().difficulty == Difficulty::Easy
        }));
    }

    #[test]
    fn starfield_switch_turns_the_stars_off_and_back_on() {
        let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));
        assert!(eventually(|| star_dots(&physics.snapshot()) > 0));

        physics.send(Cmd::Starfield(false));
        assert!(eventually(|| star_dots(&physics.snapshot()) == 0));

        physics.send(Cmd::Starfield(true));
        assert!(eventually(|| star_dots(&physics.snapshot()) > 0));
    }

    #[test]
    fn a_fresh_game_keeps_the_starfield_setting() {
        let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));
        physics.send(Cmd::Starfield(false));
        assert!(eventually(|| star_dots(&physics.snapshot()) == 0));

        physics.send(Cmd::NewGame);
        assert!(eventually(|| {
            let snapshot = physics.snapshot();
            snapshot.score == 0 && star_dots(&snapshot) == 0
        }));
    }

    #[test]
    fn the_engine_marks_the_snapshot_and_a_shot_cues_the_gun() {
        let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));
        physics.send(Cmd::Input(Action::Thrust, true));
        assert!(eventually(|| physics.snapshot().thrusting));
        physics.send(Cmd::Input(Action::Thrust, false));
        assert!(eventually(|| !physics.snapshot().thrusting));

        let _ = physics.take_sound_cues();
        physics.send(Cmd::Input(Action::Fire, true));
        physics.send(Cmd::Input(Action::Fire, false));
        assert!(
            eventually(|| physics.take_sound_cues().fired),
            "no fire cue arrived"
        );
    }

    #[test]
    fn a_cue_survives_many_publishes_before_the_gui_looks() {
        let physics = PhysicsThread::spawn(GameState::new(42)).unwrap_or_else(|e| panic!("{e}"));
        let _ = physics.take_sound_cues();
        physics.send(Cmd::Input(Action::Fire, true));
        physics.send(Cmd::Input(Action::Fire, false));
        // A slow GUI frame: dozens of snapshots replace the one the shot happened in.
        let start = physics.snapshot().tick;
        assert!(eventually(|| physics.snapshot().tick >= start + 30));
        assert!(
            physics.take_sound_cues().fired,
            "the shot's cue was dropped"
        );
        assert!(
            physics.take_sound_cues().is_empty(),
            "a cue is delivered once"
        );
    }
}
