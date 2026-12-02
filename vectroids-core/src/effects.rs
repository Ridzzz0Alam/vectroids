//! Game events and the visual effects they trigger.
//!
//! Gameplay code (`game.rs`) only *records* what happened as [`GameEvent`]s. The
//! [`spawn_effects`] stage then turns each event into particles, debris (and later screen
//! shake), so effects can be tuned here without touching game rules. Front-ends may also
//! read `GameState::events` after a step (e.g. for sound in Assignment 2).

use crate::{
    entity::{AsteroidSize, Entity, Saucer, SaucerKind, Ship},
    game::GameState,
    input::InputState,
    math::{Vec2, World},
    particles::{Debris, dust_burst, emit, spark_burst},
    theme,
};

/// Dust dots scattered per broken rock, by size.
const DUST_COUNT_LARGE: usize = 30;
/// Dust dots scattered per broken rock, by size.
const DUST_COUNT_MEDIUM: usize = 16;
/// Dust dots scattered per broken rock, by size.
const DUST_COUNT_SMALL: usize = 8;
/// How fast the dust cloud bursts outward, by size (world units per second).
const DUST_SPEED_LARGE: f32 = 22.0;
/// How fast the dust cloud bursts outward, by size (world units per second).
const DUST_SPEED_MEDIUM: f32 = 14.0;
/// How fast the dust cloud bursts outward, by size (world units per second).
const DUST_SPEED_SMALL: f32 = 8.0;
/// Sparks thrown per bullet impact.
const BULLET_SPARK_COUNT: usize = 10;
/// How fast bullet sparks fly, in world units per second.
const BULLET_SPARK_SPEED: f32 = 28.0;
/// Sparks thrown when the small saucer explodes.
const SAUCER_SPARK_COUNT_SMALL: usize = 14;
/// Sparks thrown when the large saucer explodes.
const SAUCER_SPARK_COUNT_LARGE: usize = 20;
/// How fast the saucer's explosion sparks fly.
const SAUCER_SPARK_SPEED: f32 = 30.0;
/// Screen shake strength when a saucer explodes (decays 1 per second).
const SAUCER_SHAKE: f32 = 0.3;

/// Share of the ship's velocity its wreckage keeps.
const SHIP_DEBRIS_MOMENTUM: f32 = 0.5;
/// Sparks thrown when the ship blows up.
const SHIP_SPARK_COUNT: usize = 24;
/// How fast the ship's explosion sparks fly.
const SHIP_SPARK_SPEED: f32 = 35.0;
/// Screen shake strength when the ship is destroyed (decays 1 per second).
const SHIP_LOST_SHAKE: f32 = 1.0;
/// Screen shake strength when a large rock breaks.
const LARGE_BREAK_SHAKE: f32 = 0.5;

/// Something that happened during one step that effects (or sound) may react to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GameEvent {
    /// A rock of `size` broke (or vanished, if small) at `pos`.
    AsteroidBroken {
        /// Where the rock was.
        pos: Vec2<World>,
        /// How big it was before breaking.
        size: AsteroidSize,
    },
    /// A bullet struck something at `pos`.
    BulletHit {
        /// Where the bullet was.
        pos: Vec2<World>,
    },
    /// The player's ship was destroyed; `ship` is its last state.
    ShipLost {
        /// The ship as it was when destroyed.
        ship: Ship,
    },
    /// A saucer was shot down, rammed or hit a rock; `saucer` is its last state.
    SaucerDestroyed {
        /// The saucer as it was when destroyed.
        saucer: Saucer,
    },
}

/// Pipeline stage: turns this step's events into effects.
pub fn spawn_effects(state: &mut GameState, _dt: f32, _input: &InputState) {
    let events = std::mem::take(&mut state.events);
    for event in &events {
        match *event {
            GameEvent::AsteroidBroken { pos, size } => on_asteroid_broken(state, pos, size),
            GameEvent::BulletHit { pos } => on_bullet_hit(state, pos),
            GameEvent::ShipLost { ship } => on_ship_lost(state, &ship),
            GameEvent::SaucerDestroyed { saucer } => on_saucer_destroyed(state, &saucer),
        }
    }
    state.events = events;
}

