//! Game flow: scenes, waves, lives, extra lives and respawning.

use super::{
    GameState, RESPAWN_CLEAR_RADIUS, RESPAWN_DELAY, RESPAWN_INVULNERABILITY, START_LIVES, Scene,
    spawn_point,
};
use crate::{
    effects::GameEvent,
    entity::{Asteroid, AsteroidSize, Ship},
    input::{Action, InputState},
    math::{Rng, Vec2, World, wrapped_delta},
    score::INITIALS_LEN,
};

/// An extra life is awarded every time the score passes a multiple of this.
pub const EXTRA_LIFE_EVERY: u32 = 10_000;
/// Large asteroids in wave 1; each later wave adds one.
const FIRST_WAVE_ASTEROIDS: usize = 4;
/// No wave starts with more large asteroids than this.
pub const MAX_WAVE_ASTEROIDS: usize = 11;
/// Seconds between clearing a wave and the next one appearing.
pub const WAVE_CLEAR_DELAY: f32 = 2.0;
/// Seconds each wave lasts before the next one starts.
pub const WAVE_DURATION: f32 = 45.0;

/// Large asteroids that wave `wave` (1-based) starts with: 4, 5, 6, … capped at 11.
pub fn wave_asteroid_count(wave: u32) -> usize {
    let extra = usize::try_from(wave.saturating_sub(1)).unwrap_or(usize::MAX);
    FIRST_WAVE_ASTEROIDS
        .saturating_add(extra)
        .min(MAX_WAVE_ASTEROIDS)
}

/// Speed multiplier for a wave's rocks: slow in wave 1, full speed by wave 3, then
/// 5 % faster per wave up to 1.3×.
pub fn wave_speed(wave: u32) -> f32 {
    match wave {
        0 | 1 => 0.55,
        2 => 0.65,
        n => (1.0 + 0.05 * (n - 3) as f32).min(1.3),
    }
}

/// Whether a shot rock of `size` breaks into smaller pieces in `wave`: never in wave 1,
/// only large rocks in wave 2 (mediums just vanish), every size from wave 3 on.
pub fn rocks_split(wave: u32, size: AsteroidSize) -> bool {
    match wave {
        0 | 1 => false,
        2 => size == AsteroidSize::Large,
        _ => true,
    }
}

/// The large asteroids for `wave`, spawned on the edges away from `avoid`.
pub(super) fn wave_asteroids(rng: &mut Rng, wave: u32, avoid: Vec2<World>) -> Vec<Asteroid> {
    (0..wave_asteroid_count(wave))
        .map(|_| {
            let mut rock = Asteroid::spawn(rng, AsteroidSize::Large, avoid);
            rock.vel = rock.vel * wave_speed(wave);
            rock
        })
        .collect()
}

/// Adds `points` during a game and awards an extra life for each multiple of
/// [`EXTRA_LIFE_EVERY`] passed.
pub(super) fn add_score(state: &mut GameState, points: u32) {
    if !matches!(state.scene, Scene::Playing | Scene::LifeLost { .. }) {
        return;
    }
    state.score = state.score.saturating_add(points);
    // `u32::MAX` (never a multiple of EXTRA_LIFE_EVERY) means "no more extra lives": once the
    // threshold can't grow any more, stop, or a maxed-out score would loop here forever.
    while state.score >= state.next_extra_life && state.next_extra_life != u32::MAX {
        state.lives = state.lives.saturating_add(1);
        state.next_extra_life = state.next_extra_life.saturating_add(EXTRA_LIFE_EVERY);
    }
}

/// Removes the ship and costs a life: respawn later if lives remain, otherwise game over.
pub(super) fn lose_ship(state: &mut GameState) {
    if let Some(ship) = state.ship.take() {
        state.events.push(GameEvent::ShipLost { ship });
    }
    state.lives = state.lives.saturating_sub(1);
    state.set_scene(if state.lives > 0 {
        Scene::LifeLost {
            timer: RESPAWN_DELAY,
        }
    } else {
        Scene::GameOver {
            enter_name: state
                .high_scores
                .qualifies(state.score)
                .then(|| "A".to_string()),
        }
    });
}

