//! Saucer systems: when they appear, how they fly and shoot, and what they hit.

use super::{GameState, Scene, flow, world};
use crate::{
    collision::collides,
    config::Difficulty,
    effects::GameEvent,
    entity::{Saucer, SaucerKind},
    input::InputState,
    math::Rng,
};

/// From this score on, small (aimed) saucers can appear.
pub const SMALL_SAUCER_SCORE: u32 = 10_000;
/// Chance that a saucer is small once [`SMALL_SAUCER_SCORE`] is reached.
const SMALL_SAUCER_CHANCE: f32 = 0.6;

/// Seconds between saucers (min, max) for each difficulty.
pub const fn saucer_interval(difficulty: Difficulty) -> (f32, f32) {
    match difficulty {
        Difficulty::Easy => (20.0, 30.0),
        Difficulty::Normal => (12.0, 20.0),
        Difficulty::Hard => (7.0, 12.0),
    }
}

/// A random wait before the next saucer, within the difficulty's interval.
pub(super) fn next_saucer_delay(rng: &mut Rng, difficulty: Difficulty) -> f32 {
    let (lo, hi) = saucer_interval(difficulty);
    rng.range_f32(lo, hi)
}

/// Large saucers only, until the score reaches [`SMALL_SAUCER_SCORE`]; then mostly small.
fn pick_kind(rng: &mut Rng, score: u32) -> SaucerKind {
    if score >= SMALL_SAUCER_SCORE && rng.chance(SMALL_SAUCER_CHANCE) {
        SaucerKind::Small
    } else {
        SaucerKind::Large
    }
}

/// Counts down to the next saucer during a game; flies, fires and retires the current one.
pub(super) fn update_saucer(state: &mut GameState, dt: f32, _input: &InputState) {
    let target = state.ship.map(|s| s.pos);
    if let Some(saucer) = state.saucer.as_mut() {
        saucer.update(dt, &mut state.rng);
        if saucer.has_left() {
            state.saucer = None;
            state.saucer_timer = next_saucer_delay(&mut state.rng, state.difficulty);
        } else if let Some(bullet) = saucer.try_fire(&mut state.rng, target) {
            state.bullets.push(bullet);
        }
        return;
    }
    if !matches!(state.scene, Scene::Playing | Scene::LifeLost { .. }) {
        return;
    }
    state.saucer_timer -= dt;
    if state.saucer_timer <= 0.0 {
        let kind = pick_kind(&mut state.rng, state.score);
        state.saucer = Some(Saucer::spawn(&mut state.rng, kind));
    }
}

/// Detect, then apply: player bullets and the ship destroy the saucer (scoring), a rock
/// destroys it (no score, the rock breaks too), and saucer bullets destroy the ship.
pub(super) fn handle_saucer_collisions(state: &mut GameState, _dt: f32, _input: &InputState) {
    if let Some(saucer) = state.saucer {
        let shot = state
            .bullets
            .iter()
            .position(|b| b.from_player && collides(b, &saucer));
        let rock = state.asteroids.iter().position(|a| collides(&saucer, a));
        let rammed = state
            .ship
            .filter(|s| s.invulnerable <= 0.0 && collides(s, &saucer))
            .is_some();

        if let Some(i) = shot {
            let bullet = state.bullets.swap_remove(i);
            state.events.push(GameEvent::BulletHit { pos: bullet.pos });
            destroy_saucer(state, true);
        } else if rammed {
            destroy_saucer(state, true);
            flow::lose_ship(state);
        } else if let Some(i) = rock {
            destroy_saucer(state, false);
            world::break_asteroids(state, vec![i]);
        }
    }
    enemy_bullets_hit_ship(state);
}

/// A vulnerable ship touched by a saucer bullet is lost; the bullet is used up.
fn enemy_bullets_hit_ship(state: &mut GameState) {
    let Some(ship) = state.ship.filter(|s| s.invulnerable <= 0.0) else {
        return;
    };
    if let Some(i) = state
        .bullets
        .iter()
        .position(|b| !b.from_player && collides(b, &ship))
    {
        let bullet = state.bullets.swap_remove(i);
        state.events.push(GameEvent::BulletHit { pos: bullet.pos });
        flow::lose_ship(state);
    }
}

/// Removes the saucer, records the event, scores it if the player did it, restarts the timer.
fn destroy_saucer(state: &mut GameState, by_player: bool) {
    let Some(saucer) = state.saucer.take() else {
        return;
    };
    state.events.push(GameEvent::SaucerDestroyed { saucer });
    if by_player {
        flow::add_score(state, saucer.kind.score());
    }
    state.saucer_timer = next_saucer_delay(&mut state.rng, state.difficulty);
}

#[cfg(test)]
mod tests {
    use super::super::{DT, START_LIVES, spawn_point, test_support::*};
    use super::*;
    use crate::{
        entity::{AsteroidSize, Bullet},
        math::{Vec2, WORLD_H, WORLD_W},
    };

    /// A rock-free game with a still saucer of `kind` parked at `(x, y)`.
    fn with_saucer(kind: SaucerKind, x: f32, y: f32) -> GameState {
        let mut state = empty_world();
        let mut saucer = Saucer::spawn(&mut Rng::new(1), kind);
        saucer.pos = Vec2::new(x, y);
        saucer.vel = Vec2::new(0.0, 0.0);
        saucer.turn_cd = f32::INFINITY;
        saucer.fire_cd = f32::INFINITY;
        state.saucer = Some(saucer);
        state
    }

