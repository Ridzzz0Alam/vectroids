//! The asteroid entity: drifting, tumbling rocks that spawn on world edges.

use std::{error, f32::consts::TAU, fmt};

use super::Entity;
use crate::{
    math::{Local, Rng, Transform, Vec2, WORLD_H, WORLD_W, World, wrap, wrapped_delta},
    shapes,
};

/// Minimum wrapped distance a fresh asteroid keeps from the ship, in world units.
pub const MIN_SPAWN_DISTANCE: f32 = 30.0;
/// Edge points tried before falling back to the farthest edge midpoint.
const MAX_SPAWN_ATTEMPTS: u32 = 16;

/// The three asteroid size classes, large down to small.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsteroidSize {
    /// A large rock: radius 8, the size waves start with.
    Large,
    /// A medium rock: radius 4, a child of a split large rock.
    Medium,
    /// A small rock: radius 2, a child of a split medium rock.
    Small,
}

impl AsteroidSize {
    /// Returns the collision-circle radius in world units.
    #[must_use]
    pub const fn radius(self) -> f32 {
        match self {
            Self::Large => 8.0,
            Self::Medium => 4.0,
            Self::Small => 2.0,
        }
    }

    /// Points for destroying a rock of this size.
    #[must_use]
    pub const fn score(self) -> u32 {
        match self {
            Self::Large => 20,
            Self::Medium => 50,
            Self::Small => 100,
        }
    }

    /// The size of the two pieces this rock breaks into, or `None` for the smallest.
    #[must_use]
    pub const fn smaller(self) -> Option<Self> {
        match self {
            Self::Large => Some(Self::Medium),
            Self::Medium => Some(Self::Small),
            Self::Small => None,
        }
    }
}

/// The error returned for asteroid size codes outside 1–3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownSize(pub u8);

impl fmt::Display for UnknownSize {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "unknown asteroid size code {} (expected 1-3)",
            self.0
        )
    }
}

impl error::Error for UnknownSize {}

impl TryFrom<u8> for AsteroidSize {
    type Error = UnknownSize;

    fn try_from(code: u8) -> Result<Self, Self::Error> {
        match code {
            1 => Ok(Self::Large),
            2 => Ok(Self::Medium),
            3 => Ok(Self::Small),
            _ => Err(UnknownSize(code)),
        }
    }
}

/// A drifting, tumbling wireframe rock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asteroid {
    /// Position in world space.
    pub pos: Vec2<World>,
    /// Drift velocity in world units per second.
    pub vel: Vec2<World>,
    /// Current rotation in radians; zero points the outline's first vertex up.
    pub angle: f32,
    /// Tumble rate in radians per second.
    pub spin: f32,
    /// Size class, which fixes the radius and draw scale.
    pub size: AsteroidSize,
    /// Which of the five rock outlines to draw (0–4).
    pub shape_id: u8,
}

impl Asteroid {
    /// Spawns a rock of `size` on a random world edge, keeping clear of `ship`.
    #[must_use]
    pub fn spawn(rng: &mut Rng, size: AsteroidSize, ship: Vec2<World>) -> Self {
        let speed = match size {
            AsteroidSize::Large => rng.range_f32(8.0, 15.0),
            AsteroidSize::Medium => rng.range_f32(12.0, 22.0),
            AsteroidSize::Small => rng.range_f32(18.0, 30.0),
        };
        Self {
            pos: edge_point_away_from(rng, ship),
            vel: Vec2::from_angle(rng.range_f32(0.0, TAU)) * speed,
            angle: rng.range_f32(0.0, TAU),
            spin: rng.range_f32(-0.8, 0.8),
            size,
            shape_id: (rng.next_u32() % 5) as u8,
        }
    }

    /// Breaks the rock into two smaller pieces, or `None` if it is already small.
    ///
    /// Each piece keeps the parent's velocity, turned by a random angle (one each way),
    /// plus an outward kick, so the pair flies apart.
    #[must_use]
    pub fn split(&self, rng: &mut Rng) -> Option<[Asteroid; 2]> {
        let size = self.size.smaller()?;
        let turn = rng.range_f32(0.3, 0.9);
        let piece = |rng: &mut Rng, sign: f32| {
            let kick = rng.range_f32(4.0, 10.0);
            let heading = self.vel.rotated(sign * turn);
            let outward = Vec2::from_angle(self.angle + sign * std::f32::consts::FRAC_PI_2);
            Asteroid {
                pos: self.pos,
                vel: heading * 1.2 + outward * kick,
                angle: rng.range_f32(0.0, TAU),
                spin: rng.range_f32(-1.2, 1.2),
                size,
                shape_id: (rng.next_u32() % 5) as u8,
            }
        };
        Some([piece(rng, 1.0), piece(rng, -1.0)])
    }