/// Once every rock and the saucer are gone, waits [`WAVE_CLEAR_DELAY`] and then spawns the next wave.
pub(super) fn check_wave(state: &mut GameState, dt: f32, _input: &InputState) {
    let in_game = matches!(state.scene, Scene::Playing | Scene::LifeLost { .. });
    if !in_game {
        return;
    }
    state.wave_time -= dt;
    if state.wave_time <= 0.0 {
        state.wave = state.wave.saturating_add(1);
        state.wave_time = WAVE_DURATION;
    }
    if !state.asteroids.is_empty() || state.saucer.is_some() {
        return;
    }
    let left = state.next_wave_in.map_or(WAVE_CLEAR_DELAY, |t| t - dt);
    if left > 0.0 {
        state.next_wave_in = Some(left);
        return;
    }
    state.next_wave_in = None;
    let avoid = state.ship.map_or(spawn_point(), |s| s.pos);
    state.asteroids = wave_asteroids(&mut state.rng, state.wave, avoid);
}

/// Scene transitions: start a game, cycle attract screens, respawn, leave game over.
pub(super) fn update_scene(state: &mut GameState, dt: f32, input: &InputState) {
    let confirm = input.was_pressed(Action::Confirm);
    match state.scene {
        Scene::Title | Scene::HighScores if confirm => start_game(state),
        Scene::LifeLost { timer } => {
            let timer = (timer - dt).max(0.0);
            if timer <= 0.0 && spawn_area_clear(state) {
                let mut ship = Ship::new(spawn_point());
                ship.invulnerable = RESPAWN_INVULNERABILITY;
                state.ship = Some(ship);
                state.set_scene(Scene::Playing);
            } else {
                state.scene = Scene::LifeLost { timer };
            }
        }
        Scene::GameOver { enter_name: None } if confirm => state.set_scene(Scene::HighScores),
        Scene::GameOver {
            enter_name: Some(_),
        } => update_name_entry(state, input),
        _ => {}
    }
}

/// Arcade-style initials (the TUI): Left/Right cycle the last letter, Fire/Confirm lock it in.
/// Locking the last of [`INITIALS_LEN`] letters saves the name to the table and shows it.
/// The GUI types a full name instead and calls [`GameState::submit_name`].
fn update_name_entry(state: &mut GameState, input: &InputState) {
    let Scene::GameOver {
        enter_name: Some(name),
    } = &mut state.scene
    else {
        return;
    };
    if input.was_pressed(Action::RotateRight) {
        cycle_last_letter(name, 1);
    }
    if input.was_pressed(Action::RotateLeft) {
        cycle_last_letter(name, 25);
    }
    if !(input.was_pressed(Action::Fire) || input.was_pressed(Action::Confirm)) {
        return;
    }
    if name.len() < INITIALS_LEN {
        name.push('A');
        return;
    }
    let name = std::mem::take(name);
    if let Ok(Some(_)) = state.high_scores.insert(&name, state.score) {
        state.unsaved_scores = true;
    }
    state.set_scene(Scene::HighScores);
}

/// Moves the last letter of `name` `step` places forward through A–Z, wrapping around.
fn cycle_last_letter(name: &mut String, step: u8) {
    if let Some(last) = name.pop() {
        let index = u8::try_from(last).map_or(0, |b| b.wrapping_sub(b'A') % 26);
        name.push(char::from(b'A' + (index + step) % 26));
    }
}

/// Resets score, lives and waves and puts a fresh ship in the centre of wave 1.
fn start_game(state: &mut GameState) {
    state.score = 0;
    state.lives = START_LIVES;
    state.next_extra_life = EXTRA_LIFE_EVERY;
    state.wave = 1;
    state.wave_time = WAVE_DURATION;
    state.next_wave_in = None;
    state.bullets.clear();
    state.saucer = None;
    state.saucer_timer = super::saucers::next_saucer_delay(&mut state.rng, state.difficulty);
    state.asteroids = wave_asteroids(&mut state.rng, 1, spawn_point());
    state.ship = Some(Ship::new(spawn_point()));
    state.set_scene(Scene::Playing);
}

