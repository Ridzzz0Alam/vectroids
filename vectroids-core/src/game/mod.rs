//! The game state and its pure, deterministic `step`.
//!
//! - `world`: what happens inside the world each step (movement, collisions, effects).
//! - `flow`: scenes, waves, lives, extra lives and respawning.
//! - `saucers`: saucer spawning, flight, shots and hits.

mod flow;
mod saucers;
#[cfg(test)]
mod test_support;
mod world;

use crate::{
    config::Difficulty,
    effects::{GameEvent, spawn_effects},
    entity::{Asteroid, Bullet, Saucer, Ship},
    input::{Action, InputState},
    math::{Rng, Vec2, WORLD_H, WORLD_W, World},
    particles::{Debris, Particle},
    score::{HighScores, ScoreError},
    starfield::{Star, new_field},
    trails::Trail,
};

pub use flow::{
    EXTRA_LIFE_EVERY, MAX_WAVE_ASTEROIDS, WAVE_CLEAR_DELAY, WAVE_DURATION, rocks_split,
    wave_asteroid_count, wave_speed,
};
pub use saucers::{SMALL_SAUCER_SCORE, saucer_interval};

/// Physics timestep in seconds; front-ends call [`GameState::step`] with this.
pub const DT: f32 = 1.0 / 120.0;
/// Seconds between losing the ship and the next one appearing.
pub const RESPAWN_DELAY: f32 = 2.0;
/// Lives at the start of a game.
pub const START_LIVES: u32 = 3;
/// Seconds a freshly respawned ship cannot be hit (it blinks meanwhile).
pub const RESPAWN_INVULNERABILITY: f32 = 3.0;
/// The ship only respawns once no asteroid is within this distance of the centre.
pub const RESPAWN_CLEAR_RADIUS: f32 = 20.0;

/// Which screen the game is on (§3.8). Front-ends draw overlays from this.
#[derive(Clone, Debug, PartialEq)]
pub enum Scene {
    /// Attract mode: rocks drift in the background, Confirm starts a game.
    Title,
    /// A game in progress with the ship in play.
    Playing,
    /// The world is frozen; Pause resumes.
    Paused,
    /// The ship was lost and lives remain; it respawns when `timer` runs out and the centre is clear.
    LifeLost {
        /// Seconds left before the respawn may happen.
        timer: f32,
    },
    /// The last ship was lost. `enter_name` is `Some` while a high score waits for a name.
    GameOver {
        /// `Some` while the score waits for a name. The TUI picks initials here: the letters
        /// locked so far, then the letter being chosen (Left/Right cycle it, Fire/Confirm lock
        /// it); the GUI types a full name and calls [`GameState::submit_name`]. `None` if the
        /// score didn't make the table.
        enter_name: Option<String>,
    },
    /// The high-score table, shown between title screens and after a game.
    HighScores,
}

/// One update stage of the pipeline run by [`GameState::step`].
type System = fn(&mut GameState, f32, &InputState);

/// The update pipeline, run in order every unpaused step.
const SYSTEMS: &[System] = &[
    world::update_stars,
    world::update_ship,
    world::update_bullets,
    world::update_asteroids,
    saucers::update_saucer,
    world::handle_collisions,
    saucers::handle_saucer_collisions,
    spawn_effects,
    world::update_particles,
    flow::check_wave,
    flow::update_scene,
    crate::trails::update_trail,
];

/// Everything in the world. Contains no I/O and no clock; randomness comes from `rng`.
#[derive(Clone, Debug)]
pub struct GameState {
    /// The current screen.
    pub scene: Scene,
    /// Seconds since `scene` last changed (drives blinking text and attract cycling).
    pub scene_time: f32,
    /// The player's ship, or `None` while waiting to respawn or outside a game.
    pub ship: Option<Ship>,
    /// Every live bullet.
    pub bullets: Vec<Bullet>,
    /// Every drifting asteroid.
    pub asteroids: Vec<Asteroid>,
    /// The saucer crossing the screen, if any.
    pub saucer: Option<Saucer>,
    /// Seconds until the next saucer appears (counts down only during a game with no saucer).
    pub saucer_timer: f32,
    /// How often saucers come; front-ends set it from the config.
    pub difficulty: Difficulty,
    /// The only source of randomness in the game.
    pub rng: Rng,
    /// Points scored so far.
    pub score: u32,
    /// Ships left, including the one in play.
    pub lives: u32,
    /// Score at which the next extra life is awarded.
    pub next_extra_life: u32,
    /// Current wave number, starting at 1.
    pub wave: u32,
    /// Seconds left before the next wave starts (each wave lasts [`WAVE_DURATION`]).
    pub wave_time: f32,
    /// Seconds until the next batch of rocks appears, once the screen is cleared.
    pub next_wave_in: Option<f32>,
    /// Visual-only dots (sparks, dust, exhaust).
    pub particles: Vec<Particle>,
    /// Visual-only tumbling line segments (ship wreckage).
    pub debris: Vec<Debris>,
    /// The drifting background starfield.
    pub stars: Vec<Star>,
    /// The ship's recent positions, drawn as a fading trail (visual only).
    pub ship_trail: Trail,
    /// What happened during the last step (cleared at the start of each step).
    pub events: Vec<GameEvent>,
    /// Seconds of unpaused game time since the start (drives flicker and blinking).
    pub elapsed: f32,
    /// Screen-shake strength; effects raise it and it decays by 1 per second.
    pub shake: f32,
    /// The high-score table; front-ends load it at start and save it when it changes.
    pub high_scores: HighScores,
    /// Set when a name is entered, until the front-end takes the table to save it.
    unsaved_scores: bool,
}

