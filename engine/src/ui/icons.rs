//! What tReader draws from outlines of its own and not from a font: the icons,
//! the tick, and the round corners of the buttons. The user approved the shapes
//! on 2026-12-30.

use skrifa::font::glyph::outline::PathSink;

use crate::draw::{GrayImage, Outline};
use crate::layout::Area;

/// The width and the height of the box of an icon, and of that of the tick, in
/// pixels.
pub(super) const SIZE: u16 = 64;
pub(super) const TICK_SIZE: u16 = 30;
/// The width of the strokes of an icon.
const STROKE: f32 = 4.5;
/// The dots before the lines of the list.
const DOT: f32 = 7.0;
const TICK_STROKE: f32 = 5.0;
/// How far the control points of a curve are from the ends of a quarter of a
/// circle, as a share of its radius.
const ROUND: f32 = 0.5523;

type Point = (f32, f32);

/// An icon, whose places count from the top left corner of its box.
pub(super) struct Icon {
    /// The middle of a circle and its radius.
    circle: Option<(Point, f32)>,
    /// Lines with round ends and corners, each with its width.
    lines: &'static [(f32, &'static [Point])],
}

pub(super) const LIST: Icon = Icon {
    circle: None,
    lines: &[
        (STROKE, &[(22.0, 16.0), (56.0, 16.0)]),
        (STROKE, &[(22.0, 32.0), (56.0, 32.0)]),
        (STROKE, &[(22.0, 48.0), (56.0, 48.0)]),
        (DOT, &[(8.0, 16.0), (10.0, 16.0)]),
        (DOT, &[(8.0, 32.0), (10.0, 32.0)]),
        (DOT, &[(8.0, 48.0), (10.0, 48.0)]),
    ],
};
pub(super) const MAGNIFIER: Icon = Icon {
    circle: Some(((27.0, 27.0), 17.0)),
    lines: &[(STROKE, &[(40.0, 40.0), (57.0, 57.0)])],
};
/// A page with an arrow.
pub(super) const PAGE: Icon = Icon {
    circle: None,
    lines: &[
        (
            STROKE,
            &[
                (14.0, 6.0),
                (38.0, 6.0),
                (52.0, 20.0),
                (52.0, 58.0),
                (14.0, 58.0),
                (14.0, 6.0),
            ],
        ),
        (STROKE, &[(38.0, 6.0), (38.0, 20.0), (52.0, 20.0)]),
        (STROKE, &[(22.0, 40.0), (42.0, 40.0)]),
        (STROKE, &[(34.0, 31.0), (43.0, 40.0), (34.0, 49.0)]),
    ],
};
pub(super) const BOOK: Icon = Icon {
    circle: None,
    lines: &[
        (
            STROKE,
            &[
                (12.0, 8.0),
                (50.0, 8.0),
                (50.0, 50.0),
                // The back of the book, round with a radius of 6.
                (18.0, 50.0),
                (16.87, 51.86),
                (16.47, 54.0),
                (16.87, 56.14),
                (18.0, 58.0),
                (50.0, 58.0),
            ],
        ),
        (STROKE, &[(12.0, 52.0), (12.0, 8.0)]),
        (STROKE, &[(24.0, 22.0), (40.0, 22.0)]),
    ],
};
pub(super) const TICK: Icon = Icon {
    circle: None,
    lines: &[(TICK_STROKE, &[(4.0, 16.0), (12.0, 24.0), (27.0, 6.0)])],
};

impl Icon {
    /// Draws the icon in black, with the corner of its box at `x` and `y`.
    pub(super) fn draw(&self, image: &mut GrayImage, x: u16, y: u16) {
        let mut outline = Outline::default();
        if let Some(((x, y), radius)) = self.circle {
            let radius = radius + STROKE / 2.0;
            let sides = [x - radius, y - radius, x + radius, y + radius];
            ring(&mut outline, sides, STROKE, radius);
        }
        for &(width, points) in self.lines {
            let half = width / 2.0;
            for &(x, y) in points {
                round_box(&mut outline, [x - half, y - half, x + half, y + half], half);
            }
            for ends in points.windows(2) {
                bar(&mut outline, ends[0], ends[1], half);
            }
        }
        // The parts of a line overlap at its corners.
        outline.unite();
        image.draw_outline(&outline, x.into(), y.into());
    }
}

/// Draws the black edge of an area with round corners.
pub(super) fn frame(image: &mut GrayImage, area: Area, edge: u16, radius: u16) {
    let mut outline = Outline::default();
    let sides = [0.0, 0.0, area.width.into(), area.height.into()];
    ring(&mut outline, sides, edge.into(), radius.into());
    image.draw_outline(&outline, area.x.into(), area.y.into());
}

