#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! Renderer-agnostic game logic for Vectroids.

// First, so the exported macros are in scope for every module below.
#[macro_use]
mod macros;

pub mod collision;
pub mod config;
pub mod effects;
pub mod entity;
pub mod font;
pub mod game;
pub mod hud;
pub mod input;
pub mod math;
pub mod particles;
/// The renderer-agnostic draw list: what core outputs, front-ends translate.
pub mod render;
pub mod score;
pub mod shapes;
pub mod starfield;
pub mod theme;
pub mod trails;

pub use config::{ColourTheme, Config, ConfigError, Difficulty};
pub use effects::GameEvent;
pub use entity::{
    Asteroid, AsteroidSize, Bullet, Entity, HyperspaceOutcome, Saucer, SaucerKind, Ship,
};
pub use game::{DT, GameState, Scene};
pub use hud::hud_draw_list;
pub use input::{Action, InputState};
pub use math::{
    Local, Point, Rng, Screen, Transform, Vec2, Viewport, WORLD_H, WORLD_W, World, wrap,
    wrapped_delta,
};
pub use particles::{Debris, Particle};
pub use render::{DrawCmd, Rgb, draw_list, shake_offset};
pub use score::{HighScores, ScoreEntry, ScoreError};
pub use starfield::Star;
