//! The slow parallax starfield drifting behind everything.

use std::f32::consts::PI;

use crate::{
    math::{Rng, Vec2, WORLD_H, WORLD_W, World, wrap},
    render::Rgb,
    theme,
};

/// Stars on the slow far layer.
const FAR_COUNT: usize = 36;
/// Stars on the slightly brighter, faster near layer.
const NEAR_COUNT: usize = 24;
/// Drift heading, in radians: slowly down and a touch to the left.
const DRIFT_ANGLE: f32 = PI + 0.6;
/// Far-layer drift speed band, in world units per second.
const FAR_SPEED_MIN: f32 = 0.8;
/// Far-layer drift speed band, in world units per second.
const FAR_SPEED_MAX: f32 = 1.4;
/// Near-layer drift speed band, in world units per second.
const NEAR_SPEED_MIN: f32 = 1.6;
/// Near-layer drift speed band, in world units per second.
const NEAR_SPEED_MAX: f32 = 2.6;

/// One background star: a dim dot drifting on a parallax layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    /// Position in the world.
    pub pos: Vec2<World>,
    /// Drift velocity in world units per second.
    pub vel: Vec2<World>,
    /// Dim colour for the dot.
    pub color: Rgb,
}

impl Star {
    /// Drifts the star by `dt` seconds, wrapping at the world edges.
    pub fn update(&mut self, dt: f32) {
        self.pos = wrap(self.pos + self.vel * dt);
    }
}

/// The starting field: `FAR_COUNT` far stars plus `NEAR_COUNT` near stars.
///
/// Far stars are dim and slow; near stars are brighter and drift a little
/// faster, which reads as depth (parallax) behind the game.
#[must_use]
pub fn new_field(rng: &mut Rng) -> Vec<Star> {
    let mut stars = layer_of_stars(
        rng,
        FAR_COUNT,
        theme::STAR_FAR,
        FAR_SPEED_MIN,
        FAR_SPEED_MAX,
    );
    stars.extend(layer_of_stars(
        rng,
        NEAR_COUNT,
        theme::STAR_NEAR,
        NEAR_SPEED_MIN,
        NEAR_SPEED_MAX,
    ));
    stars
}

fn layer_of_stars(
    rng: &mut Rng,
    count: usize,
    color: Rgb,
    min_speed: f32,
    max_speed: f32,
) -> Vec<Star> {
    (0..count)
        .map(|_| Star {
            pos: Vec2::new(rng.range_f32(0.0, WORLD_W), rng.range_f32(0.0, WORLD_H)),
            vel: Vec2::from_angle(DRIFT_ANGLE) * rng.range_f32(min_speed, max_speed),
            color,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-5,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn the_field_uses_two_dim_parallax_layers() {
        let mut rng = Rng::new(42);
        let stars = new_field(&mut rng);

        assert_eq!(stars.len(), FAR_COUNT + NEAR_COUNT);
        assert_eq!(
            stars.iter().filter(|s| s.color == theme::STAR_FAR).count(),
            FAR_COUNT
        );
        assert_eq!(
            stars.iter().filter(|s| s.color == theme::STAR_NEAR).count(),
            NEAR_COUNT
        );

        let fastest_far = stars
            .iter()
            .filter(|s| s.color == theme::STAR_FAR)
            .map(|s| s.vel.length())
            .fold(0.0, f32::max);
        let slowest_near = stars
            .iter()
            .filter(|s| s.color == theme::STAR_NEAR)
            .map(|s| s.vel.length())
            .fold(f32::MAX, f32::min);
        assert!(fastest_far < slowest_near, "layers should be in parallax");

        let brightest_far = stars
            .iter()
            .filter(|s| s.color == theme::STAR_FAR)
            .map(|s| s.color.r)
            .fold(0u8, u8::max);
        let dimmest_near = stars
            .iter()
            .filter(|s| s.color == theme::STAR_NEAR)
            .map(|s| s.color.r)
            .fold(u8::MAX, u8::min);
        assert!(
            dimmest_near > brightest_far,
            "near stars should be brighter than far stars"
        );
    }

    #[test]
    fn stars_drift_slowly_toward_one_direction() {
        let mut rng = Rng::new(42);
        for star in new_field(&mut rng) {
            let speed = star.vel.length();
            assert!(
                (FAR_SPEED_MIN..NEAR_SPEED_MAX).contains(&speed),
                "star speed {speed}"
            );
            assert_close(
                star.vel.normalized().dot(Vec2::from_angle(DRIFT_ANGLE)),
                1.0,
            );
        }
    }

    #[test]
    fn stars_wrap_at_the_world_edges() {
        let mut star = Star {
            pos: Vec2::new(1.0, 50.0),
            vel: Vec2::new(-2.0, 0.0),
            color: theme::STAR_FAR,
        };
        star.update(1.0);

        assert_close(star.pos.x, 159.0);
        assert_close(star.pos.y, 50.0);
    }

    #[test]
    fn the_field_is_deterministic_for_a_fixed_seed() {
        let first = new_field(&mut Rng::new(7));
        let second = new_field(&mut Rng::new(7));

        assert_eq!(first, second);
    }
}