/// True when no asteroid (edge included) is within [`RESPAWN_CLEAR_RADIUS`] of the spawn point.
fn spawn_area_clear(state: &GameState) -> bool {
    let centre = spawn_point();
    state
        .asteroids
        .iter()
        .all(|a| wrapped_delta(centre, a.pos).length() >= RESPAWN_CLEAR_RADIUS + a.size.radius())
}

#[cfg(test)]
mod tests {
    use super::super::{DT, test_support::*};
    use super::*;

    fn life_lost(timer: f32) -> GameState {
        let mut state = empty_world();
        state.ship = None;
        state.set_scene(Scene::LifeLost { timer });
        state
    }

    #[test]
    fn the_title_screen_has_no_ship_and_confirm_starts_wave_one() {
        let mut state = GameState::title(42);
        state.score = 500;
        assert!(state.ship.is_none());
        assert_eq!(state.scene, Scene::Title);

        state.step(DT, &tap(Action::Confirm));
        assert_eq!(state.scene, Scene::Playing);
        assert!(state.ship.is_some());
        assert_eq!((state.score, state.lives, state.wave), (0, START_LIVES, 1));
        assert_eq!(state.asteroids.len(), 4);
    }

    #[test]
    fn the_title_screen_stays_put_until_confirm() {
        let mut state = GameState::title(42);
        let mut idle = InputState::new();
        run(&mut state, &mut idle, 30.0);
        assert_eq!(state.scene, Scene::Title);
    }

    #[test]
    fn the_high_score_table_stays_put_until_confirm() {
        let mut state = GameState::title(42);
        state.set_scene(Scene::HighScores);
        let mut idle = InputState::new();
        run(&mut state, &mut idle, 30.0);
        assert_eq!(state.scene, Scene::HighScores);
    }

    #[test]
    fn the_wave_advances_when_its_minute_is_up() {
        let mut state = GameState::new(42);
        state.ship = None;
        state.scene = Scene::LifeLost {
            timer: f32::INFINITY,
        };
        let mut idle = InputState::new();
        run(&mut state, &mut idle, WAVE_DURATION - 1.0);
        assert_eq!(state.wave, 1);
        run(&mut state, &mut idle, 2.0);
        assert_eq!(state.wave, 2);
        assert!(state.wave_time > WAVE_DURATION - 1.5);
    }

    #[test]
    fn pause_freezes_the_world_until_pressed_again() {
        let mut state = GameState::new(42);
        let mut thrust = holding(&[Action::Thrust]);
        state.step(DT, &tap(Action::Pause));
        assert_eq!(state.scene, Scene::Paused);

        let before = (
            state.ship.map(|s| s.pos),
            state.asteroids[0].pos,
            state.elapsed,
        );
        run(&mut state, &mut thrust, 1.0);
        let after = (
            state.ship.map(|s| s.pos),
            state.asteroids[0].pos,
            state.elapsed,
        );
        assert_eq!(before, after);

        state.step(DT, &tap(Action::Pause));
        assert_eq!(state.scene, Scene::Playing);
        assert!(state.elapsed > after.2);
    }

    #[test]
    fn pause_does_nothing_on_the_title_screen() {
        let mut state = GameState::title(42);
        state.step(DT, &tap(Action::Pause));
        assert_eq!(state.scene, Scene::Title);
    }

    #[test]
    fn wave_one_rocks_are_slow_and_later_waves_speed_up_to_a_cap() {
        assert!(wave_speed(1) < wave_speed(2));
        assert!(wave_speed(2) < wave_speed(3));
        assert_eq!(wave_speed(3), 1.0);
        assert_eq!(wave_speed(50), 1.3);
        let speed = |wave| {
            let rocks = wave_asteroids(&mut Rng::new(42), wave, spawn_point());
            rocks.iter().map(|r| r.vel.length()).sum::<f32>() / rocks.len() as f32
        };
        assert!(speed(1) < speed(3) * 0.6);
    }

    #[test]
    fn rocks_split_more_as_the_waves_go_on() {
        use AsteroidSize::{Large, Medium, Small};
        assert!(!rocks_split(1, Large) && !rocks_split(1, Medium));
        assert!(rocks_split(2, Large));
        assert!(!rocks_split(2, Medium), "wave 2 mediums just vanish");
        assert!(rocks_split(3, Large) && rocks_split(3, Medium));
        assert!(rocks_split(9, Medium));
        // Small rocks never have pieces to split into; `Asteroid::split` returns None.
        assert!(rocks_split(9, Small));
    }