/// Adds the edge of a box with round corners, whose left, top, right and bottom
/// side are given. With the largest radius it is a circle.
fn ring(outline: &mut Outline, sides: [f32; 4], edge: f32, radius: f32) {
    round_box(outline, sides, radius);
    let [left, top, right, bottom] = sides;
    // From right to left, so that it runs the other way and is a hole.
    let hole = [right - edge, top + edge, left + edge, bottom - edge];
    round_box(outline, hole, radius - edge);
}

/// Adds a box with round corners, from one of its upper corners to the opposite
/// one.
fn round_box(outline: &mut Outline, [x, y, to_x, to_y]: [f32; 4], radius: f32) {
    let across = if x < to_x { radius } else { -radius };
    let mut round = |from: Point, corner: Point, to: Point| {
        // Heights go up in an outline.
        let control = |(x, y): Point| (x + (corner.0 - x) * ROUND, -(y + (corner.1 - y) * ROUND));
        let (a, b) = (control(from), control(to));
        outline.line_to(from.0, -from.1);
        outline.curve_to(a.0, a.1, b.0, b.1, to.0, -to.1);
    };
    round((to_x - across, y), (to_x, y), (to_x, y + radius));
    round((to_x, to_y - radius), (to_x, to_y), (to_x - across, to_y));
    round((x + across, to_y), (x, to_y), (x, to_y - radius));
    round((x, y + radius), (x, y), (x + across, y));
    outline.close();
}

/// Adds a straight line of twice the width `half`. It runs the same way around
/// as a box from left to right.
fn bar(outline: &mut Outline, from: Point, to: Point, half: f32) {
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    let scale = half / (x * x + y * y).sqrt();
    let (x, y) = (-y * scale, x * scale);
    outline.move_to(from.0 - x, -(from.1 - y));
    outline.line_to(to.0 - x, -(to.1 - y));
    outline.line_to(to.0 + x, -(to.1 + y));
    outline.line_to(from.0 + x, -(from.1 + y));
    outline.close();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Screen;

    fn drawn(draw: impl FnOnce(&mut GrayImage)) -> impl Fn(usize, usize) -> u8 {
        let mut image = GrayImage::new(Screen {
            width: 100,
            height: 100,
            dpi: 300,
        });
        draw(&mut image);
        assert!(image.pixels.iter().all(|pixel| pixel % 17 == 0));
        move |x, y| image.pixels[y * 100 + x]
    }

    #[test]
    fn a_frame_has_sharp_sides_and_round_corners() {
        let area = Area {
            x: 10,
            y: 20,
            width: 60,
            height: 40,
        };
        let gray = drawn(|image| frame(image, area, 2, 10));
        // Across the four sides.
        let edge = [255, 0, 0, 255];
        assert_eq!([9, 10, 11, 12].map(|x| gray(x, 40)), edge);
        assert_eq!([67, 68, 69, 70].map(|x| gray(x, 40)), edge);
        assert_eq!([19, 20, 21, 22].map(|y| gray(40, y)), edge);
        assert_eq!([57, 58, 59, 60].map(|y| gray(40, y)), edge);
        // The corners are cut and smooth, and alike from left to right and from
        // top to bottom.
        let corner: Vec<_> = (0..100).map(|at| (10 + at % 10, 20 + at / 10)).collect();
        assert_eq!(gray(10, 20), 255);
        assert!(corner.iter().any(|&(x, y)| (1..255).contains(&gray(x, y))));
        for (x, y) in corner {
            let alike = [gray(79 - x, y), gray(x, 79 - y), gray(79 - x, 79 - y)];
            assert_eq!(alike, [gray(x, y); 3], "{x}, {y}");
        }
    }

    #[test]
    fn icons_are_lines_without_gaps_or_filled_parts() {
        let magnifier = drawn(|image| MAGNIFIER.draw(image, 10, 20));
        // The circle, where the handle meets it, and the handle.
        for (x, y) in [(20, 47), (53, 47), (37, 30), (37, 63), (49, 59), (60, 70)] {
            assert_eq!(magnifier(x, y), 0, "{x}, {y}");
        }
        assert_eq!(magnifier(37, 47), 255);
        let page = drawn(|image| PAGE.draw(image, 10, 20));
        for (x, y) in [(24, 50), (62, 60), (40, 60), (52, 60)] {
            assert_eq!(page(x, y), 0, "{x}, {y}");
        }
        assert_eq!(page(40, 45), 255);
        let tick = drawn(|image| TICK.draw(image, 10, 20));
        assert_eq!([tick(22, 43), tick(22, 30)], [0, 255]);
    }
}