/// Effect for a broken rock: a dust burst whose size grows with the rock,
/// shaking the screen when a large rock goes.
fn on_asteroid_broken(state: &mut GameState, pos: Vec2<World>, size: AsteroidSize) {
    let (count, speed) = match size {
        AsteroidSize::Large => (DUST_COUNT_LARGE, DUST_SPEED_LARGE),
        AsteroidSize::Medium => (DUST_COUNT_MEDIUM, DUST_SPEED_MEDIUM),
        AsteroidSize::Small => (DUST_COUNT_SMALL, DUST_SPEED_SMALL),
    };
    let burst = dust_burst(theme::rock(size), speed);
    emit(&mut state.particles, &mut state.rng, count, pos, burst);
    if size == AsteroidSize::Large {
        bump_shake(state, LARGE_BREAK_SHAKE);
    }
}

/// Raises screen shake, capped so overlapping effects don't blow out.
fn bump_shake(state: &mut GameState, kick: f32) {
    state.shake = (state.shake + kick).min(1.0);
}

/// Effect for a bullet impact: a handful of fast sparks.
fn on_bullet_hit(state: &mut GameState, pos: Vec2<World>) {
    let sparks = spark_burst(theme::SPARK, BULLET_SPARK_SPEED);
    emit(
        &mut state.particles,
        &mut state.rng,
        BULLET_SPARK_COUNT,
        pos,
        sparks,
    );
}

/// Effect for a destroyed ship: every edge of its outline flies off as tumbling debris,
/// carrying half the ship's momentum, with a flash of sparks at the centre.
fn on_ship_lost(state: &mut GameState, ship: &Ship) {
    let pieces = Debris::shatter(
        ship.shape(),
        ship.transform(),
        ship.vel * SHIP_DEBRIS_MOMENTUM,
        theme::SHIP,
        &mut state.rng,
    );
    state.debris.extend(pieces);
    let sparks = spark_burst(theme::SPARK, SHIP_SPARK_SPEED);
    emit(
        &mut state.particles,
        &mut state.rng,
        SHIP_SPARK_COUNT,
        ship.pos,
        sparks,
    );
    bump_shake(state, SHIP_LOST_SHAKE);
}

