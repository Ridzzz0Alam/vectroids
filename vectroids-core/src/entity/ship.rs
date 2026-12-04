//! The player ship: rotation, thrust, reverse, drag, speed cap, firing and hyperspace.

use std::f32::consts::TAU;

use super::{Bullet, Entity, bullet::BULLET_SPEED};
use crate::{
    input::{Action, InputState},
    math::{Local, Rng, Transform, Vec2, WORLD_H, WORLD_W, World, wrap},
    shapes,
};

/// Turn rate in radians per second.
pub const ROTATE_SPEED: f32 = 5.5;
/// Engine acceleration in world units per second².
pub const THRUST_ACCEL: f32 = 110.0;
/// Reverse-engine acceleration (backwards, opposite to the nose) in world units per second².
pub const REVERSE_ACCEL: f32 = 80.0;
/// Fraction of speed kept per 1/60 s (applied as `DRAG.powf(dt * 60)`).
pub const DRAG: f32 = 0.99;
/// Fraction of speed kept per 1/60 s while the engine is off: the ship brakes to a stop
/// within about half a second instead of drifting.
pub const BRAKE: f32 = 0.9;
/// Maximum speed in world units per second.
pub const MAX_SPEED: f32 = 90.0;
/// Drawn size (and collision radius) of the ship in world units.
pub const SHIP_SIZE: f32 = 3.0;
/// Minimum time between two shots, in seconds.
pub const FIRE_COOLDOWN: f32 = 0.15;
/// Most player bullets allowed on screen at once.
pub const MAX_PLAYER_BULLETS: usize = 4;
/// Minimum time between two hyperspace jumps, in seconds.
pub const HYPERSPACE_COOLDOWN: f32 = 1.0;
/// Probability that a hyperspace jump destroys the ship.
pub const HYPERSPACE_EXPLODE_CHANCE: f32 = 0.1;

/// What happened when the ship jumped through hyperspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HyperspaceOutcome {
    /// The ship reappeared somewhere random.
    Jumped,
    /// The jump went wrong and the ship blew up.
    Exploded,
}

/// The player's ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ship {
    /// Position in the world.
    pub pos: Vec2<World>,
    /// Velocity in world units per second.
    pub vel: Vec2<World>,
    /// Facing in radians: 0 = up, positive = counter-clockwise.
    pub angle: f32,
    /// Whether the engine fired during the last update (for drawing the flame).
    pub thrusting: bool,
    /// Seconds of invulnerability left (used from Phase 4 on).
    pub invulnerable: f32,
    /// Seconds until hyperspace can be used again.
    pub hyperspace_cd: f32,
    /// Seconds until the gun can fire again.
    pub fire_cd: f32,
}

impl Ship {
    /// A motionless ship at `pos`, pointing up.
    pub fn new(pos: Vec2<World>) -> Self {
        Self {
            pos,
            vel: Vec2::new(0.0, 0.0),
            angle: 0.0,
            thrusting: false,
            invulnerable: 0.0,
            hyperspace_cd: 0.0,
            fire_cd: 0.0,
        }
    }

    /// Unit vector the nose points along.
    pub fn facing(&self) -> Vec2<World> {
        Vec2::from_angle(self.angle)
    }

    /// Applies rotation, thrust or reverse, drag and the speed cap, then moves and wraps the ship.
    ///
    /// Holding Thrust and Reverse together cancels out (like both rotate keys), and the ship
    /// brakes as if no engine were on.
    pub fn update(&mut self, dt: f32, input: &InputState) {
        let turn = match (
            input.is_held(Action::RotateLeft),
            input.is_held(Action::RotateRight),
        ) {
            (true, false) => 1.0,
            (false, true) => -1.0,
            _ => 0.0,
        };
        self.angle = (self.angle + turn * ROTATE_SPEED * dt).rem_euclid(TAU);

        let accel = match (
            input.is_held(Action::Thrust),
            input.is_held(Action::Reverse),
        ) {
            (true, false) => THRUST_ACCEL,
            (false, true) => -REVERSE_ACCEL,
            _ => 0.0,
        };
        // The flame is drawn at the stern, so only forward thrust lights it.
        self.thrusting = accel > 0.0;
        self.vel += self.facing() * (accel * dt);
        let keep = if accel != 0.0 { DRAG } else { BRAKE };
        self.vel = self.vel * keep.powf(dt * 60.0);
        let speed = self.vel.length();
        if speed > MAX_SPEED {
            self.vel = self.vel * (MAX_SPEED / speed);
        }

        self.pos = wrap(self.pos + self.vel * dt);
        self.fire_cd = (self.fire_cd - dt).max(0.0);
        self.hyperspace_cd = (self.hyperspace_cd - dt).max(0.0);
        self.invulnerable = (self.invulnerable - dt).max(0.0);
    }