    #[test]
    fn waves_grow_by_one_rock_and_cap_at_eleven() {
        let counts: Vec<usize> = (1..=9).map(wave_asteroid_count).collect();
        assert_eq!(counts, [4, 5, 6, 7, 8, 9, 10, 11, 11]);
        assert_eq!(wave_asteroid_count(u32::MAX), MAX_WAVE_ASTEROIDS);
    }

    #[test]
    fn clearing_the_rocks_early_brings_a_fresh_batch_of_the_same_wave() {
        let mut state = GameState::new(42);
        state.asteroids.clear();
        let mut idle = InputState::new();

        run(&mut state, &mut idle, WAVE_CLEAR_DELAY - 0.1);
        assert!(state.asteroids.is_empty());

        run(&mut state, &mut idle, 0.2);
        assert_eq!(state.wave, 1);
        assert_eq!(state.asteroids.len(), 4);
        assert_eq!(state.next_wave_in, None);
    }

    #[test]
    fn a_batch_after_the_minute_uses_the_next_wave() {
        let mut state = GameState::new(42);
        state.asteroids.clear();
        state.wave_time = 0.5;
        let mut idle = InputState::new();
        run(&mut state, &mut idle, WAVE_CLEAR_DELAY + 0.1);
        assert_eq!(state.wave, 2);
        assert_eq!(state.asteroids.len(), 5);
    }

    #[test]
    fn an_extra_life_is_awarded_every_ten_thousand_points() {
        let mut state = GameState::new(42);
        add_score(&mut state, 9_990);
        assert_eq!(state.lives, START_LIVES);
        add_score(&mut state, 20);
        assert_eq!(state.lives, START_LIVES + 1);
        add_score(&mut state, 20_000);
        assert_eq!(state.lives, START_LIVES + 3);
        assert_eq!(state.next_extra_life, 40_000);
    }

    #[test]
    fn nothing_scores_outside_a_game() {
        let mut state = GameState::title(42);
        add_score(&mut state, 100);
        assert_eq!(state.score, 0);
    }

    #[test]
    fn a_lost_ship_respawns_in_the_centre_after_the_delay() {
        let mut state = life_lost(RESPAWN_DELAY);
        let mut idle = InputState::new();

        run(&mut state, &mut idle, RESPAWN_DELAY - 0.1);
        assert!(state.ship.is_none());
        run(&mut state, &mut idle, 0.2);
        assert_eq!(state.ship.map(|s| s.pos), Some(spawn_point()));
        assert_eq!(state.scene, Scene::Playing);
    }

    #[test]
    fn a_respawned_ship_is_briefly_invulnerable() {
        let mut state = life_lost(DT / 2.0);
        state.step(DT, &InputState::new());

        let ship = state.ship.expect("respawned");
        assert!(ship.invulnerable > RESPAWN_INVULNERABILITY - 0.1);
    }

    #[test]
    fn respawn_waits_until_the_centre_is_clear() {
        let mut state = life_lost(0.1);
        let c = spawn_point();
        state
            .asteroids
            .push(rock(c.x + 10.0, c.y, AsteroidSize::Large));
        let mut idle = InputState::new();

        run(&mut state, &mut idle, 1.0);
        assert!(state.ship.is_none(), "a rock sits on the spawn point");

        state.asteroids.clear();
        run(&mut state, &mut idle, DT);
        assert!(state.ship.is_some());
    }

    #[test]
    fn losing_the_last_life_ends_the_game_without_respawn() {
        let mut state = empty_world();
        state.lives = 1;
        let c = spawn_point();
        state.asteroids.push(rock(c.x, c.y, AsteroidSize::Small));
        let mut idle = InputState::new();
        run(&mut state, &mut idle, RESPAWN_DELAY + 1.0);

        assert_eq!(state.lives, 0);
        assert!(state.ship.is_none());
        assert!(state.is_game_over());
    }

    /// Loses the last life with `score` points on the board.
    fn game_over_with(score: u32) -> GameState {
        let mut state = empty_world();
        state.lives = 1;
        state.score = score;
        lose_ship(&mut state);
        state
    }

