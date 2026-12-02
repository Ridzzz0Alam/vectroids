//! `macro_rules!` helpers for building shape data at compile time (A2, Phase 8).
//!
//! [`polygon!`](crate::polygon) turns a list of `(x, y)` pairs into a
//! `&'static [Vec2<Local>]`. Everything happens at compile time: the array is a
//! `const`, so it costs nothing at run time and can be used to build other
//! `const`s such as the tables in [`shapes`](crate::shapes).

/// Builds a `&'static [Vec2<Local>]` outline from `(x, y)` pairs, at compile time.
///
/// Coordinates are `f32` expressions in local model space (radius ≈ 1, `+y` forward, wound
/// counter-clockwise). A trailing comma is allowed. The result is always `'static`, also
/// outside a `const` item, because the macro evaluates the array as an inner `const`.
///
/// ```
/// use vectroids_core::{Local, Vec2, polygon};
///
/// const TRIANGLE: &[Vec2<Local>] = polygon![(0.0, 1.0), (-0.7, -0.7), (0.7, -0.7)];
/// assert_eq!(TRIANGLE.len(), 3);
/// assert_eq!(TRIANGLE[0], Vec2::new(0.0, 1.0));
///
/// // Also fine outside a `const`: the slice still lives for `'static`.
/// let square: &'static [Vec2<Local>] = polygon![(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0),];
/// assert_eq!(square.len(), 4);
/// ```
///
/// A polygon needs at least three vertices; fewer is a compile error, not a run-time panic:
///
/// ```compile_fail
/// use vectroids_core::{Local, Vec2, polygon};
///
/// const LINE: &[Vec2<Local>] = polygon![(0.0, 0.0), (1.0, 1.0)];
/// ```
///
/// The output is always in `Local` units, so it can't be passed off as world coordinates:
///
/// ```compile_fail
/// use vectroids_core::{Vec2, World, polygon};
///
/// const WRONG: &[Vec2<World>] = polygon![(0.0, 1.0), (-0.7, -0.7), (0.7, -0.7)];
/// ```
#[macro_export]
macro_rules! polygon {
    ($(($x:expr, $y:expr)),+ $(,)?) => {{
        const POLYGON: &[$crate::math::Vec2<$crate::math::Local>] =
            &[$($crate::math::Vec2::new($x, $y)),+];
        const {
            assert!(POLYGON.len() >= 3, "polygon! needs at least three vertices");
        }
        POLYGON
    }};
}

