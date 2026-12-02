use crate::{
    entity::{Entity, Ship},
    game::GameState,
    math::{Local, Screen, Transform, Vec2, WORLD_H, WORLD_W, World},
    shapes, theme,
};

/// An 8-bit-per-channel RGB colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    /// Red channel, 0–255.
    pub r: u8,
    /// Green channel, 0–255.
    pub g: u8,
    /// Blue channel, 0–255.
    pub b: u8,
}

impl Rgb {
    /// Creates a colour from its red, green, and blue channels.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// The colour with every channel multiplied by `factor` (clamped to 0–1); 0 is black.
    #[must_use]
    pub fn scaled(self, factor: f32) -> Self {
        let k = factor.clamp(0.0, 1.0);
        let channel = |c: u8| (f32::from(c) * k).round() as u8;
        Self::new(channel(self.r), channel(self.g), channel(self.b))
    }
}

/// A renderer-agnostic drawing instruction in world space.
///
/// Core produces these; front-ends translate them into Braille dots, SVG
/// elements, or pixels. Core never draws anything itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrawCmd {
    /// A straight line from `a` to `b`.
    Line {
        /// Start point in world space.
        a: Vec2<World>,
        /// End point in world space.
        b: Vec2<World>,
        /// Colour of the line.
        color: Rgb,
    },
    /// A single dot at `p`.
    Point {
        /// Position in world space.
        p: Vec2<World>,
        /// Colour of the dot.
        color: Rgb,
    },
}

/// Builds the draw list for one frame of `state`.
pub fn draw_list(state: &GameState) -> Vec<DrawCmd> {
    // Background stars, then effects, then solids: in a Braille cell the last
    // colour drawn wins, so the important things stay on top.
    let mut cmds: Vec<DrawCmd> = state
        .stars
        .iter()
        .map(|s| DrawCmd::Point {
            p: s.pos,
            color: s.color,
        })
        .collect();
    cmds.extend(state.particles.iter().map(|p| DrawCmd::Point {
        p: p.pos,
        color: p.current_color(),
    }));
    cmds.extend(state.debris.iter().map(|d| {
        let (a, b) = d.endpoints();
        DrawCmd::Line {
            a,
            b,
            color: d.current_color(),
        }
    }));
    crate::trails::push_trails(&mut cmds, state);
    if let Some(ship) = state.ship.as_ref().filter(|s| ship_visible(s)) {
        push_outline(
            &mut cmds,
            ship.shape(),
            ship.transform(),
            ship.radius(),
            theme::SHIP,
        );
        if ship.thrusting {
            let flicker = flame_flicker(state.elapsed);
            push_outline(
                &mut cmds,
                shapes::FLAME,
                Transform::new(ship.pos, ship.angle, ship.radius() * flicker),
                ship.radius(),
                theme::FLAME,
            );
        }
    }
    for asteroid in &state.asteroids {
        push_outline(
            &mut cmds,
            asteroid.shape(),
            asteroid.transform(),
            asteroid.radius(),
            theme::rock(asteroid.size),
        );
    }
    if let Some(saucer) = &state.saucer {
        push_outline(
            &mut cmds,
            saucer.shape(),
            saucer.transform(),
            saucer.radius(),
            theme::SAUCER,
        );
    }
    cmds.extend(state.bullets.iter().map(|b| DrawCmd::Point {
        p: b.pos,
        color: if b.from_player {
            theme::BULLET
        } else {
            theme::SAUCER_BULLET
        },
    }));
    cmds
}

/// Blinks per second while the ship is invulnerable.
const BLINK_RATE: f32 = 8.0;

/// False during the "off" half of each blink while the ship is invulnerable.
pub fn ship_visible(ship: &Ship) -> bool {
    ship.invulnerable <= 0.0 || ((ship.invulnerable * BLINK_RATE * 2.0) as u32).is_multiple_of(2)
}

