//! Per-step world systems: movement, firing, collisions and visual effects.

use super::{GameState, flow};
use crate::{
    collision::{collides, collision_pairs, first_hits, remove_indices},
    effects::GameEvent,
    entity::HyperspaceOutcome,
    input::{Action, InputState},
};

pub(super) fn update_stars(state: &mut GameState, dt: f32, _input: &InputState) {
    for star in &mut state.stars {
        star.update(dt);
    }
}

pub(super) fn update_ship(state: &mut GameState, dt: f32, input: &InputState) {
    let live = state.player_bullets();
    let Some(ship) = state.ship.as_mut() else {
        return;
    };
    ship.update(dt, input);
    if let Some(bullet) = ship.try_fire(input, live) {
        state.bullets.push(bullet);
    }
    if input.was_pressed(Action::Hyperspace)
        && ship.try_hyperspace(&mut state.rng) == Some(HyperspaceOutcome::Exploded)
    {
        flow::lose_ship(state);
    }
}

pub(super) fn update_bullets(state: &mut GameState, dt: f32, _input: &InputState) {
    state.bullets.retain_mut(|b| {
        b.update(dt);
        b.is_alive()
    });
}

pub(super) fn update_asteroids(state: &mut GameState, dt: f32, _input: &InputState) {
    for asteroid in &mut state.asteroids {
        asteroid.update(dt);
    }
}

/// Detects hits first, then applies them: bullets break rocks (player bullets score),
/// and a vulnerable ship that touches a rock is lost and breaks that rock too.
pub(super) fn handle_collisions(state: &mut GameState, _dt: f32, _input: &InputState) {
    let hits = first_hits(&collision_pairs(&state.bullets, &state.asteroids));
    let mut broken: Vec<usize> = hits.iter().map(|&(_, rock)| rock).collect();
    for &(bullet, rock) in &hits {
        state.events.push(GameEvent::BulletHit {
            pos: state.bullets[bullet].pos,
        });
        if state.bullets[bullet].from_player {
            flow::add_score(state, state.asteroids[rock].size.score());
        }
    }
    remove_indices(&mut state.bullets, hits.iter().map(|&(b, _)| b).collect());

    let vulnerable_ship = state.ship.filter(|s| s.invulnerable <= 0.0);
    if let Some(ship) = vulnerable_ship
        && let Some(rock) = state.asteroids.iter().position(|a| collides(&ship, a))
    {
        if !broken.contains(&rock) {
            flow::add_score(state, state.asteroids[rock].size.score());
            broken.push(rock);
        }
        flow::lose_ship(state);
    }
    break_asteroids(state, broken);
}

/// Replaces the rocks at `indices` with their split pieces (small rocks, and rocks the wave
/// doesn't split — see [`flow::rocks_split`] — just vanish).
pub(super) fn break_asteroids(state: &mut GameState, indices: Vec<usize>) {
    let mut pieces = Vec::new();
    for &i in &indices {
        let Some(rock) = state.asteroids.get(i) else {
            continue;
        };
        state.events.push(GameEvent::AsteroidBroken {
            pos: rock.pos,
            size: rock.size,
        });
        if flow::rocks_split(state.wave, rock.size)
            && let Some(pair) = rock.split(&mut state.rng)
        {
            pieces.extend(pair);
        }
    }
    remove_indices(&mut state.asteroids, indices);
    state.asteroids.extend(pieces);
}

/// Ages particles and debris, drops the expired ones and lets screen shake settle.
pub(super) fn update_particles(state: &mut GameState, dt: f32, _input: &InputState) {
    state.shake = (state.shake - dt).max(0.0);
    state.particles.retain_mut(|p| {
        p.update(dt);
        p.is_alive()
    });
    state.debris.retain_mut(|d| {
        d.update(dt);
        d.is_alive()
    });
}

#[cfg(test)]
mod tests {
    use super::super::{DT, RESPAWN_DELAY, START_LIVES, spawn_point, test_support::*};
    use super::*;
    use crate::{
        entity::{AsteroidSize, Bullet, MIN_SPAWN_DISTANCE},
        math::{Vec2, WORLD_H, WORLD_W, wrapped_delta},
    };

    #[test]
    fn holding_fire_keeps_at_most_four_player_bullets() {
        let mut state = empty_world();
        let mut input = holding(&[Action::Fire]);
        for _ in 0..240 {
            state.step(DT, &input);
            input.end_step();
            assert!(state.player_bullets() <= 4);
        }
        assert_eq!(state.player_bullets(), 4);
    }

    #[test]
    fn bullets_expire_after_their_ttl() {
        let mut state = empty_world();
        let mut tap = holding(&[Action::Fire]);
        state.step(DT, &tap);
        tap.release(Action::Fire);
        tap.end_step();
        assert_eq!(state.bullets.len(), 1);

        run(&mut state, &mut tap, 1.2);
        assert!(state.bullets.is_empty());
    }

    #[test]
    fn a_tap_shorter_than_a_step_still_fires() {
        let mut state = GameState::new(42);
        let mut input = InputState::new();
        input.press(Action::Fire);
        input.release(Action::Fire);
        state.step(DT, &input);
        assert_eq!(state.bullets.len(), 1);
    }

    #[test]
    fn hyperspace_explosion_removes_the_ship() {
        // Find a seed whose first in-game jump explodes, then check the game reacts.
        let seed = (0..10_000u64)
            .find(|&s| {
                let mut state = GameState::new(s);
                state.ship.as_mut().is_some_and(|ship| {
                    ship.try_hyperspace(&mut state.rng) == Some(HyperspaceOutcome::Exploded)
                })
            })
            .expect("some seed explodes");
        let mut state = GameState::new(seed);
        state.step(DT, &holding(&[Action::Hyperspace]));

        assert!(state.ship.is_none());
        assert_eq!(
            state.scene,
            super::super::Scene::LifeLost {
                timer: RESPAWN_DELAY - DT
            }
        );
    }