    /// Drifts and tumbles by `dt` seconds, wrapping at the world edges.
    pub fn update(&mut self, dt: f32) {
        self.pos = wrap(self.pos + self.vel * dt);
        self.angle = (self.angle + self.spin * dt).rem_euclid(TAU);
    }
}

impl Entity for Asteroid {
    fn transform(&self) -> Transform {
        Transform::new(self.pos, self.angle, self.size.radius())
    }

    fn radius(&self) -> f32 {
        self.size.radius()
    }

    fn shape(&self) -> &[Vec2<Local>] {
        match self.shape_id {
            0 => shapes::ROCK_1,
            1 => shapes::ROCK_2,
            2 => shapes::ROCK_3,
            3 => shapes::ROCK_4,
            _ => shapes::ROCK_5,
        }
    }
}

/// Returns a random point on one of the four world edges.
fn random_edge_point(rng: &mut Rng) -> Vec2<World> {
    match rng.next_u32() % 4 {
        0 => Vec2::new(rng.range_f32(0.0, WORLD_W), 0.0),
        1 => Vec2::new(rng.range_f32(0.0, WORLD_W), WORLD_H),
        2 => Vec2::new(0.0, rng.range_f32(0.0, WORLD_H)),
        _ => Vec2::new(WORLD_W, rng.range_f32(0.0, WORLD_H)),
    }
}

/// Returns an edge point at least `MIN_SPAWN_DISTANCE` away from `ship`.
fn edge_point_away_from(rng: &mut Rng, ship: Vec2<World>) -> Vec2<World> {
    for _ in 0..MAX_SPAWN_ATTEMPTS {
        let point = random_edge_point(rng);
        if wrapped_delta(ship, point).length() >= MIN_SPAWN_DISTANCE {
            return point;
        }
    }
    farthest_edge_midpoint(ship)
}

