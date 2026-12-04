//! Integration tests for the core gameplay: splitting, scoring and bullet rules,
//! driven only through the public API, as a front-end would use it.

use vectroids_core::{
    Action, Asteroid, AsteroidSize, Bullet, DT, GameState, InputState, Rng, Vec2, WORLD_H, WORLD_W,
    World,
};

/// Gap between the world centre and where test rocks sit: inside bullet range,
/// far enough that nothing is touching before the shot.
const ROCK_GAP: f32 = 15.0;

fn holding(actions: &[Action]) -> InputState {
    let mut input = InputState::new();
    for &action in actions {
        input.press(action);
    }
    input
}

fn run(state: &mut GameState, input: &mut InputState, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        state.step(DT, input);
        input.end_step();
    }
}

fn centre() -> Vec2<World> {
    Vec2::new(WORLD_W * 0.5, WORLD_H * 0.5)
}

/// A world with no ship (and hence no respawn interference inside one step), one
/// motionless rock `ROCK_GAP` above the centre, and a player bullet parked inside it.
/// Set in wave 3, the first wave where rocks of every size split.
fn with_pending_shot(size: AsteroidSize) -> GameState {
    let mut state = GameState::new(42);
    state.wave = 3;
    state.ship = None;
    state.asteroids.clear();
    let at = centre() + Vec2::new(0.0, ROCK_GAP);
    let mut rock = Asteroid::spawn(&mut Rng::new(1), size, centre());
    rock.pos = at;
    rock.vel = Vec2::new(0.0, 0.0);
    rock.spin = 0.0;
    state.asteroids.push(rock);
    state
        .bullets
        .push(Bullet::new(at, Vec2::new(0.0, 0.0), true));
    state
}

#[test]
fn a_large_rock_splits_into_exactly_two_mediums_for_20_points() {
    let mut state = with_pending_shot(AsteroidSize::Large);
    let mut idle = InputState::new();
    run(&mut state, &mut idle, DT);

    assert_eq!(state.score, 20);
    assert_eq!(state.asteroids.len(), 2);
    assert!(
        state
            .asteroids
            .iter()
            .all(|a| a.size == AsteroidSize::Medium)
    );
    assert!(state.bullets.is_empty(), "the shot is consumed");
}

#[test]
fn a_medium_rock_splits_into_two_smalls_for_50_points() {
    let mut state = with_pending_shot(AsteroidSize::Medium);
    let mut idle = InputState::new();
    run(&mut state, &mut idle, DT);

    assert_eq!(state.score, 50);
    assert_eq!(state.asteroids.len(), 2);
    assert!(
        state
            .asteroids
            .iter()
            .all(|a| a.size == AsteroidSize::Small)
    );
}

#[test]
fn a_small_rock_vanishes_for_100_points() {
    let mut state = with_pending_shot(AsteroidSize::Small);
    let mut idle = InputState::new();
    run(&mut state, &mut idle, DT);

    assert_eq!(state.score, 100);
    assert!(state.asteroids.is_empty());
}

#[test]
fn bullets_expire_after_their_ttl() {
    let mut state = GameState::new(42);
    state.asteroids.clear();
    let mut tap = holding(&[Action::Fire]);
    state.step(DT, &tap);
    tap.release(Action::Fire);
    tap.end_step();
    assert_eq!(state.player_bullets(), 1);

    run(&mut state, &mut tap, 1.2);
    assert!(state.bullets.is_empty());
}

#[test]
fn holding_fire_never_keeps_more_than_four_bullets() {
    let mut state = GameState::new(42);
    state.asteroids.clear();
    let mut trigger = holding(&[Action::Fire]);
    for _ in 0..(1.0 / DT) as usize {
        state.step(DT, &trigger);
        trigger.end_step();
        assert!(
            state.player_bullets() <= 4,
            "{} bullets in flight",
            state.player_bullets()
        );
    }
    assert_eq!(state.player_bullets(), 4, "the gun reaches its cadence");
}

#[test]
fn a_saucer_bullet_breaks_a_rock_without_scoring() {
    let mut state = GameState::new(42);
    state.ship = None;
    state.asteroids.clear();
    let at = Vec2::new(30.0, 30.0);
    let mut rock = Asteroid::spawn(&mut Rng::new(1), AsteroidSize::Small, centre());
    rock.pos = at;
    rock.vel = Vec2::new(0.0, 0.0);
    state.asteroids.push(rock);
    state
        .bullets
        .push(Bullet::new(at, Vec2::new(0.0, 0.0), false));
    let mut idle = InputState::new();
    run(&mut state, &mut idle, DT);

    assert!(state.asteroids.is_empty(), "the rock is gone");
    assert_eq!(state.score, 0, "enemy shots never score");
    assert!(state.bullets.is_empty(), "the shot is consumed");
}
