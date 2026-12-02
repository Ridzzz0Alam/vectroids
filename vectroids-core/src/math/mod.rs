//! Coordinate-safe mathematics and game-world helpers.

/// Pseudo-random numbers (xorshift), deterministic from a seed.
pub mod rng;
/// Coordinate spaces, transforms, wrapping and the letterboxed viewport.
pub mod space;
/// Vectors and points tagged with a phantom coordinate unit.
pub mod vec2;

pub use rng::Rng;
pub use space::{Transform, Viewport, WORLD_H, WORLD_W, wrap, wrapped_delta};
pub use vec2::{Local, Point, Screen, Vec2, World};
