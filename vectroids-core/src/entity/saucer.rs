//! Flying saucers: they zig-zag across the screen once, shooting, then leave.

use super::{Bullet, Entity};
use crate::{
    math::{Local, Rng, Transform, Vec2, WORLD_H, WORLD_W, World, wrap, wrapped_delta},
    shapes,
};

/// Speed of saucer bullets, in world units per second (slower than the player's).
pub const SAUCER_BULLET_SPEED: f32 = 60.0;
/// Seconds between zig-zag turns are drawn from this range.
const TURN_INTERVAL: (f32, f32) = (0.8, 2.0);
/// Vertical speed during a zig-zag leg, as a fraction of the horizontal speed.
const ZIGZAG: f32 = 0.7;
/// How far off target (radians, either way) the small saucer's aimed shots can be.
const AIM_ERROR: f32 = 0.12;

/// The two saucer types of the arcade original.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaucerKind {
    /// Big and slow; fires in random directions.
    Large,
    /// Small and quick; aims at the ship. Appears from 10,000 points.
    Small,
}

impl SaucerKind {
    /// Collision radius (also the drawing scale) in world units.
    pub const fn radius(self) -> f32 {
        match self {
            Self::Large => 4.5,
            Self::Small => 2.5,
        }
    }

    /// Points for shooting it down.
    pub const fn score(self) -> u32 {
        match self {
            Self::Large => 200,
            Self::Small => 1000,
        }
    }

    /// Horizontal speed in world units per second.
    pub const fn speed(self) -> f32 {
        match self {
            Self::Large => 20.0,
            Self::Small => 28.0,
        }
    }

    /// Seconds between shots.
    pub const fn fire_interval(self) -> f32 {
        match self {
            Self::Large => 1.2,
            Self::Small => 0.9,
        }
    }
}

/// A saucer crossing the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saucer {
    /// Position in the world.
    pub pos: Vec2<World>,
    /// Velocity in world units per second.
    pub vel: Vec2<World>,
    /// Large or small.
    pub kind: SaucerKind,
    /// Seconds until the next shot.
    pub fire_cd: f32,
    /// Seconds until the next zig-zag turn.
    pub turn_cd: f32,
    /// Horizontal distance left before it has crossed the screen and leaves.
    pub range_left: f32,
}

impl Saucer {
    /// A saucer entering from the left or right edge at a random height.
    pub fn spawn(rng: &mut Rng, kind: SaucerKind) -> Self {
        let from_left = rng.chance(0.5);
        let x = if from_left { 0.0 } else { WORLD_W };
        let dir = if from_left { 1.0 } else { -1.0 };
        Self {
            pos: Vec2::new(x, rng.range_f32(0.15 * WORLD_H, 0.85 * WORLD_H)),
            vel: Vec2::new(dir * kind.speed(), 0.0),
            kind,
            fire_cd: kind.fire_interval(),
            turn_cd: rng.range_f32(TURN_INTERVAL.0, TURN_INTERVAL.1),
            range_left: WORLD_W,
        }
    }

    /// Moves (wrapping vertically and horizontally) and zig-zags at random intervals.
    pub fn update(&mut self, dt: f32, rng: &mut Rng) {
        self.pos = wrap(self.pos + self.vel * dt);
        self.range_left -= self.vel.x.abs() * dt;
        self.fire_cd -= dt;
        self.turn_cd -= dt;
        if self.turn_cd <= 0.0 {
            self.turn_cd = rng.range_f32(TURN_INTERVAL.0, TURN_INTERVAL.1);
            let leg = match rng.next_u32() % 3 {
                0 => -1.0,
                1 => 0.0,
                _ => 1.0,
            };
            self.vel.y = leg * ZIGZAG * self.kind.speed();
        }
    }

    /// True once it has crossed the whole screen and should leave.
    pub fn has_left(&self) -> bool {
        self.range_left <= 0.0
    }

    /// Fires when the cooldown is up: the large saucer at random, the small one at `target`
    /// (wrap-aware, with a little error). With no target, it fires at random.
    pub fn try_fire(&mut self, rng: &mut Rng, target: Option<Vec2<World>>) -> Option<Bullet> {
        if self.fire_cd > 0.0 {
            return None;
        }
        self.fire_cd = self.kind.fire_interval();
        let angle = match (self.kind, target) {
            (SaucerKind::Small, Some(target)) => {
                let to = wrapped_delta(self.pos, target);
                // Angle 0 points up (+y) and grows counter-clockwise.
                (-to.x).atan2(to.y) + rng.range_f32(-AIM_ERROR, AIM_ERROR)
            }
            _ => rng.range_f32(0.0, std::f32::consts::TAU),
        };
        let dir = Vec2::from_angle(angle);
        let muzzle = wrap(self.pos + dir * self.kind.radius());
        Some(Bullet::new(muzzle, dir * SAUCER_BULLET_SPEED, false))
    }
}