    #[test]
    fn a_qualifying_score_asks_for_initials() {
        assert_eq!(
            game_over_with(500).scene,
            Scene::GameOver {
                enter_name: Some("A".to_string())
            }
        );
        assert_eq!(
            game_over_with(0).scene,
            Scene::GameOver { enter_name: None }
        );
    }

    #[test]
    fn initials_are_chosen_with_rotate_and_locked_with_fire() {
        let mut state = game_over_with(500);
        for action in [
            Action::RotateLeft, // A -> Z
            Action::Fire,
            Action::RotateRight, // A -> B
            Action::RotateRight, // B -> C
            Action::Confirm,
        ] {
            state.step(DT, &tap(action));
        }
        assert_eq!(
            state.scene,
            Scene::GameOver {
                enter_name: Some("ZCA".to_string())
            }
        );

        state.step(DT, &tap(Action::Fire));
        assert_eq!(state.scene, Scene::HighScores);
        assert_eq!(state.high_scores.entries()[0].name, "ZCA");
        assert_eq!(state.high_scores.entries()[0].score, 500);
    }

    #[test]
    fn an_entered_name_is_handed_out_for_saving_exactly_once() {
        let mut state = game_over_with(500);
        assert!(state.take_scores_to_save().is_none());
        for _ in 0..INITIALS_LEN {
            state.step(DT, &tap(Action::Fire));
        }
        assert!(state.take_scores_to_save().is_some());
        assert!(state.take_scores_to_save().is_none());
    }

    #[test]
    fn a_typed_full_name_goes_into_the_table_and_is_saved_once() {
        let mut state = game_over_with(500);
        assert_eq!(state.submit_name("  Ridwan Alam ").ok(), Some(Some(0)));
        assert_eq!(state.scene, Scene::HighScores);
        assert_eq!(state.high_scores.entries()[0].name, "Ridwan Alam");
        assert!(state.take_scores_to_save().is_some());
        assert!(state.take_scores_to_save().is_none());
    }

    #[test]
    fn a_bad_typed_name_is_an_error_and_keeps_asking() {
        let mut state = game_over_with(500);
        assert!(state.submit_name("").is_err());
        assert!(state.submit_name("way too long for the table").is_err());
        assert!(matches!(
            state.scene,
            Scene::GameOver {
                enter_name: Some(_)
            }
        ));
        assert!(state.high_scores.entries().is_empty());
    }

    #[test]
    fn submitting_a_name_outside_name_entry_does_nothing() {
        let mut state = game_over_with(0);
        assert!(matches!(state.submit_name("ANN"), Ok(None)));
        assert_eq!(state.scene, Scene::GameOver { enter_name: None });
        assert!(state.high_scores.entries().is_empty());
    }

    #[test]
    fn the_high_score_shows_the_live_score_once_it_beats_the_table() {
        let mut state = GameState::new(42);
        state.high_scores.insert("ANN", 300).unwrap();
        state.score = 100;
        assert_eq!(state.high_score(), 300);
        state.score = 400;
        assert_eq!(state.high_score(), 400);
    }

    #[test]
    fn confirm_after_game_over_shows_high_scores_then_starts_a_new_game() {
        let mut state = empty_world();
        state.ship = None;
        state.lives = 0;
        state.score = 1234;
        state.set_scene(Scene::GameOver { enter_name: None });

        state.step(DT, &tap(Action::Confirm));
        assert_eq!(state.scene, Scene::HighScores);
        assert_eq!(state.score, 1234, "the final score stays visible");

        state.step(DT, &tap(Action::Confirm));
        assert_eq!(state.scene, Scene::Playing);
        assert_eq!((state.score, state.lives), (0, START_LIVES));
    }

    #[test]
    fn a_maxed_out_score_stops_granting_lives_instead_of_looping() {
        let mut state = GameState::new(42);
        state.score = u32::MAX - 5;
        state.next_extra_life = u32::MAX - 10;
        let lives = state.lives;

        add_score(&mut state, 1_000);
        add_score(&mut state, 1_000);

        assert_eq!(state.score, u32::MAX);
        assert_eq!(state.lives, lives + 1);
        assert_eq!(state.next_extra_life, u32::MAX);
    }
}
