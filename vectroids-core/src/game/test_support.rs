//! Shared helpers for the `game` unit tests.

use super::{DT, GameState, spawn_point};
use crate::{
    entity::{Asteroid, AsteroidSize},
    input::{Action, InputState},
    math::{Rng, Vec2},
};

/// Input with every action in `actions` held (and newly pressed).
pub(super) fn holding(actions: &[Action]) -> InputState {
    let mut input = InputState::new();
    for &a in actions {
        input.press(a);
    }
    input
}

/// A game with no asteroids and no next wave coming, for tests that are not about collisions.
pub(super) fn empty_world() -> GameState {
    let mut state = GameState::new(42);
    state.asteroids.clear();
    state.next_wave_in = Some(f32::INFINITY);
    state
}

/// A still rock of `size` at `(x, y)`.
pub(super) fn rock(x: f32, y: f32, size: AsteroidSize) -> Asteroid {
    let mut rock = Asteroid::spawn(&mut Rng::new(1), size, spawn_point());
    rock.pos = Vec2::new(x, y);
    rock.vel = Vec2::new(0.0, 0.0);
    rock
}

/// A game with one still rock just in front of the ship's nose (in bullet range).
pub(super) fn rock_ahead(size: AsteroidSize) -> GameState {
    let mut state = empty_world();
    let c = spawn_point();
    state.asteroids.push(rock(c.x, c.y + 15.0, size));
    state
}

/// Taps Fire for one step, then lets the bullet fly for half a second.
pub(super) fn fire_once(state: &mut GameState) {
    let mut input = holding(&[Action::Fire]);
    state.step(DT, &input);
    input.release(Action::Fire);
    input.end_step();
    run(state, &mut input, 0.5);
}

/// Runs whole steps covering `seconds` of game time.
pub(super) fn run(state: &mut GameState, input: &mut InputState, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        state.step(DT, input);
        input.end_step();
    }
}

/// Input with `action` pressed for exactly one step.
pub(super) fn tap(action: Action) -> InputState {
    holding(&[action])
}