    /// Fires a bullet from the nose if Fire is down, the gun is cool and fewer than
    /// [`MAX_PLAYER_BULLETS`] of the player's bullets are alive.
    pub fn try_fire(&mut self, input: &InputState, live_bullets: usize) -> Option<Bullet> {
        let wants_fire = input.is_held(Action::Fire) || input.was_pressed(Action::Fire);
        if !wants_fire || self.fire_cd > 0.0 || live_bullets >= MAX_PLAYER_BULLETS {
            return None;
        }
        self.fire_cd = FIRE_COOLDOWN;
        let nose = self.transform().apply(shapes::SHIP[0]);
        let vel = self.vel + self.facing() * BULLET_SPEED;
        Some(Bullet::new(wrap(nose), vel, true))
    }

    /// Jumps to a random spot (velocity reset) if hyperspace is ready; it may explode.
    ///
    /// Returns `None` while the cooldown is still running.
    pub fn try_hyperspace(&mut self, rng: &mut Rng) -> Option<HyperspaceOutcome> {
        if self.hyperspace_cd > 0.0 {
            return None;
        }
        self.hyperspace_cd = HYPERSPACE_COOLDOWN;
        self.pos = Vec2::new(rng.range_f32(0.0, WORLD_W), rng.range_f32(0.0, WORLD_H));
        self.vel = Vec2::new(0.0, 0.0);
        if rng.chance(HYPERSPACE_EXPLODE_CHANCE) {
            Some(HyperspaceOutcome::Exploded)
        } else {
            Some(HyperspaceOutcome::Jumped)
        }
    }
}

impl Entity for Ship {
    fn transform(&self) -> Transform {
        Transform::new(self.pos, self.angle, SHIP_SIZE)
    }

    fn radius(&self) -> f32 {
        SHIP_SIZE
    }