impl GameState {
    /// A game already in progress: wave 1, ship in the centre, seeded for reproducibility.
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let ship_pos = spawn_point();
        let asteroids = flow::wave_asteroids(&mut rng, 1, ship_pos);
        let stars = new_field(&mut rng);
        Self {
            scene: Scene::Playing,
            scene_time: 0.0,
            ship: Some(Ship::new(ship_pos)),
            bullets: Vec::new(),
            asteroids,
            saucer: None,
            saucer_timer: saucers::saucer_interval(Difficulty::Normal).0,
            difficulty: Difficulty::Normal,
            stars,
            ship_trail: Trail::default(),
            rng,
            score: 0,
            lives: START_LIVES,
            next_extra_life: EXTRA_LIFE_EVERY,
            wave: 1,
            wave_time: WAVE_DURATION,
            next_wave_in: None,
            particles: Vec::new(),
            debris: Vec::new(),
            events: Vec::new(),
            elapsed: 0.0,
            shake: 0.0,
            high_scores: HighScores::new(),
            unsaved_scores: false,
        }
    }

    /// The title screen in attract mode: no ship, wave-1 rocks drifting in the background.
    pub fn title(seed: u64) -> Self {
        let mut state = Self::new(seed);
        state.ship = None;
        state.scene = Scene::Title;
        state
    }

    /// Advances the world by `dt` seconds using `input`. Pure and deterministic.
    pub fn step(&mut self, dt: f32, input: &InputState) {
        self.events.clear();
        self.scene_time += dt;
        if input.was_pressed(Action::Pause) {
            match self.scene {
                Scene::Playing => return self.set_scene(Scene::Paused),
                Scene::Paused => self.set_scene(Scene::Playing),
                _ => {}
            }
        }
        if self.scene == Scene::Paused {
            return;
        }
        self.elapsed += dt;
        for system in SYSTEMS {
            system(self, dt, input);
        }
    }

    /// Switches to `scene` and restarts [`scene_time`](Self::scene_time).
    pub fn set_scene(&mut self, scene: Scene) {
        self.scene = scene;
        self.scene_time = 0.0;
    }

    /// True on the game-over screen.
    pub fn is_game_over(&self) -> bool {
        matches!(self.scene, Scene::GameOver { .. })
    }

    /// The score to beat: the table's best, or the current score once it is higher.
    pub fn high_score(&self) -> u32 {
        self.high_scores.best().max(self.score)
    }

    /// Puts a typed name (e.g. from the GUI's text box) into the high-score table with the
    /// final score and shows the table. Surrounding spaces are trimmed.
    ///
    /// Returns the 0-based rank, or `Ok(None)` when no name is being asked for. A bad name is
    /// an error and the game keeps asking, so the front-end can show why.
    pub fn submit_name(&mut self, name: &str) -> Result<Option<usize>, ScoreError> {
        if !matches!(
            self.scene,
            Scene::GameOver {
                enter_name: Some(_)
            }
        ) {
            return Ok(None);
        }
        let rank = self.high_scores.insert(name.trim(), self.score)?;
        self.unsaved_scores |= rank.is_some();
        self.set_scene(Scene::HighScores);
        Ok(rank)
    }

    /// Returns the table once after a new name is entered, so the front-end can save it.
    pub fn take_scores_to_save(&mut self) -> Option<&HighScores> {
        std::mem::take(&mut self.unsaved_scores).then_some(&self.high_scores)
    }

    /// Number of the player's bullets currently alive.
    pub fn player_bullets(&self) -> usize {
        self.bullets.iter().filter(|b| b.from_player).count()
    }
}

/// Where the ship starts and respawns: the centre of the world.
fn spawn_point() -> Vec2<World> {
    Vec2::new(WORLD_W / 2.0, WORLD_H / 2.0)
}