    #[test]
    fn a_saucer_appears_when_the_timer_runs_out_and_only_during_a_game() {
        let mut state = empty_world();
        state.saucer_timer = 0.5;
        let mut idle = InputState::new();
        run(&mut state, &mut idle, 0.4);
        assert!(state.saucer.is_none());
        run(&mut state, &mut idle, 0.2);
        assert!(state.saucer.is_some());

        let mut title = GameState::title(42);
        title.saucer_timer = 0.0;
        run(&mut title, &mut idle, 1.0);
        assert!(title.saucer.is_none(), "no saucers in attract mode");
    }

    #[test]
    fn small_saucers_only_appear_from_ten_thousand_points() {
        let mut rng = Rng::new(42);
        assert!((0..200).all(|_| pick_kind(&mut rng, SMALL_SAUCER_SCORE - 1) == SaucerKind::Large));
        let kinds: Vec<SaucerKind> = (0..200)
            .map(|_| pick_kind(&mut rng, SMALL_SAUCER_SCORE))
            .collect();
        assert!(kinds.contains(&SaucerKind::Small));
        assert!(kinds.contains(&SaucerKind::Large));
    }

    #[test]
    fn harder_difficulties_send_saucers_more_often() {
        let hi = |d| saucer_interval(d).1;
        assert!(hi(Difficulty::Hard) < hi(Difficulty::Normal));
        assert!(hi(Difficulty::Normal) < hi(Difficulty::Easy));
    }

    #[test]
    fn shooting_a_saucer_scores_200_or_1000() {
        for (kind, points) in [(SaucerKind::Large, 200), (SaucerKind::Small, 1000)] {
            let c = spawn_point();
            let mut state = with_saucer(kind, c.x, c.y + 15.0);
            fire_once(&mut state);
            assert!(state.saucer.is_none(), "{kind:?}");
            assert_eq!(state.score, points);
        }
    }

    #[test]
    fn a_destroyed_saucer_is_reported_and_restarts_the_timer() {
        let mut state = with_saucer(SaucerKind::Large, 30.0, 30.0);
        state.bullets.push(Bullet::new(
            Vec2::new(30.0, 30.0),
            Vec2::new(0.0, 0.0),
            true,
        ));
        state.saucer_timer = 0.0;
        state.step(DT, &InputState::new());

        assert!(
            state
                .events
                .iter()
                .any(|e| matches!(e, GameEvent::SaucerDestroyed { .. }))
        );
        assert!(state.saucer_timer >= saucer_interval(state.difficulty).0 - DT);
    }

    #[test]
    fn a_saucer_bullet_destroys_the_ship_without_scoring() {
        let mut state = empty_world();
        let c = spawn_point();
        state
            .bullets
            .push(Bullet::new(c, Vec2::new(0.0, 0.0), false));
        state.step(DT, &InputState::new());

        assert!(state.ship.is_none());
        assert_eq!(state.lives, START_LIVES - 1);
        assert_eq!(state.score, 0);
        assert!(state.bullets.is_empty());
    }

    #[test]
    fn an_invulnerable_ship_ignores_saucer_bullets() {
        let mut state = empty_world();
        if let Some(ship) = state.ship.as_mut() {
            ship.invulnerable = 1.0;
        }
        state
            .bullets
            .push(Bullet::new(spawn_point(), Vec2::new(0.0, 0.0), false));
        state.step(DT, &InputState::new());
        assert!(state.ship.is_some());
    }

    #[test]
    fn ramming_a_saucer_loses_the_ship_but_scores_it() {
        let c = spawn_point();
        let mut state = with_saucer(SaucerKind::Large, c.x + 2.0, c.y);
        state.step(DT, &InputState::new());

        assert!(state.saucer.is_none());
        assert!(state.ship.is_none());
        assert_eq!(state.score, 200);
    }

    #[test]
    fn a_rock_destroys_a_saucer_and_breaks_without_scoring() {
        let mut state = with_saucer(SaucerKind::Large, 30.0, 30.0);
        state.wave = 2;
        state.asteroids.push(rock(32.0, 30.0, AsteroidSize::Large));
        state.step(DT, &InputState::new());

        assert!(state.saucer.is_none());
        assert_eq!(state.asteroids.len(), 2, "the rock split");
        assert_eq!(state.score, 0);
    }

    #[test]
    fn a_saucer_that_crosses_the_screen_leaves() {
        let mut state = empty_world();
        state.ship = None; // keep it out of harm's way
        let mut saucer = Saucer::spawn(&mut Rng::new(3), SaucerKind::Large);
        saucer.fire_cd = f32::INFINITY;
        saucer.pos.y = WORLD_H / 2.0;
        state.saucer = Some(saucer);
        let mut idle = InputState::new();
        run(
            &mut state,
            &mut idle,
            WORLD_W / SaucerKind::Large.speed() + 0.2,
        );
        assert!(state.saucer.is_none());
    }

    #[test]
    fn the_next_batch_of_rocks_waits_for_the_saucer_to_go() {
        let mut state = with_saucer(SaucerKind::Large, 10.0, 10.0);
        state.ship = None;
        state.next_wave_in = None;
        let mut idle = InputState::new();
        run(&mut state, &mut idle, 3.0);
        assert!(state.asteroids.is_empty(), "a saucer is still flying");

        state.saucer = None;
        run(&mut state, &mut idle, 2.5);
        assert!(!state.asteroids.is_empty());
    }
}