    #[test]
    fn new_games_spawn_four_large_asteroids_away_from_the_ship() {
        let state = GameState::new(42);
        let ship = state.ship.expect("ship starts alive").pos;

        assert_eq!(state.asteroids.len(), 4);
        assert!(
            state
                .asteroids
                .iter()
                .all(|a| a.size == AsteroidSize::Large)
        );
        assert!(
            state
                .asteroids
                .iter()
                .all(|a| { wrapped_delta(ship, a.pos).length() >= MIN_SPAWN_DISTANCE })
        );
        assert!(state.asteroids.iter().all(|a| {
            a.pos.x == 0.0 || a.pos.x == WORLD_W || a.pos.y == 0.0 || a.pos.y == WORLD_H
        }));
    }

    #[test]
    fn asteroids_drift_and_stay_inside_the_world() {
        let mut state = GameState::new(42);
        state.ship = None; // nothing for the rocks to hit
        let mut idle = InputState::new();
        run(&mut state, &mut idle, 3.0);

        assert_eq!(state.asteroids.len(), 4);
        for a in &state.asteroids {
            assert!((0.0..=WORLD_W).contains(&a.pos.x), "{:?}", a.pos);
            assert!((0.0..=WORLD_H).contains(&a.pos.y), "{:?}", a.pos);
        }
    }

    #[test]
    fn same_seed_and_input_give_the_same_world() {
        let script = [
            Action::Thrust,
            Action::RotateLeft,
            Action::Fire,
            Action::Hyperspace,
        ];
        let play = || {
            let mut state = GameState::new(7);
            let mut input = holding(&script);
            run(&mut state, &mut input, 3.0);
            (state.ship.map(|s| s.pos), state.bullets.len())
        };
        assert_eq!(play(), play());
    }

    #[test]
    fn in_wave_one_a_shot_rock_vanishes_without_splitting() {
        let mut state = rock_ahead(AsteroidSize::Large);
        fire_once(&mut state);

        assert_eq!(state.score, 20);
        assert!(state.asteroids.is_empty());
    }

    #[test]
    fn shooting_a_large_rock_splits_it_into_two_medium_and_scores_20() {
        let mut state = rock_ahead(AsteroidSize::Large);
        state.wave = 2;
        fire_once(&mut state);

        assert_eq!(state.score, 20);
        assert_eq!(state.asteroids.len(), 2);
        assert!(
            state
                .asteroids
                .iter()
                .all(|a| a.size == AsteroidSize::Medium)
        );
        assert!(state.bullets.is_empty(), "the bullet is used up");
    }

    #[test]
    fn a_medium_rock_shot_in_wave_two_vanishes_but_splits_from_wave_three() {
        let mut state = rock_ahead(AsteroidSize::Medium);
        state.wave = 2;
        fire_once(&mut state);
        assert_eq!(state.score, 50);
        assert!(state.asteroids.is_empty());

        let mut state = rock_ahead(AsteroidSize::Medium);
        state.wave = 3;
        fire_once(&mut state);
        assert_eq!(state.asteroids.len(), 2);
        assert!(
            state
                .asteroids
                .iter()
                .all(|a| a.size == AsteroidSize::Small)
        );
    }

    #[test]
    fn shooting_a_small_rock_removes_it_and_scores_100() {
        let mut state = rock_ahead(AsteroidSize::Small);
        fire_once(&mut state);

        assert_eq!(state.score, 100);
        assert!(state.asteroids.is_empty());
    }

    #[test]
    fn one_bullet_breaks_only_one_of_two_overlapping_rocks() {
        let mut state = rock_ahead(AsteroidSize::Small);
        let c = spawn_point();
        state
            .asteroids
            .push(rock(c.x, c.y + 15.5, AsteroidSize::Small));
        fire_once(&mut state);

        assert_eq!(state.score, 100);
        assert_eq!(state.asteroids.len(), 1);
    }

    #[test]
    fn enemy_bullets_break_rocks_without_scoring() {
        let mut state = empty_world();
        state.ship = None;
        state.asteroids.push(rock(20.0, 20.0, AsteroidSize::Small));
        state.bullets.push(Bullet::new(
            Vec2::new(20.0, 20.0),
            Vec2::new(0.0, 0.0),
            false,
        ));
        state.step(DT, &InputState::new());

        assert!(state.asteroids.is_empty());
        assert_eq!(state.score, 0);
    }

    #[test]
    fn hitting_a_rock_loses_a_life_and_breaks_the_rock() {
        let mut state = empty_world();
        state.wave = 2;
        let c = spawn_point();
        state
            .asteroids
            .push(rock(c.x + 2.0, c.y, AsteroidSize::Large));
        state.step(DT, &InputState::new());

        assert!(state.ship.is_none());
        assert_eq!(state.lives, START_LIVES - 1);
        assert_eq!(state.asteroids.len(), 2);
    }

    #[test]
    fn an_invulnerable_ship_passes_through_rocks() {
        let mut state = empty_world();
        let c = spawn_point();
        state
            .asteroids
            .push(rock(c.x + 2.0, c.y, AsteroidSize::Large));
        if let Some(ship) = state.ship.as_mut() {
            ship.invulnerable = 1.0;
        }
        state.step(DT, &InputState::new());

        assert!(state.ship.is_some());
        assert_eq!(state.lives, START_LIVES);
        assert_eq!(state.asteroids.len(), 1);
    }
}
