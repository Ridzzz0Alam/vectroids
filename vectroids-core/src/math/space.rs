use super::{Local, Screen, Vec2, World};

/// Width of the wrapping game world in world units.
pub const WORLD_W: f32 = 160.0;
/// Height of the wrapping game world in world units.
pub const WORLD_H: f32 = 100.0;

/// Positions, rotates, and scales local-space shape vertices in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    /// World-space translation applied after rotation and scaling.
    pub pos: Vec2<World>,
    /// Counter-clockwise rotation in radians, with zero pointing up.
    pub angle: f32,
    /// Uniform scale applied to local-space vertices.
    pub scale: f32,
}

impl Transform {
    /// Creates a local-to-world transform.
    #[must_use]
    pub const fn new(pos: Vec2<World>, angle: f32, scale: f32) -> Self {
        Self { pos, angle, scale }
    }

    /// Transforms a local-space point into world space.
    #[must_use]
    pub fn apply(&self, point: Vec2<Local>) -> Vec2<World> {
        let transformed = (point * self.scale).rotated(self.angle);
        Vec2::new(self.pos.x + transformed.x, self.pos.y + transformed.y)
    }
}

/// Maps world coordinates into a letterboxed, y-up screen rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// World width and height.
    pub world: (f32, f32),
    /// Available screen width and height.
    pub screen: (f32, f32),
    /// Screen-space offset used for screen shake.
    pub shake: Vec2<Screen>,
}

impl Viewport {
    /// Creates a viewport with no screen shake.
    #[must_use]
    pub const fn new(world: (f32, f32), screen: (f32, f32)) -> Self {
        Self {
            world,
            screen,
            shake: Vec2::new(0.0, 0.0),
        }
    }

    /// Converts a world point to screen space, preserving aspect ratio and applying shake.
    #[must_use]
    pub fn to_screen(&self, point: Vec2<World>) -> Vec2<Screen> {
        let scale = (self.screen.0 / self.world.0).min(self.screen.1 / self.world.1);
        let occupied = (self.world.0 * scale, self.world.1 * scale);
        let offset = (
            (self.screen.0 - occupied.0) * 0.5,
            (self.screen.1 - occupied.1) * 0.5,
        );

        Vec2::new(
            offset.0 + point.x * scale + self.shake.x,
            offset.1 + point.y * scale + self.shake.y,
        )
    }
}

/// Wraps a world point into `0..WORLD_W` and `0..WORLD_H`.
#[must_use]
pub fn wrap(point: Vec2<World>) -> Vec2<World> {
    Vec2::new(point.x.rem_euclid(WORLD_W), point.y.rem_euclid(WORLD_H))
}

/// Returns the shortest wrapping vector from `from` to `to`.
#[must_use]
pub fn wrapped_delta(from: Vec2<World>, to: Vec2<World>) -> Vec2<World> {
    Vec2::new(
        shortest_delta(to.x - from.x, WORLD_W),
        shortest_delta(to.y - from.y, WORLD_H),
    )
}

fn shortest_delta(delta: f32, extent: f32) -> f32 {
    (delta + extent * 0.5).rem_euclid(extent) - extent * 0.5
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-5,
            "expected {expected}, got {actual}"
        );
    }

    fn assert_vec_close(actual: Vec2<World>, expected: Vec2<World>) {
        assert_close(actual.x, expected.x);
        assert_close(actual.y, expected.y);
    }

    #[test]
    fn transform_scales_rotates_then_translates() {
        let transform = Transform::new(Vec2::new(10.0, 20.0), FRAC_PI_2, 2.0);
        let transformed = transform.apply(Vec2::new(1.0, 0.0));

        assert_close(transformed.x, 10.0);
        assert_close(transformed.y, 22.0);
    }

    #[test]
    fn viewport_corners_map_to_canvas_corners() {
        let viewport = Viewport::new((WORLD_W, WORLD_H), (320.0, 200.0));

        let bottom_left = viewport.to_screen(Vec2::new(0.0, 0.0));
        let top_right = viewport.to_screen(Vec2::new(WORLD_W, WORLD_H));

        assert_eq!(bottom_left, Vec2::new(0.0, 0.0));
        assert_eq!(top_right, Vec2::new(320.0, 200.0));
    }

    #[test]
    fn viewport_letterboxes_and_centres_wide_screens() {
        let viewport = Viewport::new((WORLD_W, WORLD_H), (400.0, 200.0));

        let bottom_left = viewport.to_screen(Vec2::new(0.0, 0.0));
        let top_right = viewport.to_screen(Vec2::new(WORLD_W, WORLD_H));

        assert_eq!(bottom_left, Vec2::new(40.0, 0.0));
        assert_eq!(top_right, Vec2::new(360.0, 200.0));
    }

    #[test]
    fn viewport_applies_screen_shake_after_letterboxing() {
        let mut viewport = Viewport::new((WORLD_W, WORLD_H), (400.0, 200.0));
        viewport.shake = Vec2::new(3.0, -2.0);

        let shaken = viewport.to_screen(Vec2::new(0.0, 0.0));

        assert_eq!(shaken, Vec2::new(43.0, -2.0));
    }

    #[test]
    fn wrap_handles_every_edge_and_negative_coordinates() {
        assert_vec_close(wrap(Vec2::new(-1.0, 50.0)), Vec2::new(159.0, 50.0));
        assert_vec_close(wrap(Vec2::new(160.0, 50.0)), Vec2::new(0.0, 50.0));
        assert_vec_close(wrap(Vec2::new(80.0, -1.0)), Vec2::new(80.0, 99.0));
        assert_vec_close(wrap(Vec2::new(80.0, 100.0)), Vec2::new(80.0, 0.0));
        assert_vec_close(wrap(Vec2::new(321.0, 201.0)), Vec2::new(1.0, 1.0));
    }

    #[test]
    fn wrapped_delta_uses_the_shortest_path_across_edges() {
        assert_vec_close(
            wrapped_delta(Vec2::new(159.0, 50.0), Vec2::new(1.0, 50.0)),
            Vec2::new(2.0, 0.0),
        );
        assert_vec_close(
            wrapped_delta(Vec2::new(80.0, 99.0), Vec2::new(80.0, 1.0)),
            Vec2::new(0.0, 2.0),
        );
        assert_vec_close(
            wrapped_delta(Vec2::new(1.0, 50.0), Vec2::new(159.0, 50.0)),
            Vec2::new(-2.0, 0.0),
        );
    }

    #[test]
    fn viewport_letterboxes_and_centres_tall_screens() {
        let viewport = Viewport::new((WORLD_W, WORLD_H), (320.0, 400.0));

        let bottom_left = viewport.to_screen(Vec2::new(0.0, 0.0));
        let top_right = viewport.to_screen(Vec2::new(WORLD_W, WORLD_H));

        assert_eq!(bottom_left, Vec2::new(0.0, 100.0));
        assert_eq!(top_right, Vec2::new(320.0, 300.0));
    }

    #[test]
    fn wrapped_delta_preserves_direct_paths_inside_the_world() {
        assert_vec_close(
            wrapped_delta(Vec2::new(10.0, 20.0), Vec2::new(30.0, 50.0)),
            Vec2::new(20.0, 30.0),
        );
    }
}
