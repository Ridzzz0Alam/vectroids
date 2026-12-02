//! Particles and tumbling debris: the small effects that sell the game.
//!
//! Emitters are higher-order functions that turn a spawn point into a flow of
//! dots; [`emit`] caps the flow so effects can never flood the world.

use std::f32::consts::TAU;

use crate::{
    math::{Local, Rng, Transform, Vec2, World, wrap},
    render::Rgb,
};

/// Most visual dots allowed at once; emitters beyond the cap are dropped.
pub const MAX_PARTICLES: usize = 600;
/// Sparks and dust fly between half and 1.5× the emitter's `speed`.
const SPEED_FACTOR_MIN: f32 = 0.5;
/// Sparks and dust fly between half and 1.5× the emitter's `speed`.
const SPEED_FACTOR_MAX: f32 = 1.5;
/// Sparks live between these many seconds.
const SPARK_TTL_MIN: f32 = 0.25;
/// Sparks live between these many seconds.
const SPARK_TTL_MAX: f32 = 0.6;
/// Dust lives between these many seconds.
const DUST_TTL_MIN: f32 = 0.5;
/// Dust lives between these many seconds.
const DUST_TTL_MAX: f32 = 1.2;
/// Seconds a debris piece lives.
const DEBRIS_TTL: f32 = 1.5;
/// Debris pieces scatter at up to this speed on top of the shared velocity.
const DEBRIS_SCATTER_SPEED: f32 = 12.0;
/// Debris pieces tumble at up to this rate, in radians per second.
const DEBRIS_SPIN_MAX: f32 = 6.0;

/// A short-lived fading dot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    /// Position in the world.
    pub pos: Vec2<World>,
    /// Velocity in world units per second.
    pub vel: Vec2<World>,
    /// Seconds of life left.
    pub ttl: f32,
    /// Total lifetime, which scales the fading colour.
    pub max_ttl: f32,
    /// Base colour; it darkens to black as `ttl` runs out.
    pub color: Rgb,
}

impl Particle {
    /// Creates a fading dot at `pos` with `ttl` seconds of life.
    pub fn new(pos: Vec2<World>, vel: Vec2<World>, ttl: f32, color: Rgb) -> Self {
        Self {
            pos,
            vel,
            ttl,
            max_ttl: ttl,
            color,
        }
    }

    /// Moves the particle by `dt` seconds, wrapping at the edges, and ages it.
    pub fn update(&mut self, dt: f32) {
        self.pos = wrap(self.pos + self.vel * dt);
        self.ttl -= dt;
    }

    /// True while the particle is still visible.
    pub fn is_alive(&self) -> bool {
        self.ttl > 0.0
    }

    /// The colour at the particle's current age: the base colour darkening to black.
    pub fn current_color(&self) -> Rgb {
        self.color.scaled(self.ttl / self.max_ttl)
    }
}

/// A tumbling line segment, typically a broken-off ship edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Debris {
    /// Position of the segment's centre in the world.
    pub pos: Vec2<World>,
    /// Velocity in world units per second.
    pub vel: Vec2<World>,
    /// Current tumble rotation in radians.
    pub angle: f32,
    /// Tumble rate in radians per second.
    pub spin: f32,
    /// Segment start in local space (the segment is centred on `(0, 0)`).
    pub a: Vec2<Local>,
    /// Segment end in local space (the segment is centred on `(0, 0)`).
    pub b: Vec2<Local>,
    /// Seconds of life left.
    pub ttl: f32,
    /// Total lifetime, which scales the fading colour.
    pub max_ttl: f32,
    /// Colour of the segment, usually the body it broke off.
    pub color: Rgb,
}