impl Entity for Saucer {
    fn transform(&self) -> Transform {
        Transform::new(self.pos, 0.0, self.kind.radius())
    }

    fn radius(&self) -> f32 {
        self.kind.radius()
    }

    fn shape(&self) -> &[Vec2<Local>] {
        shapes::SAUCER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn still(kind: SaucerKind, x: f32, y: f32) -> Saucer {
        let mut saucer = Saucer::spawn(&mut Rng::new(42), kind);
        saucer.pos = Vec2::new(x, y);
        saucer
    }

    #[test]
    fn small_saucers_are_smaller_faster_and_worth_more() {
        let (l, s) = (SaucerKind::Large, SaucerKind::Small);
        assert!(s.radius() < l.radius());
        assert!(s.speed() > l.speed());
        assert_eq!((l.score(), s.score()), (200, 1000));
    }

    #[test]
    fn saucers_enter_from_a_side_edge_heading_inwards() {
        for seed in 0..20 {
            let saucer = Saucer::spawn(&mut Rng::new(seed), SaucerKind::Large);
            let from_left = saucer.pos.x == 0.0;
            assert!(from_left || saucer.pos.x == WORLD_W);
            assert_eq!(saucer.vel.x > 0.0, from_left);
        }
    }

    #[test]
    fn a_saucer_leaves_after_crossing_the_screen_once() {
        let mut rng = Rng::new(3);
        let mut saucer = Saucer::spawn(&mut rng, SaucerKind::Large);
        let crossing = WORLD_W / SaucerKind::Large.speed();
        let dt = 1.0 / 120.0;
        let mut t = 0.0;
        while !saucer.has_left() {
            saucer.update(dt, &mut rng);
            t += dt;
            assert!(t < crossing + 0.1, "never left");
        }
        assert!(t > crossing - 0.1);
    }

    #[test]
    fn saucers_zig_zag_vertically() {
        let mut rng = Rng::new(5);
        let mut saucer = Saucer::spawn(&mut rng, SaucerKind::Large);
        let mut vertical_speeds = Vec::new();
        for _ in 0..(5.0 * 120.0) as usize {
            saucer.update(1.0 / 120.0, &mut rng);
            vertical_speeds.push(saucer.vel.y);
        }
        assert!(vertical_speeds.iter().any(|&v| v != 0.0));
        assert!(
            vertical_speeds
                .iter()
                .all(|v| v.abs() <= ZIGZAG * 20.0 + 1e-3)
        );
    }

    #[test]
    fn saucers_wait_for_the_cooldown_between_shots() {
        let mut rng = Rng::new(1);
        let mut saucer = still(SaucerKind::Large, 50.0, 50.0);
        saucer.fire_cd = 0.0;
        let shot = saucer.try_fire(&mut rng, None).expect("ready to fire");
        assert!(!shot.from_player);
        assert!((shot.vel.length() - SAUCER_BULLET_SPEED).abs() < 1e-3);
        assert!(saucer.try_fire(&mut rng, None).is_none());
    }

    #[test]
    fn the_small_saucer_aims_at_the_ship() {
        let mut rng = Rng::new(9);
        for target in [
            Vec2::new(80.0, 50.0),
            Vec2::new(20.0, 80.0),
            Vec2::new(45.0, 10.0),
        ] {
            let mut saucer = still(SaucerKind::Small, 50.0, 50.0);
            saucer.fire_cd = 0.0;
            let shot = saucer.try_fire(&mut rng, Some(target)).expect("fires");
            let want = wrapped_delta(saucer.pos, target).normalized();
            let cos = shot.vel.normalized().dot(want);
            assert!(cos > AIM_ERROR.cos() - 1e-3, "{target:?}: cos {cos}");
        }
    }

    #[test]
    fn the_small_saucer_aims_across_the_wrap() {
        let mut rng = Rng::new(9);
        let mut saucer = still(SaucerKind::Small, 2.0, 50.0);
        saucer.fire_cd = 0.0;
        let shot = saucer
            .try_fire(&mut rng, Some(Vec2::new(WORLD_W - 5.0, 50.0)))
            .expect("fires");
        assert!(shot.vel.x < 0.0, "the short way is left, across the edge");
    }
}
