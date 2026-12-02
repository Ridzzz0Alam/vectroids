//! The SVG playfield: turns a [`Snapshot`]'s draw list into `<polyline>`, `<line>` and `<circle>`s.
//!
//! The `<svg>`'s `viewBox` is the world size, so one world unit is one SVG user unit and the
//! browser does the letterboxing (`preserveAspectRatio="xMidYMid meet"`). Points go through
//! [`Viewport::to_screen`] (the only World → Screen conversion, which also applies the shake); a
//! single `<g>` transform then flips the y-up Screen space into SVG's y-down space.

use dioxus::prelude::*;
use vectroids_core::{DrawCmd, Rgb, Screen, Vec2, Viewport, WORLD_H, WORLD_W, theme};

use crate::physics_thread::Snapshot;

/// Line thickness in world units (the glow filter in 10.2 widens it visually).
const STROKE_WIDTH: f32 = 0.45;
/// Radius of a point (stars, particles, bullets) in world units.
const DOT_RADIUS: f32 = 0.4;
/// Radius of a bullet (player or saucer): twice a star's, so shots don't vanish into the starfield.
const BULLET_RADIUS: f32 = 0.8;

/// How big to draw a dot of `color`: bullets stand out, stars and sparks stay small.
#[must_use]
pub fn dot_radius(color: Rgb) -> f32 {
    if color == theme::BULLET || color == theme::SAUCER_BULLET {
        BULLET_RADIUS
    } else {
        DOT_RADIUS
    }
}
/// Gaussian blur of the neon-glow filter at each setting (see `assets/style.css`), in world units.
const GLOW_BLUR_LOW: f32 = 0.4;
const GLOW_BLUR_HIGH: f32 = 0.9;

/// Neon-glow strength, chosen in the settings panel (10.4). When the glow is off, the
/// `<g>` gets `filter: none` instead of `url(#glow)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Glow {
    /// Strokes stay crisp; the filter is not applied.
    Off,
    /// A subtle halo around every line.
    Low,
    /// The full 10.2 neon look.
    #[default]
    High,
}

impl Glow {
    /// The filter's `stdDeviation` in world units, or `None` when the glow is off.
    #[must_use]
    pub fn blur(self) -> Option<f32> {
        match self {
            Self::Off => None,
            Self::Low => Some(GLOW_BLUR_LOW),
            Self::High => Some(GLOW_BLUR_HIGH),
        }
    }
}

/// One SVG element to draw, already in Screen (SVG user) units.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// Two or more connected segments of one colour (outlines, glyph strokes).
    Polyline {
        /// The joined points, in order.
        points: Vec<Vec2<Screen>>,
        /// Stroke colour.
        color: Rgb,
    },
    /// A lone segment (debris, single strokes).
    Line {
        /// Start point.
        from: Vec2<Screen>,
        /// End point.
        to: Vec2<Screen>,
        /// Stroke colour.
        color: Rgb,
    },
    /// A dot.
    Dot {
        /// Centre.
        at: Vec2<Screen>,
        /// Fill colour.
        color: Rgb,
    },
}

/// The viewport for the SVG: world size in, world size out (1:1), plus the frame's shake.
#[must_use]
pub fn viewport(shake: Vec2<Screen>) -> Viewport {
    let mut viewport = Viewport::new((WORLD_W, WORLD_H), (WORLD_W, WORLD_H));
    viewport.shake = shake;
    viewport
}

/// Converts the draw list into SVG shapes, joining consecutive segments that share an endpoint
/// and a colour into one polyline (an outline of n edges becomes 1 element instead of n).
#[must_use]
pub fn shapes(cmds: &[DrawCmd], viewport: &Viewport) -> Vec<Shape> {
    let mut shapes = Vec::new();
    let mut run: Vec<Vec2<Screen>> = Vec::new();
    let mut run_color = Rgb::new(0, 0, 0);
    for cmd in cmds {
        match *cmd {
            DrawCmd::Line { a, b, color } => {
                let (from, to) = (viewport.to_screen(a), viewport.to_screen(b));
                if !(color == run_color && run.last() == Some(&from)) {
                    flush(&mut shapes, &mut run, run_color);
                    run.push(from);
                    run_color = color;
                }
                run.push(to);
            }
            DrawCmd::Point { p, color } => {
                flush(&mut shapes, &mut run, run_color);
                shapes.push(Shape::Dot {
                    at: viewport.to_screen(p),
                    color,
                });
            }
        }
    }
    flush(&mut shapes, &mut run, run_color);
    shapes
}