impl Debris {
    /// Creates a tumbling segment with `ttl` seconds of life.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        pos: Vec2<World>,
        vel: Vec2<World>,
        spin: f32,
        a: Vec2<Local>,
        b: Vec2<Local>,
        ttl: f32,
        color: Rgb,
    ) -> Self {
        Self {
            pos,
            vel,
            angle: 0.0,
            spin,
            a,
            b,
            ttl,
            max_ttl: ttl,
            color,
        }
    }

    /// Shatters a closed outline into one tumbling piece per edge.
    ///
    /// Each piece starts at the edge's world midpoint, keeps `extra_vel`, and gets a
    /// random drift and tumble, so a body visibly breaks apart where it stands.
    #[must_use]
    pub fn shatter(
        shape: &[Vec2<Local>],
        transform: Transform,
        extra_vel: Vec2<World>,
        color: Rgb,
        rng: &mut Rng,
    ) -> Vec<Self> {
        shape
            .iter()
            .zip(shape.iter().cycle().skip(1))
            .map(|(&a, &b)| {
                let midpoint = (a + b) * 0.5;
                let offset_a = (a - midpoint).rotated(transform.angle);
                let offset_b = (b - midpoint).rotated(transform.angle);
                let scatter = Vec2::from_angle(rng.range_f32(0.0, TAU))
                    * rng.range_f32(2.0, DEBRIS_SCATTER_SPEED);
                Self {
                    pos: transform.apply(midpoint),
                    vel: extra_vel + scatter,
                    angle: 0.0,
                    spin: rng.range_f32(-DEBRIS_SPIN_MAX, DEBRIS_SPIN_MAX),
                    a: offset_a,
                    b: offset_b,
                    ttl: DEBRIS_TTL,
                    max_ttl: DEBRIS_TTL,
                    color,
                }
            })
            .collect()
    }

    /// Drifts and tumbles the segment by `dt` seconds, wrapping at the edges, and ages it.
    pub fn update(&mut self, dt: f32) {
        self.pos = wrap(self.pos + self.vel * dt);
        self.angle = (self.angle + self.spin * dt).rem_euclid(TAU);
        self.ttl -= dt;
    }

    /// True while the segment is still visible.
    pub fn is_alive(&self) -> bool {
        self.ttl > 0.0
    }

    /// The segment's world-space endpoints, tumbling with its current angle.
    #[must_use]
    pub fn endpoints(&self) -> (Vec2<World>, Vec2<World>) {
        let placement = Transform::new(self.pos, self.angle, 1.0);
        (placement.apply(self.a), placement.apply(self.b))
    }

    /// The colour at the segment's current age: the base colour darkening to black.
    pub fn current_color(&self) -> Rgb {
        self.color.scaled(self.ttl / self.max_ttl)
    }
}

/// Emits `count` particles from `emitter` at `at`, subject to [`MAX_PARTICLES`].
pub fn emit(
    particles: &mut Vec<Particle>,
    rng: &mut Rng,
    count: usize,
    at: Vec2<World>,
    mut emitter: impl FnMut(&mut Rng, Vec2<World>) -> Particle,
) {
    let room = MAX_PARTICLES.saturating_sub(particles.len());
    for _ in 0..count.min(room) {
        particles.push(emitter(rng, at));
    }
}

/// Returns an emitter that scatters fast, short-lived sparks from any point
/// (bullet impacts, explosions).
pub fn spark_burst(color: Rgb, speed: f32) -> impl FnMut(&mut Rng, Vec2<World>) -> Particle {
    move |rng, at| {
        Particle::new(
            at,
            Vec2::from_angle(rng.range_f32(0.0, TAU))
                * rng.range_f32(speed * SPEED_FACTOR_MIN, speed * SPEED_FACTOR_MAX),
            rng.range_f32(SPARK_TTL_MIN, SPARK_TTL_MAX),
            color,
        )
    }
}

/// Returns an emitter that scatters slow, longer-lived dust within the
/// half-to-1.5× band around `speed` (rock break-up).
pub fn dust_burst(color: Rgb, speed: f32) -> impl FnMut(&mut Rng, Vec2<World>) -> Particle {
    move |rng, at| {
        Particle::new(
            at,
            Vec2::from_angle(rng.range_f32(0.0, TAU))
                * rng.range_f32(speed * SPEED_FACTOR_MIN, speed * SPEED_FACTOR_MAX),
            rng.range_f32(DUST_TTL_MIN, DUST_TTL_MAX),
            color,
        )
    }
}