/// Returns the edge midpoint whose wrapped distance from `ship` is largest.
fn farthest_edge_midpoint(ship: Vec2<World>) -> Vec2<World> {
    const MIDPOINTS: [Vec2<World>; 4] = [
        Vec2::new(WORLD_W * 0.5, 0.0),
        Vec2::new(WORLD_W * 0.5, WORLD_H),
        Vec2::new(0.0, WORLD_H * 0.5),
        Vec2::new(WORLD_W, WORLD_H * 0.5),
    ];

    let mut best = MIDPOINTS[0];
    let mut best_distance = wrapped_delta(ship, best).length();
    for &candidate in &MIDPOINTS[1..] {
        let distance = wrapped_delta(ship, candidate).length();
        if distance > best_distance {
            best = candidate;
            best_distance = distance;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn centre() -> Vec2<World> {
        Vec2::new(WORLD_W * 0.5, WORLD_H * 0.5)
    }

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn spawned_asteroids_appear_on_a_world_edge() {
        let mut rng = Rng::new(42);
        for _ in 0..32 {
            let asteroid = Asteroid::spawn(&mut rng, AsteroidSize::Large, centre());
            let on_edge = asteroid.pos.x == 0.0
                || asteroid.pos.x == WORLD_W
                || asteroid.pos.y == 0.0
                || asteroid.pos.y == WORLD_H;
            assert!(on_edge, "spawned off the edge at {:?}", asteroid.pos);
        }
    }

    #[test]
    fn spawned_asteroids_keep_clear_of_the_ship() {
        let corner_ship = Vec2::new(1.0, 1.0);
        let mut rng = Rng::new(7);
        for _ in 0..32 {
            let asteroid = Asteroid::spawn(&mut rng, AsteroidSize::Large, corner_ship);
            assert!(
                wrapped_delta(corner_ship, asteroid.pos).length() >= MIN_SPAWN_DISTANCE,
                "spawned too close at {:?}",
                asteroid.pos
            );
        }
    }

    #[test]
    fn spawning_is_deterministic_for_a_fixed_seed() {
        let first = Asteroid::spawn(&mut Rng::new(42), AsteroidSize::Large, centre());
        let second = Asteroid::spawn(&mut Rng::new(42), AsteroidSize::Large, centre());

        assert_eq!(first, second);
    }

    #[test]
    fn spawned_asteroids_pick_one_of_the_five_outlines() {
        let mut rng = Rng::new(11);
        for _ in 0..32 {
            let asteroid = Asteroid::spawn(&mut rng, AsteroidSize::Large, centre());
            assert!(asteroid.shape_id < 5);
            assert!((8..=12).contains(&asteroid.shape().len()));
        }
    }

    #[test]
    fn spawned_asteroids_drift_at_a_speed_for_their_size() {
        let mut rng = Rng::new(5);
        for (size, speed_range) in [
            (AsteroidSize::Large, 8.0..15.0),
            (AsteroidSize::Medium, 12.0..22.0),
            (AsteroidSize::Small, 18.0..30.0),
        ] {
            let asteroid = Asteroid::spawn(&mut rng, size, centre());
            let speed = asteroid.vel.length();
            assert!(
                speed_range.contains(&speed),
                "spawned {size:?} speed {speed} outside {speed_range:?}"
            );
        }
    }

    #[test]
    fn asteroids_drift_spin_and_wrap_when_updated() {
        let mut rng = Rng::new(42);
        let mut asteroid = Asteroid::spawn(&mut rng, AsteroidSize::Large, centre());
        for _ in 0..600 {
            asteroid.update(1.0 / 120.0);
            assert!((0.0..=WORLD_W).contains(&asteroid.pos.x));
            assert!((0.0..=WORLD_H).contains(&asteroid.pos.y));
            assert!((0.0..=TAU).contains(&asteroid.angle));
        }
    }

    #[test]
    fn asteroids_wrap_across_the_world_edges() {
        let mut asteroid = Asteroid {
            pos: Vec2::new(1.0, 50.0),
            vel: Vec2::new(-4.0, 0.0),
            angle: 0.0,
            spin: 0.0,
            size: AsteroidSize::Small,
            shape_id: 0,
        };
        asteroid.update(0.5);

        assert_close(asteroid.pos.x, 159.0);
        assert_close(asteroid.pos.y, 50.0);
    }

    #[test]
    fn size_codes_one_to_three_map_to_the_three_sizes() {
        assert_eq!(AsteroidSize::try_from(1), Ok(AsteroidSize::Large));
        assert_eq!(AsteroidSize::try_from(2), Ok(AsteroidSize::Medium));
        assert_eq!(AsteroidSize::try_from(3), Ok(AsteroidSize::Small));
    }

    #[test]
    fn size_codes_outside_one_to_three_are_rejected() {
        assert_eq!(AsteroidSize::try_from(0), Err(UnknownSize(0)));
        assert_eq!(AsteroidSize::try_from(4), Err(UnknownSize(4)));
        assert_eq!(AsteroidSize::try_from(255), Err(UnknownSize(255)));

        let message = UnknownSize(9).to_string();
        assert!(
            message.contains('9'),
            "message should name the bad code: {message}"
        );
    }

    #[test]
    fn radii_match_the_size_table() {
        assert_eq!(AsteroidSize::Large.radius(), 8.0);
        assert_eq!(AsteroidSize::Medium.radius(), 4.0);
        assert_eq!(AsteroidSize::Small.radius(), 2.0);
    }

    #[test]
    fn the_entity_transform_scales_the_outline_to_the_size() {
        let asteroid = Asteroid {
            pos: Vec2::new(10.0, 20.0),
            vel: Vec2::new(0.0, 0.0),
            angle: 0.0,
            spin: 0.0,
            size: AsteroidSize::Large,
            shape_id: 0,
        };

        assert_eq!(asteroid.transform().pos, Vec2::new(10.0, 20.0));
        assert_eq!(asteroid.transform().scale, 8.0);
        assert_eq!(asteroid.radius(), 8.0);
    }

    #[test]
    fn the_farthest_edge_midpoint_avoids_the_nearby_edges() {
        // The world wraps, so from near the right edge the left and right
        // midpoints are the *nearest* points; top and bottom are farthest
        // (both 90.1 away — the first one found wins).
        let from_right_edge = farthest_edge_midpoint(Vec2::new(155.0, 50.0));
        assert_eq!(from_right_edge, Vec2::new(80.0, 0.0));

        let from_centre = farthest_edge_midpoint(Vec2::new(80.0, 50.0));
        assert_eq!(from_centre, Vec2::new(0.0, 50.0));
    }

    #[test]
    fn sizes_score_20_50_100() {
        assert_eq!(AsteroidSize::Large.score(), 20);
        assert_eq!(AsteroidSize::Medium.score(), 50);
        assert_eq!(AsteroidSize::Small.score(), 100);
    }

    #[test]
    fn large_asteroid_splits_into_two_medium_moving_apart() {
        let mut rng = Rng::new(42);
        let parent = Asteroid::spawn(&mut rng, AsteroidSize::Large, centre());
        let [a, b] = parent.split(&mut rng).expect("large rocks split");

        assert_eq!(
            (a.size, b.size),
            (AsteroidSize::Medium, AsteroidSize::Medium)
        );
        assert_eq!(a.pos, parent.pos);
        assert_ne!(a.vel, b.vel);
    }

    #[test]
    fn medium_splits_into_small_and_small_does_not_split() {
        let mut rng = Rng::new(42);
        let mut rock = Asteroid::spawn(&mut rng, AsteroidSize::Medium, centre());
        let pieces = rock.split(&mut rng).expect("medium rocks split");
        assert_eq!(pieces[0].size, AsteroidSize::Small);

        rock.size = AsteroidSize::Small;
        assert!(rock.split(&mut rng).is_none());
    }
}