/// Ends the current run of joined segments, emitting a `Line` or `Polyline`.
fn flush(shapes: &mut Vec<Shape>, run: &mut Vec<Vec2<Screen>>, color: Rgb) {
    match run.len() {
        0 | 1 => {}
        2 => shapes.push(Shape::Line {
            from: run[0],
            to: run[1],
            color,
        }),
        _ => shapes.push(Shape::Polyline {
            points: run.clone(),
            color,
        }),
    }
    run.clear();
}

/// `#rrggbb` for an SVG paint attribute.
#[must_use]
pub fn hex(color: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}

/// The `points` attribute of a polyline: `"x,y x,y …"` with two decimals.
#[must_use]
pub fn points_attr(points: &[Vec2<Screen>]) -> String {
    points
        .iter()
        .map(|p| format!("{:.2},{:.2}", p.x, p.y))
        .collect::<Vec<_>>()
        .join(" ")
}

/// One shape as an SVG element.
fn shape_node(shape: &Shape) -> Element {
    match shape {
        Shape::Polyline { points, color } => rsx! {
            polyline { points: points_attr(points), stroke: hex(*color) }
        },
        Shape::Line { from, to, color } => rsx! {
            line {
                x1: "{from.x:.2}",
                y1: "{from.y:.2}",
                x2: "{to.x:.2}",
                y2: "{to.y:.2}",
                stroke: hex(*color),
            }
        },
        Shape::Dot { at, color } => rsx! {
            circle {
                cx: "{at.x:.2}",
                cy: "{at.y:.2}",
                r: "{dot_radius(*color)}",
                fill: hex(*color),
                stroke: "none",
            }
        },
    }
}

