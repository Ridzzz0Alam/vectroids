//! Motion trails: a fading line behind the ship (its last few positions) and a short streak
//! behind every bullet. Visual only; nothing here affects the game.

use std::collections::VecDeque;

use crate::{
    entity::bullet::BULLET_TTL,
    game::GameState,
    input::InputState,
    math::{Vec2, World, wrapped_delta},
    render::DrawCmd,
    theme,
};

/// How many past positions the ship's trail keeps.
pub const TRAIL_LEN: usize = 14;
/// Seconds between two trail samples.
pub const TRAIL_SAMPLE: f32 = 1.0 / 40.0;
/// A jump longer than this between samples (hyperspace, respawn) restarts the trail.
pub const TRAIL_MAX_GAP: f32 = 4.0;
/// Seconds of flight a bullet's streak covers.
pub const BULLET_STREAK: f32 = 0.025;
/// Brightness of the oldest and newest trail segments.
const FADE: (f32, f32) = (0.12, 0.55);

/// The ship's recent positions, oldest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trail {
    points: VecDeque<Vec2<World>>,
    timer: f32,
}

impl Trail {
    /// Samples `pos` every [`TRAIL_SAMPLE`] seconds. With no ship (`None`) the trail shrinks
    /// one point per sample, so it fades out instead of vanishing.
    pub fn update(&mut self, dt: f32, pos: Option<Vec2<World>>) {
        self.timer += dt;
        while self.timer >= TRAIL_SAMPLE {
            self.timer -= TRAIL_SAMPLE;
            let Some(p) = pos else {
                self.points.pop_front();
                continue;
            };
            if self
                .points
                .back()
                .is_some_and(|&last| wrapped_delta(last, p).length() > TRAIL_MAX_GAP)
            {
                self.points.clear();
            }
            self.points.push_back(p);
            if self.points.len() > TRAIL_LEN {
                self.points.pop_front();
            }
        }
    }

    /// The stored positions, oldest first.
    pub fn points(&self) -> impl Iterator<Item = Vec2<World>> + '_ {
        self.points.iter().copied()
    }

    /// Each segment between neighbouring samples with its brightness (older = dimmer).
    /// Segments follow the shortest way across the world edge; still ones are skipped.
    pub fn segments(&self) -> impl Iterator<Item = (Vec2<World>, Vec2<World>, f32)> + '_ {
        let n = self.points.len().max(2) as f32;
        self.points
            .iter()
            .zip(self.points.iter().skip(1))
            .enumerate()
            .map(move |(i, (&a, &b))| {
                let t = (i + 1) as f32 / (n - 1.0);
                (a, a + wrapped_delta(a, b), FADE.0 + (FADE.1 - FADE.0) * t)
            })
            .filter(|(a, b, _)| (*b - *a).length() > 0.05)
    }
}

/// System: records the ship's position for its trail.
pub(crate) fn update_trail(state: &mut GameState, dt: f32, _input: &InputState) {
    let pos = state.ship.as_ref().map(|s| s.pos);
    state.ship_trail.update(dt, pos);
}

