//! Wireframe bodies that live in the game world.

pub mod asteroid;
pub mod bullet;
pub mod saucer;
pub mod ship;

pub use asteroid::{Asteroid, AsteroidSize, MIN_SPAWN_DISTANCE};
pub use bullet::Bullet;
pub use saucer::{SAUCER_BULLET_SPEED, Saucer, SaucerKind};
pub use ship::{HyperspaceOutcome, Ship};

use crate::math::{Local, Transform, Vec2};

/// Anything with a placement, a collision circle, and a wireframe outline.
pub trait Entity {
    /// The local-to-world placement used for drawing and collision.
    fn transform(&self) -> Transform;

    /// The collision-circle radius in world units.
    fn radius(&self) -> f32;

    /// The closed polyline outline in local space.
    fn shape(&self) -> &[Vec2<Local>];
}