/// Effect for a destroyed saucer: its outline shatters into debris, sparks fly,
/// and the screen shakes a little.
fn on_saucer_destroyed(state: &mut GameState, saucer: &Saucer) {
    let spark_count = match saucer.kind {
        SaucerKind::Large => SAUCER_SPARK_COUNT_LARGE,
        SaucerKind::Small => SAUCER_SPARK_COUNT_SMALL,
    };
    let debris = Debris::shatter(
        saucer.shape(),
        saucer.transform(),
        saucer.vel,
        theme::SAUCER,
        &mut state.rng,
    );
    state.debris.extend(debris);
    let sparks = spark_burst(theme::SPARK, SAUCER_SPARK_SPEED);
    emit(
        &mut state.particles,
        &mut state.rng,
        spark_count,
        saucer.pos,
        sparks,
    );
    bump_shake(state, SAUCER_SHAKE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        entity::{Asteroid, Bullet},
        game::DT,
        math::{Rng, Transform},
        particles::{Debris, dust_burst, emit},
        render::Rgb,
        shapes,
    };

    fn still_rock(pos: Vec2<World>, size: AsteroidSize) -> Asteroid {
        let mut rock = Asteroid::spawn(&mut Rng::new(1), size, Vec2::new(0.0, 0.0));
        rock.pos = pos;
        rock.vel = Vec2::new(0.0, 0.0);
        rock
    }

    fn empty_world() -> GameState {
        let mut state = GameState::new(42);
        state.asteroids.clear();
        state
    }

    #[test]
    fn a_bullet_breaking_a_rock_records_hit_and_break_events() {
        let mut state = empty_world();
        state.ship = None;
        let at = Vec2::new(20.0, 20.0);
        state.asteroids.push(still_rock(at, AsteroidSize::Large));
        state
            .bullets
            .push(Bullet::new(at, Vec2::new(0.0, 0.0), true));
        state.step(DT, &InputState::new());

        assert!(state.events.contains(&GameEvent::BulletHit { pos: at }));
        assert!(state.events.contains(&GameEvent::AsteroidBroken {
            pos: at,
            size: AsteroidSize::Large
        }));
    }

    #[test]
    fn crashing_records_ship_lost_with_the_ship_as_it_was() {
        let mut state = empty_world();
        let ship = state.ship.expect("ship starts alive");
        state
            .asteroids
            .push(still_rock(ship.pos, AsteroidSize::Small));
        state.step(DT, &InputState::new());

        let lost = state.events.iter().find_map(|e| match e {
            GameEvent::ShipLost { ship } => Some(ship.pos),
            _ => None,
        });
        assert_eq!(lost, Some(ship.pos));
    }

    #[test]
    fn events_last_for_one_step_only() {
        let mut state = empty_world();
        state.ship = None;
        state
            .asteroids
            .push(still_rock(Vec2::new(20.0, 20.0), AsteroidSize::Small));
        state.bullets.push(Bullet::new(
            Vec2::new(20.0, 20.0),
            Vec2::new(0.0, 0.0),
            true,
        ));
        state.step(DT, &InputState::new());
        assert!(!state.events.is_empty());

        state.step(DT, &InputState::new());
        assert!(state.events.is_empty());
    }

    #[test]
    fn particles_and_debris_expire_so_nothing_leaks() {
        let mut state = empty_world();
        let mut rng = Rng::new(7);
        let at = Vec2::new(50.0, 50.0);
        emit(
            &mut state.particles,
            &mut rng,
            200,
            at,
            dust_burst(Rgb::new(200, 200, 200), 20.0),
        );
        let t = Transform::new(at, 0.0, 3.0);
        state.debris = Debris::shatter(
            shapes::SHIP,
            t,
            Vec2::new(0.0, 0.0),
            Rgb::new(0, 255, 255),
            &mut rng,
        );

        let idle = InputState::new();
        for _ in 0..(2.5 / DT) as usize {
            state.step(DT, &idle);
        }
        assert!(state.particles.is_empty());
        assert!(state.debris.is_empty());
    }

    #[test]
    fn game_time_advances_and_shake_settles() {
        let mut state = empty_world();
        state.shake = 0.5;
        let idle = InputState::new();
        for _ in 0..120 {
            state.step(DT, &idle);
        }
        assert!((state.elapsed - 1.0).abs() < 1e-3);
        assert_eq!(state.shake, 0.0);
    }

    #[test]
    fn a_broken_rock_scatters_a_dust_cloud_sized_by_its_size() {
        let at = Vec2::new(30.0, 30.0);
        let size_counts: Vec<(AsteroidSize, usize)> = [
            (AsteroidSize::Large, DUST_COUNT_LARGE),
            (AsteroidSize::Medium, DUST_COUNT_MEDIUM),
            (AsteroidSize::Small, DUST_COUNT_SMALL),
        ]
        .into_iter()
        .map(|(size, expected)| {
            let mut state = empty_world();
            state.ship = None;
            let idle = InputState::new();
            state
                .events
                .push(GameEvent::AsteroidBroken { pos: at, size });
            spawn_effects(&mut state, DT, &idle);

            assert_eq!(state.particles.len(), expected);
            assert!(
                state
                    .particles
                    .iter()
                    .all(|p| p.color == theme::rock(size) && p.pos == at),
                "dust should burst from the broken rock itself"
            );
            (size, state.particles.len())
        })
        .collect();

        assert!(
            size_counts[0].1 > size_counts[1].1 && size_counts[1].1 > size_counts[2].1,
            "{size_counts:?}"
        );
    }

    #[test]
    fn a_bullet_hit_throws_a_fistful_of_sparks() {
        let mut state = empty_world();
        state.ship = None;
        let at = Vec2::new(70.0, 40.0);
        let idle = InputState::new();
        state.events.push(GameEvent::BulletHit { pos: at });
        spawn_effects(&mut state, DT, &idle);

        assert_eq!(state.particles.len(), BULLET_SPARK_COUNT);
        assert!(
            state
                .particles
                .iter()
                .all(|p| p.color == theme::SPARK && p.pos == at),
            "sparks should burst from the impact point itself"
        );
    }

    #[test]
    fn losing_the_ship_shakes_the_screen_hard() {
        let mut state = empty_world();
        let ship = state.ship.expect("ship starts alive");
        let idle = InputState::new();
        state.events.push(GameEvent::ShipLost { ship });
        spawn_effects(&mut state, DT, &idle);

        assert_eq!(state.shake, SHIP_LOST_SHAKE);
        assert!(!state.debris.is_empty(), "the wreck is still there");
    }

    #[test]
    fn a_broken_large_rock_shakes_but_a_small_one_does_not() {
        let mut heavy = empty_world();
        heavy.ship = None;
        let idle = InputState::new();
        let at = Vec2::new(30.0, 30.0);
        heavy.events.push(GameEvent::AsteroidBroken {
            pos: at,
            size: AsteroidSize::Large,
        });
        spawn_effects(&mut heavy, DT, &idle);

        let mut light = empty_world();
        light.ship = None;
        light.events.push(GameEvent::AsteroidBroken {
            pos: at,
            size: AsteroidSize::Small,
        });
        spawn_effects(&mut light, DT, &idle);

        assert_eq!(heavy.shake, LARGE_BREAK_SHAKE);
        assert_eq!(light.shake, 0.0);
    }

    #[test]
    fn a_lost_ship_breaks_into_one_debris_piece_per_edge_plus_sparks() {
        let mut state = empty_world();
        let ship = state.ship.expect("ship starts alive");
        state
            .asteroids
            .push(still_rock(ship.pos, AsteroidSize::Small));
        state.step(DT, &InputState::new());

        assert_eq!(state.debris.len(), shapes::SHIP.len());
        assert!(state.debris.iter().all(|d| d.color == theme::SHIP));
        assert!(state.particles.len() >= SHIP_SPARK_COUNT);
    }

    #[test]
    fn ship_debris_starts_where_the_hull_was() {
        let mut state = empty_world();
        let ship = state.ship.expect("ship starts alive");
        state
            .asteroids
            .push(still_rock(ship.pos, AsteroidSize::Small));
        state.step(DT, &InputState::new());

        for d in &state.debris {
            assert!(wrapped_distance(d.pos, ship.pos) < 4.0, "{:?}", d.pos);
        }
    }

    #[test]
    fn a_destroyed_saucer_shatters_into_debris_and_sparks_with_a_little_shake() {
        let mut state = empty_world();
        state.ship = None;
        let at = Vec2::new(60.0, 40.0);
        let idle = InputState::new();
        state.events.push(GameEvent::SaucerDestroyed {
            saucer: still_saucer(SaucerKind::Large, at),
        });
        spawn_effects(&mut state, DT, &idle);

        assert_eq!(state.debris.len(), shapes::SAUCER.len());
        assert!(state.debris.iter().all(|d| d.color == theme::SAUCER));
        assert_eq!(state.particles.len(), SAUCER_SPARK_COUNT_LARGE);
        assert!(state.particles.iter().all(|p| p.pos == at));
        assert_eq!(state.shake, SAUCER_SHAKE);
    }

    #[test]
    fn a_large_saucer_explodes_bigger_than_a_small_one() {
        let mut large = empty_world();
        large.ship = None;
        large.events.push(GameEvent::SaucerDestroyed {
            saucer: still_saucer(SaucerKind::Large, Vec2::new(60.0, 40.0)),
        });
        spawn_effects(&mut large, DT, &InputState::new());

        let mut small = empty_world();
        small.ship = None;
        small.events.push(GameEvent::SaucerDestroyed {
            saucer: still_saucer(SaucerKind::Small, Vec2::new(60.0, 40.0)),
        });
        spawn_effects(&mut small, DT, &InputState::new());

        assert_eq!(small.particles.len(), SAUCER_SPARK_COUNT_SMALL);
        assert!(
            large.particles.len() > small.particles.len(),
            "{large:?} vs {small:?}"
        );
    }

    fn still_saucer(kind: SaucerKind, at: Vec2<World>) -> Saucer {
        let mut saucer = Saucer::spawn(&mut Rng::new(1), kind);
        saucer.pos = at;
        saucer
    }

    fn wrapped_distance(a: Vec2<World>, b: Vec2<World>) -> f32 {
        crate::math::wrapped_delta(a, b).length()
    }
}