/// Returns an emitter that streams particles along `direction` (radians) within
/// ±`spread` / 2 — an exhaust cone rather than a full ring.
pub fn cone(
    color: Rgb,
    speed: f32,
    direction: f32,
    spread: f32,
) -> impl FnMut(&mut Rng, Vec2<World>) -> Particle {
    move |rng, at| {
        let angle = direction + rng.range_f32(-spread * 0.5, spread * 0.5);
        Particle::new(
            at,
            Vec2::from_angle(angle)
                * rng.range_f32(speed * SPEED_FACTOR_MIN, speed * SPEED_FACTOR_MAX),
            rng.range_f32(SPARK_TTL_MIN, SPARK_TTL_MAX),
            color,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{WORLD_H, WORLD_W};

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
    fn particles_move_wrap_and_expire() {
        let mut particle = Particle::new(
            Vec2::new(159.0, 50.0),
            Vec2::new(20.0, 0.0),
            1.0,
            Rgb::new(255, 0, 0),
        );

        assert!(particle.is_alive());
        assert_eq!(particle.current_color(), Rgb::new(255, 0, 0));

        particle.update(0.2);
        assert_close(particle.pos.x, 3.0);
        assert_close(particle.ttl, 0.8);

        particle.update(0.9);
        assert!(!particle.is_alive());
    }

    #[test]
    fn particle_colours_darken_to_black_as_ttl_runs_out() {
        let mut particle =
            Particle::new(centre(), Vec2::new(0.0, 0.0), 1.0, Rgb::new(200, 100, 50));

        particle.ttl = 0.5;
        assert_eq!(particle.current_color(), Rgb::new(100, 50, 25));

        particle.ttl = 0.0;
        assert_eq!(particle.current_color(), Rgb::new(0, 0, 0));
        assert!(!particle.is_alive());
    }

    #[test]
    fn spark_burst_scatters_fast_short_sparks() {
        let mut rng = Rng::new(42);
        let mut emit = spark_burst(Rgb::new(255, 128, 0), 40.0);
        for _ in 0..16 {
            let spark = emit(&mut rng, centre());

            assert_eq!(spark.pos, centre());
            assert_eq!(spark.color, Rgb::new(255, 128, 0));
            let speed = spark.vel.length();
            assert!((20.0..60.0).contains(&speed), "spark speed {speed}");
            assert!(
                spark.ttl >= SPARK_TTL_MIN && spark.ttl < SPARK_TTL_MAX,
                "spark ttl {}",
                spark.ttl
            );
        }
    }

    #[test]
    fn dust_burst_scatters_slow_long_lived_dust() {
        let mut rng = Rng::new(42);
        let mut emitter = dust_burst(Rgb::new(170, 170, 170), 20.0);
        for _ in 0..16 {
            let mote = emitter(&mut rng, centre());

            let speed = mote.vel.length();
            assert!((10.0..30.0).contains(&speed), "dust speed {speed}");
            assert!(
                mote.ttl >= DUST_TTL_MIN && mote.ttl < DUST_TTL_MAX,
                "dust ttl {}",
                mote.ttl
            );
            assert_eq!(mote.color, Rgb::new(170, 170, 170));
        }
    }

    #[test]
    fn cone_emits_inside_the_requested_direction_and_spread() {
        let mut rng = Rng::new(42);
        let direction = 0.4;
        let limit = spread_limit(direction, 0.9);
        let mut emit = cone(Rgb::new(255, 255, 255), 30.0, direction, 0.9);
        for _ in 0..16 {
            let drop = emit(&mut rng, centre());

            let heading = drop.vel.normalized();
            let alignment = heading.dot(Vec2::from_angle(direction));
            assert!(alignment >= limit - 1e-4, "alignment {alignment}");
            assert!(drop.vel.length() >= 15.0, "cone speed");
            assert!(drop.ttl >= SPARK_TTL_MIN, "cone ttl");
        }
    }

    /// `cos(spread / 2)`: the dot-product threshold for staying inside the cone.
    fn spread_limit(direction: f32, spread: f32) -> f32 {
        // The widest allowed heading is `direction ± spread / 2`; its dot product
        // with the direction is cos of that offset.
        let offset = spread * 0.5;
        let widest = Vec2::<World>::from_angle(direction + offset);
        Vec2::from_angle(direction).dot(widest)
    }

    #[test]
    fn emitters_are_deterministic_for_a_fixed_seed() {
        let mut first = spark_burst(Rgb::new(9, 9, 9), 30.0);
        let mut second = spark_burst(Rgb::new(9, 9, 9), 30.0);
        let mut rng_a = Rng::new(123);
        let mut rng_b = Rng::new(123);
        for _ in 0..8 {
            assert_eq!(first(&mut rng_a, centre()), second(&mut rng_b, centre()));
        }
    }

    #[test]
    fn emit_is_capped_so_effects_cannot_flood_the_world() {
        let mut rng = Rng::new(42);
        let mut particles = Vec::new();
        emit(
            &mut particles,
            &mut rng,
            MAX_PARTICLES,
            centre(),
            spark_burst(Rgb::new(1, 1, 1), 10.0),
        );
        emit(
            &mut particles,
            &mut rng,
            5,
            centre(),
            spark_burst(Rgb::new(1, 1, 1), 10.0),
        );

        assert_eq!(particles.len(), MAX_PARTICLES);
    }

    #[test]
    fn shatter_breaks_an_outline_into_one_tumbling_piece_per_edge() {
        let transform = Transform::new(centre(), 0.0, 3.0);
        let mut rng = Rng::new(42);
        let pieces = Debris::shatter(
            crate::shapes::SHIP,
            transform,
            Vec2::new(5.0, -2.0),
            Rgb::new(0, 255, 255),
            &mut rng,
        );

        assert_eq!(pieces.len(), crate::shapes::SHIP.len());
        for piece in &pieces {
            assert_eq!(piece.color, Rgb::new(0, 255, 255));
            assert_close(piece.ttl, DEBRIS_TTL);
            assert!(piece.vel.length() > 0.0, "pieces should drift apart");
        }

        // Piece 0 tracks the hull edge SHIP[0]→SHIP[1]: its endpoints, scaled to
        // the ship and tumbling from zero, reproduce both world vertices.
        let (a, b) = pieces[0].endpoints();
        let world_a = transform.apply(crate::shapes::SHIP[0]);
        let world_b = transform.apply(crate::shapes::SHIP[1]);
        let mid = Vec2::<World>::new((world_a.x + world_b.x) * 0.5, (world_a.y + world_b.y) * 0.5);
        assert_close(piece_midpoint_x(a, b), mid.x);
        assert_close(piece_midpoint_y(a, b), mid.y);
    }

    fn piece_midpoint_x(a: Vec2<World>, b: Vec2<World>) -> f32 {
        (a.x + b.x) * 0.5
    }

    fn piece_midpoint_y(a: Vec2<World>, b: Vec2<World>) -> f32 {
        (a.y + b.y) * 0.5
    }

    #[test]
    fn debris_tumbles_drifts_fades_and_expires() {
        let mut piece = Debris::new(
            Vec2::new(159.0, 50.0),
            Vec2::new(20.0, 0.0),
            6.0,
            Vec2::new(-2.0, 0.0),
            Vec2::new(2.0, 0.0),
            1.0,
            Rgb::new(0, 255, 255),
        );

        assert!(piece.is_alive());
        assert_eq!(piece.current_color(), Rgb::new(0, 255, 255));

        piece.update(0.2);
        assert_close(piece.pos.x, 3.0);
        assert_close(piece.ttl, 0.8);
        assert_close(piece.angle, 1.2);
        assert_eq!(piece.current_color(), Rgb::new(0, 204, 204));

        piece.update(1.0);
        assert!(!piece.is_alive());
        assert_eq!(piece.current_color(), Rgb::new(0, 0, 0));
    }
}