/// Appends a closed outline as lines, plus a ghost copy on each edge it overlaps
/// (`radius` bounds the outline), so objects slide smoothly across the world border.
pub fn push_outline(
    cmds: &mut Vec<DrawCmd>,
    shape: &[Vec2<Local>],
    transform: Transform,
    radius: f32,
    color: Rgb,
) {
    for dx in [-WORLD_W, 0.0, WORLD_W] {
        for dy in [-WORLD_H, 0.0, WORLD_H] {
            let pos = Vec2::new(transform.pos.x + dx, transform.pos.y + dy);
            if !circle_visible(pos, radius) {
                continue;
            }
            let copy = Transform { pos, ..transform };
            let edges = shape.iter().zip(shape.iter().cycle().skip(1));
            cmds.extend(edges.map(|(&a, &b)| DrawCmd::Line {
                a: copy.apply(a),
                b: copy.apply(b),
                color,
            }));
        }
    }
}

/// Whether a circle at `pos` overlaps the visible world rectangle.
fn circle_visible(pos: Vec2<World>, radius: f32) -> bool {
    pos.x + radius >= 0.0
        && pos.x - radius <= WORLD_W
        && pos.y + radius >= 0.0
        && pos.y - radius <= WORLD_H
}

/// How far a fully shaken screen may swing, in screen units (dots).
const SHAKE_AMPLITUDE: f32 = 2.0;

/// The screen-space jitter the current screen shake produces at this moment.
///
/// Pure and deterministic; front-ends copy it into their viewport's `shake`.
#[must_use]
pub fn shake_offset(state: &GameState) -> Vec2<Screen> {
    if state.shake <= 0.0 {
        return Vec2::new(0.0, 0.0);
    }
    let t = state.elapsed;
    let wobble_x = (t * 47.0).sin() * 0.6 + (t * 89.0 + 1.7).sin() * 0.4;
    let wobble_y = (t * 53.0).cos() * 0.6 + (t * 71.0 + 4.2).cos() * 0.4;
    Vec2::new(
        wobble_x * SHAKE_AMPLITUDE * state.shake,
        wobble_y * SHAKE_AMPLITUDE * state.shake,
    )
}

