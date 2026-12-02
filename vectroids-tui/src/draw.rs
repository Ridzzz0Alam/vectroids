use ratatui::{
    Frame,
    layout::Rect,
    style::Color,
    symbols::Marker,
    widgets::canvas::{Canvas, Line, Points},
};
use vectroids_core::{DrawCmd, Rgb, Screen, Vec2, Viewport, WORLD_H, WORLD_W, theme};

/// Horizontal dots per Braille cell.
const DOTS_X_PER_CELL: f32 = 2.0;
/// Vertical dots per Braille cell.
const DOTS_Y_PER_CELL: f32 = 4.0;

/// Dot offsets for an ordinary point (stars, sparks): a single Braille dot.
const SINGLE_DOT: &[(f64, f64)] = &[(0.0, 0.0)];
/// Dot offsets for a bullet: a 2x2 block, so shots stand out from the one-dot starfield.
const BULLET_DOTS: &[(f64, f64)] = &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)];

/// Which Braille dots to light for a point of `color`, relative to its position.
fn point_dots(color: Rgb) -> &'static [(f64, f64)] {
    if color == theme::BULLET || color == theme::SAUCER_BULLET {
        BULLET_DOTS
    } else {
        SINGLE_DOT
    }
}

/// Builds the letterboxing, shaking viewport that maps the world into `area`'s Braille dots.
fn viewport_for(area: Rect, shake: Vec2<Screen>) -> Viewport {
    let mut viewport = Viewport::new(
        (WORLD_W, WORLD_H),
        (
            area.width as f32 * DOTS_X_PER_CELL,
            area.height as f32 * DOTS_Y_PER_CELL,
        ),
    );
    viewport.shake = shake;
    viewport
}

/// Converts a core colour into a terminal colour.
fn to_color(color: Rgb) -> Color {
    Color::Rgb(color.r, color.g, color.b)
}