    fn shape(&self) -> &[Vec2<Local>] {
        shapes::SHIP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 120.0;

    fn holding(actions: &[Action]) -> InputState {
        let mut input = InputState::new();
        for &a in actions {
            input.press(a);
        }
        input
    }

    fn run(ship: &mut Ship, input: &InputState, seconds: f32, dt: f32) {
        let steps = (seconds / dt).round() as usize;
        for _ in 0..steps {
            ship.update(dt, input);
        }
    }

    fn centre() -> Vec2<World> {
        Vec2::new(WORLD_W / 2.0, WORLD_H / 2.0)
    }

    #[test]
    fn rotate_left_turns_counter_clockwise_at_rotate_speed() {
        let mut ship = Ship::new(centre());
        run(&mut ship, &holding(&[Action::RotateLeft]), 0.2, DT);
        assert!((ship.angle - ROTATE_SPEED * 0.2).abs() < 1e-3);
    }

    #[test]
    fn holding_both_rotate_keys_does_not_turn() {
        let mut ship = Ship::new(centre());
        let input = holding(&[Action::RotateLeft, Action::RotateRight]);
        run(&mut ship, &input, 0.5, DT);
        assert_eq!(ship.angle, 0.0);
    }

    #[test]
    fn thrust_accelerates_along_the_facing_direction() {
        let mut ship = Ship::new(centre());
        ship.angle = std::f32::consts::FRAC_PI_2; // pointing left (-x)
        run(&mut ship, &holding(&[Action::Thrust]), 0.25, DT);

        assert!(ship.thrusting);
        assert!(ship.vel.x < -10.0, "{:?}", ship.vel);
        assert!(ship.vel.y.abs() < 1e-3);
    }

    #[test]
    fn reverse_accelerates_opposite_to_the_nose_without_a_flame() {
        let mut ship = Ship::new(centre()); // pointing up (+y)
        run(&mut ship, &holding(&[Action::Reverse]), 0.25, DT);

        assert!(!ship.thrusting, "no flame while reversing");
        assert!(ship.vel.y < -10.0, "{:?}", ship.vel);
        assert!(ship.vel.x.abs() < 1e-3);
        assert!(ship.pos.y < centre().y);
    }

    #[test]
    fn reverse_does_not_trigger_the_brakes() {
        let mut ship = Ship::new(centre());
        run(&mut ship, &holding(&[Action::Reverse]), 2.0, DT);
        assert!(ship.vel.length() > 0.5 * MAX_SPEED, "{:?}", ship.vel);
        assert!(ship.vel.length() <= MAX_SPEED + 1e-3);
    }

    #[test]
    fn thrust_and_reverse_together_cancel_and_brake() {
        let mut ship = Ship::new(centre());
        ship.vel = Vec2::new(30.0, 0.0);
        let input = holding(&[Action::Thrust, Action::Reverse]);
        run(&mut ship, &input, 0.25, DT);

        let expected = 30.0 * BRAKE.powf(15.0);
        assert!((ship.vel.x - expected).abs() < 0.05, "{:?}", ship.vel);
        assert!(!ship.thrusting);
    }

    #[test]
    fn the_brakes_slow_a_coasting_ship() {
        let mut ship = Ship::new(centre());
        ship.vel = Vec2::new(30.0, 0.0);
        run(&mut ship, &InputState::new(), 0.25, DT);

        let expected = 30.0 * BRAKE.powf(15.0);
        assert!((ship.vel.x - expected).abs() < 0.05, "{:?}", ship.vel);
        assert!(!ship.thrusting);
    }

    #[test]
    fn letting_go_of_thrust_stops_the_ship_within_half_a_second() {
        let mut ship = Ship::new(centre());
        ship.vel = Vec2::new(MAX_SPEED, 0.0);
        run(&mut ship, &InputState::new(), 0.5, DT);
        assert!(ship.vel.length() < 0.05 * MAX_SPEED, "{:?}", ship.vel);
    }

    #[test]
    fn speed_is_capped_at_max_speed() {
        let mut ship = Ship::new(centre());
        run(&mut ship, &holding(&[Action::Thrust]), 10.0, DT);
        assert!(ship.vel.length() <= MAX_SPEED + 1e-3);
    }

    #[test]
    fn ship_wraps_across_the_edges() {
        let mut ship = Ship::new(Vec2::new(WORLD_W - 0.1, 0.1));
        ship.vel = Vec2::new(30.0, -30.0);
        ship.update(DT, &InputState::new());
        assert!(
            ship.pos.x < 1.0 && ship.pos.y > WORLD_H - 1.0,
            "{:?}",
            ship.pos
        );
    }

    #[test]
    fn motion_does_not_depend_on_step_size() {
        let input = holding(&[Action::Thrust, Action::RotateLeft]);
        let mut fine = Ship::new(centre());
        let mut coarse = Ship::new(centre());
        run(&mut fine, &input, 1.0, 1.0 / 120.0);
        run(&mut coarse, &input, 1.0, 1.0 / 60.0);

        assert!((fine.pos - coarse.pos).length() < 0.5);
        assert!((fine.vel - coarse.vel).length() < 1.0);
    }

    #[test]
    fn firing_spawns_a_bullet_at_the_nose_moving_forward() {
        let mut ship = Ship::new(centre());
        let bullet = ship.try_fire(&holding(&[Action::Fire]), 0);

        let bullet = bullet.expect("should fire");
        assert_eq!(bullet.pos, Vec2::new(centre().x, centre().y + SHIP_SIZE));
        assert!((bullet.vel.y - BULLET_SPEED).abs() < 1e-3);
        assert!(bullet.from_player);
    }

    #[test]
    fn fire_respects_cooldown_and_bullet_limit() {
        let input = holding(&[Action::Fire]);
        let mut ship = Ship::new(centre());

        assert!(ship.try_fire(&input, 0).is_some());
        assert!(ship.try_fire(&input, 1).is_none(), "cooldown");
        run(&mut ship, &InputState::new(), FIRE_COOLDOWN, DT);
        assert!(ship.try_fire(&input, MAX_PLAYER_BULLETS).is_none(), "limit");
        assert!(ship.try_fire(&input, MAX_PLAYER_BULLETS - 1).is_some());
    }

    #[test]
    fn no_fire_without_the_fire_key() {
        let mut ship = Ship::new(centre());
        assert!(ship.try_fire(&InputState::new(), 0).is_none());
    }

    #[test]
    fn hyperspace_moves_the_ship_stops_it_and_starts_the_cooldown() {
        let mut rng = Rng::new(42);
        let mut ship = Ship::new(centre());
        ship.vel = Vec2::new(20.0, 5.0);

        assert!(ship.try_hyperspace(&mut rng).is_some());
        assert_ne!(ship.pos, centre());
        assert_eq!(ship.vel, Vec2::new(0.0, 0.0));
        assert!(ship.try_hyperspace(&mut rng).is_none(), "cooldown");
    }

    #[test]
    fn hyperspace_occasionally_explodes() {
        let mut rng = Rng::new(42);
        let explosions = (0..1000)
            .filter_map(|_| Ship::new(centre()).try_hyperspace(&mut rng))
            .filter(|o| *o == HyperspaceOutcome::Exploded)
            .count();
        assert!((50..=150).contains(&explosions), "{explosions}");
    }
}