/// Appends the ship trail and the bullet streaks, dim enough to sit under the solid shapes.
pub fn push_trails(cmds: &mut Vec<DrawCmd>, state: &GameState) {
    cmds.extend(state.ship_trail.segments().map(|(a, b, k)| DrawCmd::Line {
        a,
        b,
        color: theme::SHIP.scaled(k),
    }));
    cmds.extend(state.bullets.iter().filter_map(|bullet| {
        let age = (BULLET_TTL - bullet.ttl).min(BULLET_STREAK);
        (age > 0.0).then(|| DrawCmd::Line {
            a: bullet.pos - bullet.vel * age,
            b: bullet.pos,
            color: if bullet.from_player {
                theme::BULLET
            } else {
                theme::SAUCER_BULLET
            }
            .scaled(0.45),
        })
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        entity::{Bullet, Ship},
        render::draw_list,
    };

    fn moving(trail: &mut Trail, from: Vec2<World>, step: Vec2<World>, samples: usize) {
        for i in 0..samples {
            trail.update(TRAIL_SAMPLE, Some(from + step * i as f32));
        }
    }

    #[test]
    fn the_trail_keeps_only_the_latest_positions() {
        let mut trail = Trail::default();
        moving(&mut trail, Vec2::new(10.0, 10.0), Vec2::new(1.0, 0.0), 30);
        let points: Vec<_> = trail.points().collect();
        assert_eq!(points.len(), TRAIL_LEN);
        assert_eq!(points.last(), Some(&Vec2::new(39.0, 10.0)));
    }

    #[test]
    fn samples_come_at_a_fixed_rate_whatever_the_step_size() {
        let mut fine = Trail::default();
        let mut coarse = Trail::default();
        let pos = Some(Vec2::new(5.0, 5.0));
        for _ in 0..12 {
            fine.update(TRAIL_SAMPLE / 4.0, pos);
        }
        for _ in 0..3 {
            coarse.update(TRAIL_SAMPLE, pos);
        }
        assert_eq!(fine.points().count(), coarse.points().count());
    }

    #[test]
    fn older_segments_are_dimmer() {
        let mut trail = Trail::default();
        moving(&mut trail, Vec2::new(10.0, 10.0), Vec2::new(1.0, 0.0), 6);
        let brightness: Vec<f32> = trail.segments().map(|(_, _, k)| k).collect();
        assert_eq!(brightness.len(), 5);
        assert!(brightness.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn a_hyperspace_jump_restarts_the_trail() {
        let mut trail = Trail::default();
        moving(&mut trail, Vec2::new(10.0, 10.0), Vec2::new(1.0, 0.0), 6);
        trail.update(TRAIL_SAMPLE, Some(Vec2::new(90.0, 70.0)));
        assert_eq!(trail.points().collect::<Vec<_>>(), [Vec2::new(90.0, 70.0)]);
    }

    #[test]
    fn crossing_the_world_edge_draws_a_short_segment_not_a_long_one() {
        let mut trail = Trail::default();
        trail.update(TRAIL_SAMPLE, Some(Vec2::new(159.5, 50.0)));
        trail.update(TRAIL_SAMPLE, Some(Vec2::new(0.5, 50.0)));
        let (a, b, _) = trail.segments().next().expect("one segment");
        assert!((b - a).length() < 1.5);
    }

    #[test]
    fn without_a_ship_the_trail_fades_away() {
        let mut trail = Trail::default();
        moving(&mut trail, Vec2::new(10.0, 10.0), Vec2::new(1.0, 0.0), 5);
        trail.update(TRAIL_SAMPLE * 2.0, None);
        assert_eq!(trail.points().count(), 3);
        trail.update(TRAIL_SAMPLE * 10.0, None);
        assert_eq!(trail.points().count(), 0);
    }

    #[test]
    fn a_flying_ship_leaves_a_trail_under_its_outline() {
        let mut state = GameState::new(42);
        state.asteroids.clear();
        let mut ship = Ship::new(Vec2::new(20.0, 50.0));
        ship.vel = Vec2::new(40.0, 0.0);
        state.ship = Some(ship);
        for _ in 0..30 {
            state.step(crate::DT, &InputState::default());
        }
        let cmds = draw_list(&state);
        let is_trail = |c: &DrawCmd| matches!(c, DrawCmd::Line { color, .. } if *color != theme::SHIP && color.g == color.b && color.r == 0);
        let first_trail = cmds.iter().position(is_trail).expect("a trail is drawn");
        let first_ship = cmds
            .iter()
            .position(|c| matches!(c, DrawCmd::Line { color, .. } if *color == theme::SHIP))
            .expect("the ship is drawn");
        assert!(first_trail < first_ship);
    }

    #[test]
    fn a_bullet_streak_points_back_along_its_flight() {
        let mut state = GameState::new(42);
        let mut bullet = Bullet::new(Vec2::new(50.0, 50.0), Vec2::new(0.0, 90.0), true);
        bullet.ttl -= 1.0;
        state.bullets = vec![bullet];
        let mut cmds = Vec::new();
        push_trails(&mut cmds, &state);
        let streak = cmds.iter().find_map(|c| match c {
            DrawCmd::Line { a, b, .. } => Some((*a, *b)),
            DrawCmd::Point { .. } => None,
        });
        let (a, b) = streak.expect("a streak");
        assert_eq!(b, Vec2::new(50.0, 50.0));
        assert!(a.y < b.y && a.x == b.x);
    }

    #[test]
    fn a_bullet_just_fired_has_no_streak_yet() {
        let mut state = GameState::new(42);
        state.bullets = vec![Bullet::new(
            Vec2::new(50.0, 50.0),
            Vec2::new(0.0, 90.0),
            true,
        )];
        let mut cmds = Vec::new();
        push_trails(&mut cmds, &state);
        assert!(cmds.is_empty());
    }
}
