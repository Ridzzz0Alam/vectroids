//! The physics thread for the TUI (Phase 9.2): the core runs unchanged on a thread,
//! and the terminal loop only draws snapshots — proving the core is front-end agnostic.
//!
//! The same model as the GUI's `physics_thread.rs`, re-implemented here: commands in
//! over `mpsc` (drained with `while let`), frames out behind `Arc<RwLock<_>>`. The
//! snapshot is always built *outside* the lock; the write lock is held only for the swap.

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

use vectroids_core::{
    Action, DT, DrawCmd, GameState, HighScores, InputState, Scene, Screen, Vec2, draw_list,
    hud_draw_list, shake_offset,
};

/// One physics step as a `Duration` (1/120 s).
pub const STEP: Duration = Duration::from_nanos(8_333_333);
/// Longest stretch of time one tick catches up on.
const MAX_CATCH_UP: Duration = Duration::from_millis(250);
/// Longest sleep between ticks: bounds how late the thread notices `running == false`.
const MAX_SLEEP: Duration = Duration::from_millis(5);

/// A command from the terminal loop to the physics thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// An action's key went down (`true`) or up (`false`).
    Input(Action, bool),
    /// Stop the thread.
    Quit,
}

/// Everything the terminal loop needs for one frame, copied out of the [`GameState`].
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    /// The world (`draw_list`) followed by the vector-font score (`hud_draw_list`).
    pub cmds: Vec<DrawCmd>,
    /// Screen-shake offset to slide the whole picture by.
    pub shake: Vec2<Screen>,
    /// The scene, for the HUD and the overlays (title, pause, game over, table).
    pub scene: Scene,
    /// Seconds in the current scene, for blinking prompts.
    pub scene_time: f32,
    /// The player's score.
    pub score: u32,
    /// Lives left.
    pub lives: u32,
    /// Current wave.
    pub wave: u32,
    /// The high-score table, for the table screen.
    pub high_scores: HighScores,
    /// Physics steps run so far: changes whenever the snapshot is replaced.
    pub tick: u64,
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
            lives: game.lives,
            wave: game.wave,
            high_scores: game.high_scores.clone(),
            tick,
        }
    }
}

/// The state both threads share.
#[derive(Clone, Debug)]
pub struct Shared {
    /// The latest frame. The physics thread swaps it in; the terminal loop only reads it.
    pub snapshot: Arc<RwLock<Snapshot>>,
    /// Cleared to stop the physics thread.
    pub running: Arc<AtomicBool>,
}

/// Handle to a running physics thread. Dropping it stops and joins the thread.
pub struct PhysicsThread {
    shared: Shared,
    commands: Sender<Cmd>,
    saves: Receiver<HighScores>,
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
        let worker = Worker {
            game,
            input: InputState::new(),
            tick: 0,
            shared: shared.clone(),
            inbox,
            saves: save_tx,
        };
        let handle = thread::Builder::new()
            .name("tui-physics".into())
            .spawn(move || worker.run())?;
        Ok(Self {
            shared,
            commands,
            saves,
            handle: Some(handle),
        })
    }

    /// Sends `cmd` to the thread. Returns `false` if the thread has already stopped.
    pub fn send(&self, cmd: Cmd) -> bool {
        self.commands.send(cmd).is_ok()
    }

    /// Read access to the latest snapshot. Keep the guard short: it blocks the next swap.
    pub fn snapshot(&self) -> RwLockReadGuard<'_, Snapshot> {
        read_snapshot(&self.shared.snapshot)
    }

    /// Whether the thread is still stepping.
    #[cfg_attr(not(test), allow(dead_code))] // mirrors the GUI API; used by the tests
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

    /// Stops the thread and waits for it. Returns `false` if the thread had panicked.
    #[cfg_attr(not(test), allow(dead_code))] // mirrors the GUI API; used by the tests
    pub fn stop(mut self) -> bool {
        self.shutdown()
    }

    /// Stops the thread, waits for it, then returns any table it finished in its last steps
    /// (nothing can be sent after the join, so no score is lost on quit).
    pub fn finish(mut self) -> Option<HighScores> {
        self.shutdown();
        self.take_scores_to_save()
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

/// Reads `snapshot`. A poisoned lock still holds a whole snapshot (the swap is one
/// assignment), so it is read anyway instead of panicking.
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

    /// Applies one command from the loop to the worker's input state.
    fn apply(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Input(action, true) => self.input.press(action),
            Cmd::Input(action, false) => self.input.release(action),
            Cmd::Quit => self.shared.running.store(false, Ordering::Release),
        }
    }

    fn step(&mut self) {
        self.game.step(DT, &self.input);
        self.input.end_step();
        self.tick += 1;
        if let Some(scores) = self.game.take_scores_to_save() {
            let _ = self.saves.send(scores.clone()); // the loop may already be gone: no file to write
        }
    }

    /// Builds the snapshot outside the lock, then holds the write lock only for the swap.
    fn publish(&self) {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Polls `check` for up to two seconds (threads get scheduled late on busy machines).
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
    fn finish_hands_back_a_table_the_gui_never_took() {
        // Two initials locked, the third being chosen: one Fire saves the table.
        let mut game = GameState::new(42);
        game.score = 1_000;
        game.lives = 0;
        game.scene = Scene::GameOver {
            enter_name: Some("ABC".into()),
        };
        let physics = PhysicsThread::spawn(game).unwrap_or_else(|e| panic!("{e}"));
        physics.send(Cmd::Input(Action::Fire, true));
        physics.send(Cmd::Input(Action::Fire, false));
        assert!(eventually(|| physics.snapshot().scene == Scene::HighScores));
        let saved = physics
            .finish()
            .unwrap_or_else(|| panic!("the table was lost on quit"));
        assert_eq!(saved.best(), 1_000);
    }

    #[test]
    fn input_commands_reach_the_game() {
        let physics = PhysicsThread::spawn(GameState::title(42)).unwrap_or_else(|e| panic!("{e}"));
        physics.send(Cmd::Input(Action::Confirm, true));
        physics.send(Cmd::Input(Action::Confirm, false));
        assert!(eventually(|| physics.snapshot().scene == Scene::Playing));
    }

    #[test]
    fn the_snapshot_draws_the_world_then_the_score() {
        let game = GameState::new(7);
        let snapshot = Snapshot::of(&game, 0);
        let world = draw_list(&game);
        assert_eq!(&snapshot.cmds[..world.len()], world.as_slice());
        assert_eq!(
            snapshot.cmds.len(),
            world.len() + hud_draw_list(&game).len()
        );
    }
}
