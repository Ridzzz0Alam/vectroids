//! Bullets: short-lived points that wrap around the world.

use super::Entity;
use crate::math::{Local, Transform, Vec2, World, wrap};

/// Bullet speed relative to the shooter, in world units per second.
pub const BULLET_SPEED: f32 = 120.0;
/// How long a bullet lives, in seconds.
pub const BULLET_TTL: f32 = 1.1;
/// Collision radius of a bullet.
pub const BULLET_RADIUS: f32 = 0.5;

/// A single shot, fired by the player or (later) a saucer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bullet {
    /// Position in the world.
    pub pos: Vec2<World>,
    /// Velocity in world units per second.
    pub vel: Vec2<World>,
    /// Seconds left before the bullet disappears.
    pub ttl: f32,
    /// True for the player's bullets, false for saucer bullets.
    pub from_player: bool,
}

impl Bullet {
    /// Creates a bullet with a full lifetime.
    pub fn new(pos: Vec2<World>, vel: Vec2<World>, from_player: bool) -> Self {
        Self {
            pos,
            vel,
            ttl: BULLET_TTL,
            from_player,
        }
    }

    /// Moves the bullet by `dt` seconds, wrapping at the edges, and ages it.
    pub fn update(&mut self, dt: f32) {
        self.pos = wrap(self.pos + self.vel * dt);
        self.ttl -= dt;
    }

    /// True while the bullet still has time to live.
    pub fn is_alive(&self) -> bool {
        self.ttl > 0.0
    }
}

impl Entity for Bullet {
    fn transform(&self) -> Transform {
        Transform::new(self.pos, 0.0, 1.0)
    }

    fn radius(&self) -> f32 {
        BULLET_RADIUS
    }

    fn shape(&self) -> &[Vec2<Local>] {
        &[]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bullet_moves_and_wraps() {
        let mut bullet = Bullet::new(Vec2::new(159.0, 50.0), Vec2::new(90.0, 0.0), true);
        bullet.update(0.1);
        assert!((bullet.pos.x - 8.0).abs() < 1e-3, "{:?}", bullet.pos);
    }

    #[test]
    fn bullet_expires_after_its_ttl() {
        let mut bullet = Bullet::new(Vec2::new(10.0, 10.0), Vec2::new(0.0, 0.0), true);
        for _ in 0..120 {
            bullet.update(1.0 / 120.0); // 1.0 s
        }
        assert!(bullet.is_alive());
        for _ in 0..24 {
            bullet.update(1.0 / 120.0); // 1.2 s
        }
        assert!(!bullet.is_alive());
    }
}