/// Renders the draw list on a black, full-frame Braille canvas.
///
/// `shake` is the screen-space jitter from `shake_offset`; it slides every point.
pub fn render(frame: &mut Frame, cmds: &[DrawCmd], shake: Vec2<Screen>) {
    let area = frame.area();
    let viewport = viewport_for(area, shake);
    let (dots_w, dots_h) = viewport.screen;

    let canvas = Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([0.0, dots_w as f64])
        .y_bounds([0.0, dots_h as f64])
        .background_color(Color::Black)
        .paint(move |ctx| {
            for cmd in cmds {
                match cmd {
                    DrawCmd::Line { a, b, color } => {
                        let start = viewport.to_screen(*a);
                        let end = viewport.to_screen(*b);
                        ctx.draw(&Line::new(
                            start.x as f64,
                            start.y as f64,
                            end.x as f64,
                            end.y as f64,
                            to_color(*color),
                        ));
                    }
                    DrawCmd::Point { p, color } => {
                        let at = viewport.to_screen(*p);
                        let dots: Vec<(f64, f64)> = point_dots(*color)
                            .iter()
                            .map(|(dx, dy)| (at.x as f64 + dx, at.y as f64 + dy))
                            .collect();
                        ctx.draw(&Points::new(&dots, to_color(*color)));
                    }
                }
            }
        });
    frame.render_widget(canvas, area);
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, layout::Rect, style::Color};
    use vectroids_core::{Rgb, Screen, Vec2};

    use super::*;

    /// Renders `cmds` on a `width × height` terminal and returns the resulting buffer.
    fn render_to_buffer(width: u16, height: u16, cmds: &[DrawCmd], shake: Vec2<Screen>) -> Buffer {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap_or_else(|err| match err {});
        terminal
            .draw(|frame| render(frame, cmds, shake))
            .unwrap_or_else(|err| match err {});
        terminal.backend().buffer().clone()
    }

    /// Collects the cells that contain a drawn dot as `(x, y, foreground)` triples.
    fn dotted_cells(buffer: &Buffer) -> Vec<(u16, u16, Color)> {
        let area = buffer.area;
        (0..area.height)
            .flat_map(|y| (0..area.width).map(move |x| (x, y)))
            .filter_map(|(x, y)| {
                let cell = &buffer[(x, y)];
                (cell.symbol() != " ").then_some((x, y, cell.fg))
            })
            .collect()
    }

    #[test]
    fn viewport_for_measures_the_area_in_braille_dots() {
        let viewport = viewport_for(Rect::new(0, 0, 80, 24), Vec2::<Screen>::new(0.0, 0.0));
        assert_eq!(viewport.screen, (160.0, 96.0));
        assert_eq!(viewport.shake, Vec2::<Screen>::new(0.0, 0.0));
    }

    #[test]
    fn to_color_passes_the_channels_through() {
        assert_eq!(to_color(Rgb::new(1, 22, 255)), Color::Rgb(1, 22, 255));
    }

    #[test]
    fn renders_a_world_line_as_one_row_of_coloured_dots() {
        let cmds = [DrawCmd::Line {
            a: Vec2::new(10.0, 52.0),
            b: Vec2::new(150.0, 52.0),
            color: Rgb::new(0, 255, 255),
        }];

        let buffer = render_to_buffer(40, 12, &cmds, Vec2::<Screen>::new(0.0, 0.0));
        let dotted = dotted_cells(&buffer);

        assert!(dotted.len() >= 30, "expected a long line, got {dotted:?}");
        assert!(
            dotted.iter().all(|&(_, y, _)| y == 5),
            "dots should stay on one letterboxed row, got {dotted:?}"
        );
        assert!(
            dotted
                .iter()
                .all(|&(_, _, fg)| fg == Color::Rgb(0, 255, 255))
        );
    }

    /// Total Braille dots lit across the buffer (each set bit of a U+28xx symbol is one dot).
    fn lit_dots(buffer: &Buffer) -> u32 {
        buffer
            .content()
            .iter()
            .filter_map(|cell| cell.symbol().chars().next())
            .map(|c| c as u32)
            .filter(|code| (0x2800..=0x28FF).contains(code))
            .map(|code| (code - 0x2800).count_ones())
            .sum()
    }

    #[test]
    fn bullets_light_a_two_by_two_block_and_stars_one_dot() {
        let at = Vec2::new(90.0, 52.0);
        for (color, dots) in [
            (theme::BULLET, 4),
            (theme::SAUCER_BULLET, 4),
            (theme::STAR_NEAR, 1),
            (theme::SPARK, 1),
        ] {
            let buffer = render_to_buffer(
                40,
                12,
                &[DrawCmd::Point { p: at, color }],
                Vec2::<Screen>::new(0.0, 0.0),
            );
            assert_eq!(lit_dots(&buffer), dots, "{color:?}");
        }
    }

    #[test]
    fn renders_a_world_point_as_a_single_coloured_dot() {
        let cmds = [DrawCmd::Point {
            p: Vec2::new(90.0, 52.0),
            color: Rgb::new(10, 200, 30),
        }];

        let buffer = render_to_buffer(40, 12, &cmds, Vec2::<Screen>::new(0.0, 0.0));

        assert_eq!(
            dotted_cells(&buffer),
            vec![(22, 5, Color::Rgb(10, 200, 30))]
        );
    }

    #[test]
    fn the_canvas_fills_the_area_with_a_black_background() {
        let buffer = render_to_buffer(8, 4, &[], Vec2::<Screen>::new(0.0, 0.0));

        assert_eq!(buffer[(0, 0)].bg, Color::Black);
        assert_eq!(buffer[(7, 3)].bg, Color::Black);
        assert_eq!(dotted_cells(&buffer), Vec::new());
    }

    #[test]
    fn a_shake_offset_shifts_the_drawn_world() {
        let cmds = [DrawCmd::Point {
            p: Vec2::new(90.0, 52.0),
            color: Rgb::new(10, 200, 30),
        }];

        let buffer = render_to_buffer(40, 12, &cmds, Vec2::<Screen>::new(2.0, 0.0));

        assert_eq!(
            dotted_cells(&buffer),
            vec![(23, 5, Color::Rgb(10, 200, 30))]
        );
    }
}