/// The full-window playfield for one snapshot.
#[component]
pub fn Playfield(snapshot: ReadSignal<Snapshot>, glow: Glow) -> Element {
    let shapes = {
        let snapshot = snapshot.read();
        shapes(&snapshot.cmds, &viewport(snapshot.shake))
    };
    let blur = glow.blur().unwrap_or(0.0);
    rsx! {
        svg {
            class: "playfield",
            view_box: "0 0 {WORLD_W} {WORLD_H}",
            preserve_aspect_ratio: "xMidYMid meet",
            width: "100%",
            height: "100%",
            defs {
                filter {
                    id: "glow",
                    x: "-10%",
                    y: "-10%",
                    width: "120%",
                    height: "120%",
                    // The blur halo of every stroke, merged back with the crisp original
                    // (neon). These SVG attributes have no rsx mapping, so their names are
                    // string literals: they are emitted unchanged.
                    feGaussianBlur { "in": "SourceGraphic", "stdDeviation": format!("{blur:.2}"), "result": "blur" }
                    feMerge {
                        feMergeNode { "in": "blur" }
                        feMergeNode { "in": "SourceGraphic" }
                    }
                }
            }
            rect { width: "{WORLD_W}", height: "{WORLD_H}", fill: "black" }
            g {
                // Screen is y-up like the world; SVG is y-down. With the glow off the
                // attribute goes to `none`, so style.css never has to know the level.
                transform: "translate(0 {WORLD_H}) scale(1 -1)",
                fill: "none",
                filter: glow.blur().map_or("none", |_| "url(#glow)"),
                stroke_width: "{STROKE_WIDTH}",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                {shapes.iter().map(shape_node)}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use vectroids_core::{GameState, World};

    use super::*;

    const RED: Rgb = Rgb::new(255, 0, 0);

    #[test]
    fn bullets_are_drawn_bigger_than_stars_and_sparks() {
        assert!(dot_radius(theme::BULLET) > dot_radius(theme::STAR_NEAR));
        assert_eq!(dot_radius(theme::SAUCER_BULLET), dot_radius(theme::BULLET));
        assert_eq!(dot_radius(theme::STAR_FAR), DOT_RADIUS);
        assert_eq!(dot_radius(theme::SPARK), DOT_RADIUS);
    }
    const BLUE: Rgb = Rgb::new(0, 0, 255);

    fn w(x: f32, y: f32) -> Vec2<World> {
        Vec2::new(x, y)
    }

    fn line(a: Vec2<World>, b: Vec2<World>, color: Rgb) -> DrawCmd {
        DrawCmd::Line { a, b, color }
    }

    #[test]
    fn world_units_map_one_to_one_onto_the_view_box() {
        let view = viewport(Vec2::new(0.0, 0.0));
        assert_eq!(view.to_screen(w(12.5, 40.0)), Vec2::new(12.5, 40.0));
        assert_eq!(
            view.to_screen(w(WORLD_W, WORLD_H)),
            Vec2::new(WORLD_W, WORLD_H)
        );
    }

    #[test]
    fn shake_slides_every_shape() {
        let cmds = [DrawCmd::Point {
            p: w(10.0, 10.0),
            color: RED,
        }];
        let shaken = shapes(&cmds, &viewport(Vec2::new(1.5, -1.0)));
        assert_eq!(
            shaken,
            vec![Shape::Dot {
                at: Vec2::new(11.5, 9.0),
                color: RED
            }]
        );
    }

    #[test]
    fn connected_same_colour_segments_become_one_polyline() {
        let (a, b, c) = (w(0.0, 0.0), w(10.0, 0.0), w(10.0, 10.0));
        let cmds = [line(a, b, RED), line(b, c, RED), line(c, a, RED)];
        let out = shapes(&cmds, &viewport(Vec2::new(0.0, 0.0)));
        assert_eq!(out.len(), 1);
        let Shape::Polyline { points, color } = &out[0] else {
            panic!("expected a polyline, got {out:?}");
        };
        assert_eq!(points.len(), 4, "closed triangle: back to the start");
        assert_eq!(*color, RED);
    }

    #[test]
    fn a_colour_change_or_a_gap_starts_a_new_shape() {
        let cmds = [
            line(w(0.0, 0.0), w(1.0, 0.0), RED),
            line(w(1.0, 0.0), w(2.0, 0.0), BLUE), // joined, but another colour
            line(w(5.0, 5.0), w(6.0, 5.0), BLUE), // same colour, not joined
        ];
        let out = shapes(&cmds, &viewport(Vec2::new(0.0, 0.0)));
        assert_eq!(out.len(), 3);
        assert!(out.iter().all(|s| matches!(s, Shape::Line { .. })));
    }

    #[test]
    fn points_break_runs_and_keep_draw_order() {
        let cmds = [
            line(w(0.0, 0.0), w(1.0, 0.0), RED),
            DrawCmd::Point {
                p: w(3.0, 3.0),
                color: BLUE,
            },
            line(w(1.0, 0.0), w(2.0, 0.0), RED),
        ];
        let out = shapes(&cmds, &viewport(Vec2::new(0.0, 0.0)));
        assert!(matches!(out[0], Shape::Line { .. }));
        assert!(matches!(out[1], Shape::Dot { .. }));
        assert!(matches!(out[2], Shape::Line { .. }));
    }

    #[test]
    fn a_real_frame_draws_every_command_with_fewer_elements() {
        let snapshot = Snapshot::of(&GameState::new(42), 0);
        let out = shapes(&snapshot.cmds, &viewport(snapshot.shake));
        let segments: usize = out
            .iter()
            .map(|s| match s {
                Shape::Polyline { points, .. } => points.len() - 1,
                Shape::Line { .. } | Shape::Dot { .. } => 1,
            })
            .sum();
        assert_eq!(segments, snapshot.cmds.len(), "nothing lost or duplicated");
        assert!(out.len() < snapshot.cmds.len(), "outlines were joined");
    }

    #[test]
    fn svg_attribute_text_is_compact() {
        assert_eq!(hex(Rgb::new(255, 8, 160)), "#ff08a0");
        let pts = [Vec2::new(1.0, 2.5), Vec2::new(3.333, 4.0)];
        assert_eq!(points_attr(&pts), "1.00,2.50 3.33,4.00");
    }

    #[test]
    fn glow_levels_map_to_blur_amounts() {
        assert_eq!(Glow::Off.blur(), None);
        assert_eq!(Glow::Low.blur(), Some(GLOW_BLUR_LOW));
        assert_eq!(Glow::High.blur(), Some(GLOW_BLUR_HIGH));
        assert_eq!(Glow::default(), Glow::High);
    }
}