/// Generates `pub const` wireframe-shape tables from `(x, y)` vertex pairs.
///
/// Each entry builds a `pub const` `&'static [Vec2<Local>]` through
/// [`polygon!`](crate::polygon), so every outline is pure `const` data. Entries are
/// separated by `;`; a trailing comma after the vertices is allowed; any number of
/// attributes (typically the `///` doc comment each table needs — `missing_docs` is
/// on) may precede the name. The generated constants land where the macro is invoked:
///
/// ```
/// vectroids_core::shapes! {
///     /// A three-cornered outline.
///     TRIANGLE = [(0.0, 1.0), (-0.7, -0.7), (0.7, -0.7)];
///     SQUARE = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0),];
/// }
///
/// assert_eq!(TRIANGLE.len(), 3);
/// assert_eq!(SQUARE[2], vectroids_core::Vec2::new(1.0, 1.0));
/// ```
///
/// Fewer than three vertices stays a compile error, exactly like `polygon!`:
///
/// ```compile_fail
/// vectroids_core::shapes! { LINE = [(0.0, 0.0), (1.0, 1.0)]; }
/// ```
#[macro_export]
macro_rules! shapes {
    ($(
        $(#[$meta:meta])*
        $name:ident = [ $( ($x:expr, $y:expr) ),+ $(,)? ];
    )+) => {
        $(
            $(#[$meta])*
            pub const $name: &[$crate::math::Vec2<$crate::math::Local>] =
                $crate::polygon![$(($x, $y)),+];
        )+
    };
}

/// Defines a stroke font: for every character, the polylines that draw it on a small grid.
///
/// `grid = W x H;` sets the cell size; then each `'c' => [(x, y), …], [(x, y), …];` gives one
/// character as one or more strokes (polylines). Points are whole grid units, `(0, 0)` is the
/// bottom-left corner and `y` grows upward like the world. It generates:
///
/// - `GRID_W` / `GRID_H`: the cell size as `f32`,
/// - `CHARS`: every defined character, in definition order,
/// - `const fn glyph(c: char) -> Option<&'static [&'static [Vec2<Local>]]>`: a character's strokes.
///
/// ```
/// use vectroids_core::{Vec2, glyphs};
///
/// glyphs! {
///     grid = 4 x 6;
///     'L' => [(0, 6), (0, 0), (4, 0)];
///     'T' => [(0, 6), (4, 6)], [(2, 6), (2, 0)];
/// }
///
/// assert_eq!(CHARS, ['L', 'T']);
/// assert_eq!(glyph('T').map(<[_]>::len), Some(2));
/// assert_eq!(glyph('L').unwrap()[0][2], Vec2::new(4.0, 0.0));
/// assert!(glyph('?').is_none());
/// ```
///
/// A point off the grid is a compile error:
///
/// ```compile_fail
/// use vectroids_core::glyphs;
///
/// glyphs! {
///     grid = 4 x 6;
///     'I' => [(2, 0), (2, 7)];
/// }
/// const _: Option<&[&[vectroids_core::Vec2<vectroids_core::Local>]]> = glyph('I');
/// ```
///
/// So is defining the same character twice:
///
/// ```compile_fail
/// use vectroids_core::glyphs;
///
/// glyphs! {
///     grid = 4 x 6;
///     'I' => [(2, 0), (2, 6)];
///     'I' => [(0, 0), (4, 6)];
/// }
/// ```
#[macro_export]
macro_rules! glyphs {
    (
        grid = $w:literal x $h:literal;
        $( $ch:literal => $( [ $( ($x:literal, $y:literal) ),+ $(,)? ] ),+ ; )+
    ) => {
        /// Width of one character cell, in grid units.
        pub const GRID_W: f32 = $w as f32;
        /// Height of one character cell, in grid units.
        pub const GRID_H: f32 = $h as f32;

        /// Every character the font defines, in definition order.
        pub const CHARS: &[char] = &[$($ch),+];

        /// The strokes (polylines in grid units) that draw `c`, or `None` if the font lacks it.
        #[must_use]
        pub const fn glyph(c: char) -> Option<&'static [&'static [$crate::math::Vec2<$crate::math::Local>]]> {
            #[deny(unreachable_patterns)] // a character defined twice is a compile error
            match c {
                $(
                    $ch => {
                        const STROKES: &[&[$crate::math::Vec2<$crate::math::Local>]] = &[$(
                            &[$($crate::math::Vec2::new($x as f32, $y as f32)),+]
                        ),+];
                        const {
                            $($(assert!(
                                $x >= 0 && $y >= 0 && $x <= $w && $y <= $h,
                                "glyphs!: point outside the grid",
                            );)+)+
                        }
                        Some(STROKES)
                    }
                )+
                _ => None,
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use crate::{
        math::{Local, Vec2},
        shapes,
    };

    /// Built by `shapes!` and by `polygon!` with the same numbers: they must agree.
    const SHIP: &[Vec2<Local>] = polygon![(0.0, 1.0), (-0.7, -0.7), (0.0, -0.35), (0.7, -0.7)];

    #[test]
    fn polygon_matches_the_generated_ship_table() {
        assert_eq!(SHIP, shapes::SHIP);
    }

    #[test]
    fn polygon_keeps_vertex_order_and_accepts_a_trailing_comma() {
        let flame = polygon![(-0.45, -0.75), (0.0, -1.35), (0.45, -0.75),];
        assert_eq!(flame, shapes::FLAME);
    }

    #[test]
    fn shapes_tables_are_static_and_const_evaluable() {
        let rock_1: &'static [Vec2<Local>] = crate::shapes::ROCK_1;
        assert_eq!(rock_1.len(), 10);
        assert_eq!(crate::shapes::ROCK_3.len(), 12);

        const FLAME_LEN: usize = crate::shapes::FLAME.len();
        const _: () = assert!(FLAME_LEN == 3, "the flame is a triangle");
    }

    #[test]
    fn shapes_tables_match_polygon_built_twin_tables() {
        let twins: [&[Vec2<Local>]; 2] = [
            polygon![(0.0, 1.0), (-0.7, -0.7), (0.0, -0.35), (0.7, -0.7)],
            polygon![(-0.45, -0.75), (0.0, -1.35), (0.45, -0.75)],
        ];

        assert_eq!(twins, [crate::shapes::SHIP, crate::shapes::FLAME]);
    }

    #[test]
    fn polygon_accepts_constant_expressions() {
        const HALF: f32 = 0.5;
        let quad = polygon![
            (-HALF, -HALF),
            (HALF, -HALF),
            (HALF, HALF),
            (-HALF, 2.0 * HALF)
        ];
        assert_eq!(quad[3], Vec2::new(-0.5, 1.0));
    }

    #[test]
    fn polygon_output_lives_for_static() {
        fn outline() -> &'static [Vec2<Local>] {
            polygon![(0.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
        }
        assert_eq!(outline().len(), 3);
    }

    #[test]
    fn polygon_can_build_const_tables() {
        const TABLE: [&[Vec2<Local>]; 2] = [
            polygon![(0.0, 1.0), (-1.0, -1.0), (1.0, -1.0)],
            polygon![(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)],
        ];
        assert_eq!(TABLE.map(<[_]>::len), [3, 4]);
    }
}