/// Deterministic flame flicker in 0.7..=1.0, pulsing on two fast frequencies.
fn flame_flicker(elapsed: f32) -> f32 {
    0.85 + 0.15 * ((elapsed * 25.0).sin() * 0.6 + (elapsed * 61.0 + 1.3).sin() * 0.4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{entity::Bullet, entity::Ship, input::InputState};

    #[test]
    fn scaled_colours_fade_towards_black() {
        let c = Rgb::new(200, 100, 0);
        assert_eq!(c.scaled(1.0), c);
        assert_eq!(c.scaled(0.5), Rgb::new(100, 50, 0));
        assert_eq!(c.scaled(-3.0), Rgb::new(0, 0, 0));
        assert_eq!(c.scaled(7.0), c);
    }

    #[test]
    fn particles_and_debris_are_drawn_before_solid_objects() {
        use crate::particles::{Debris, spark_burst};
        let mut state = GameState::new(42);
        let mut rng = crate::math::Rng::new(1);
        let at = Vec2::new(10.0, 10.0);
        state
            .particles
            .push(spark_burst(theme::SHIP, 10.0)(&mut rng, at));
        let t = Transform::new(at, 0.0, 3.0);
        state.debris = Debris::shatter(shapes::SHIP, t, at * 0.0, theme::SHIP, &mut rng);

        let cmds = draw_list(&state);
        let effects = state.stars.len();
        assert!(
            matches!(cmds[effects], DrawCmd::Point { p, .. } if p == at),
            "effects draw after the stars"
        );
        let debris_end = effects + 1 + shapes::SHIP.len();
        assert!(
            cmds[effects + 1..debris_end]
                .iter()
                .all(|c| matches!(c, DrawCmd::Line { .. }))
        );
        assert_eq!(
            cmds.len(),
            debris_end + lines(&draw_list(&GameState::new(42)))
        );
    }

    fn lines(cmds: &[DrawCmd]) -> usize {
        cmds.iter()
            .filter(|c| matches!(c, DrawCmd::Line { .. }))
            .count()
    }

    fn lines_of(cmds: &[DrawCmd], color: Rgb) -> usize {
        cmds.iter()
            .filter(|c| matches!(c, DrawCmd::Line { color: c, .. } if *c == color))
            .count()
    }

    /// How many edge-wrapping copies `push_outline` produces for this body.
    fn outline_copies(pos: Vec2<World>, radius: f32) -> usize {
        let mut copies = 0;
        for dx in [-WORLD_W, 0.0, WORLD_W] {
            for dy in [-WORLD_H, 0.0, WORLD_H] {
                if circle_visible(Vec2::new(pos.x + dx, pos.y + dy), radius) {
                    copies += 1;
                }
            }
        }
        copies
    }

    #[test]
    fn a_new_game_draws_the_ship_and_every_asteroid() {
        let state = GameState::new(42);
        let cmds = draw_list(&state);

        let mut expected = 0;
        if let Some(ship) = &state.ship {
            expected += outline_copies(ship.pos, ship.radius()) * ship.shape().len();
        }
        for asteroid in &state.asteroids {
            expected += outline_copies(asteroid.pos, asteroid.radius()) * asteroid.shape().len();
        }

        assert_eq!(lines(&cmds), expected);
        assert!(expected > shapes::SHIP.len());
    }

    #[test]
    fn a_thrusting_ship_also_draws_its_flame() {
        let mut state = GameState::new(42);
        if let Some(ship) = state.ship.as_mut() {
            ship.thrusting = true;
        }
        let cmds = draw_list(&state);

        assert_eq!(lines_of(&cmds, theme::SHIP), shapes::SHIP.len());
        assert_eq!(lines_of(&cmds, theme::FLAME), shapes::FLAME.len());
    }

    #[test]
    fn the_flame_flicker_stays_within_a_pleasing_band() {
        for tick in 0..240 {
            let flicker = flame_flicker(tick as f32 * 0.037);
            assert!((0.7..=1.0).contains(&flicker), "flicker {flicker}");
        }
    }

    #[test]
    fn the_starfield_fills_the_background_before_the_effects() {
        use crate::{math::Rng, particles::spark_burst};
        let mut state = GameState::new(42);
        let star_count = state.stars.len();
        state.particles.push(spark_burst(theme::SPARK, 10.0)(
            &mut Rng::new(1),
            Vec2::new(10.0, 10.0),
        ));
        let cmds = draw_list(&state);

        for (cmd, star) in cmds.iter().take(star_count).zip(&state.stars) {
            assert!(
                matches!(cmd, DrawCmd::Point { p, color } if *p == star.pos && *color == star.color),
                "the first {star_count} commands should be the stars"
            );
        }
        assert!(
            matches!(cmds[star_count], DrawCmd::Point { color, .. } if color == theme::SPARK),
            "effect dots come after every star"
        );
    }

    #[test]
    fn shake_offset_jitters_only_while_shaking() {
        let mut state = GameState::new(42);
        state.shake = 0.0;
        assert_eq!(shake_offset(&state), Vec2::new(0.0, 0.0));

        state.shake = 1.0;
        let first = shake_offset(&state);
        state.elapsed += 0.07;
        let second = shake_offset(&state);

        assert_ne!(first, second, "the offset should wobble over time");
        assert!(
            first.length() <= SHAKE_AMPLITUDE * state.shake + 1e-4,
            "shake must not exceed its amplitude"
        );
    }

    #[test]
    fn a_thrusting_flame_changes_its_size_over_time() {
        let mut state = GameState::new(42);
        if let Some(ship) = state.ship.as_mut() {
            ship.thrusting = true;
        }

        let mut highest = f32::MAX;
        let mut lowest = f32::MIN;
        for tick in 0..60 {
            state.elapsed = tick as f32 * 0.013;
            for cmd in &draw_list(&state) {
                if let DrawCmd::Line { a, b, color } = cmd
                    && *color == theme::FLAME
                {
                    let tip = a.y.min(b.y);
                    highest = highest.min(tip);
                    lowest = lowest.max(tip);
                }
            }
        }

        assert!(
            lowest - highest > 0.5,
            "the flame should flicker between {highest} and {lowest}"
        );
    }

    #[test]
    fn bullets_are_drawn_as_points() {
        let mut state = GameState::new(42);
        let mut input = InputState::new();
        input.press(crate::input::Action::Fire);
        state.step(crate::game::DT, &input);

        let points = draw_list(&state)
            .iter()
            .filter(|c| matches!(c, DrawCmd::Point { color, .. } if *color == theme::BULLET))
            .count();
        assert_eq!(points, 1);
    }

    #[test]
    fn bullets_draw_in_the_shooter_s_colour() {
        let mut state = GameState::new(42);
        state.bullets.push(Bullet::new(
            Vec2::new(10.0, 10.0),
            Vec2::new(0.0, 0.0),
            true,
        ));
        state.bullets.push(Bullet::new(
            Vec2::new(20.0, 20.0),
            Vec2::new(0.0, 0.0),
            false,
        ));

        let cmds = draw_list(&state);
        let count_by_colour = |wanted: Rgb| {
            cmds.iter()
                .filter(|c| matches!(c, DrawCmd::Point { color, .. } if *color == wanted))
                .count()
        };

        assert_eq!(count_by_colour(theme::BULLET), 1, "player bullet");
        assert_eq!(count_by_colour(theme::SAUCER_BULLET), 1, "saucer bullet");
    }

    #[test]
    fn an_outline_on_the_edge_gets_a_ghost_copy() {
        let ship = Ship::new(Vec2::new(WORLD_W - 1.0, WORLD_H / 2.0));
        let mut cmds = Vec::new();
        push_outline(
            &mut cmds,
            ship.shape(),
            ship.transform(),
            ship.radius(),
            theme::SHIP,
        );

        assert_eq!(cmds.len(), 2 * shapes::SHIP.len());
        assert!(
            cmds.iter()
                .any(|c| matches!(c, DrawCmd::Line { a, .. } if a.x < 0.0))
        );
    }

    #[test]
    fn a_corner_outline_gets_three_ghosts() {
        let ship = Ship::new(Vec2::new(0.5, 0.5));
        let mut cmds = Vec::new();
        push_outline(
            &mut cmds,
            ship.shape(),
            ship.transform(),
            ship.radius(),
            theme::SHIP,
        );
        assert_eq!(cmds.len(), 4 * shapes::SHIP.len());
    }

    #[test]
    fn rgb_stores_and_compares_channels() {
        assert_eq!(Rgb::new(1, 2, 3), Rgb::new(1, 2, 3));
        assert_ne!(Rgb::new(1, 2, 3), Rgb::new(3, 2, 1));
    }

    #[test]
    fn line_commands_compare_by_value() {
        let line = DrawCmd::Line {
            a: Vec2::new(0.0, 0.0),
            b: Vec2::new(10.0, 10.0),
            color: Rgb::new(9, 9, 9),
        };
        let same_line = DrawCmd::Line {
            a: Vec2::new(0.0, 0.0),
            b: Vec2::new(10.0, 10.0),
            color: Rgb::new(9, 9, 9),
        };
        let other_line = DrawCmd::Line {
            a: Vec2::new(0.0, 0.0),
            b: Vec2::new(10.0, 11.0),
            color: Rgb::new(9, 9, 9),
        };

        assert_eq!(line, same_line);
        assert_ne!(line, other_line);
    }

    #[test]
    fn draw_commands_are_copy() {
        let point = DrawCmd::Point {
            p: Vec2::new(5.0, 5.0),
            color: Rgb::new(1, 2, 3),
        };
        let moved = point;

        assert_eq!(moved, point);
        let DrawCmd::Point { p, .. } = moved else {
            panic!("copying a point command must keep it a point");
        };
        assert_eq!(p, Vec2::new(5.0, 5.0));
    }

    #[test]
    fn a_normal_ship_is_always_visible() {
        let ship = Ship::new(Vec2::new(80.0, 50.0));
        assert!(ship_visible(&ship));
    }

    #[test]
    fn an_invulnerable_ship_blinks_on_and_off() {
        let mut ship = Ship::new(Vec2::new(80.0, 50.0));
        let samples: Vec<bool> = (0..48)
            .map(|i| {
                ship.invulnerable = 3.0 - i as f32 / 16.0;
                ship_visible(&ship)
            })
            .collect();
        let shown = samples.iter().filter(|v| **v).count();
        assert!((16..=32).contains(&shown), "shown {shown} of 48");

        let mut state = GameState::new(42);
        state.asteroids.clear();
        if let Some(s) = state.ship.as_mut() {
            s.invulnerable = 1.5 / (BLINK_RATE * 2.0); // half-blink count 1: an "off" phase
        }
        assert!(
            !draw_list(&state)
                .iter()
                .any(|c| matches!(c, DrawCmd::Line { color, .. } if *color == theme::SHIP)),
            "hidden ship draws nothing"
        );
    }
}
