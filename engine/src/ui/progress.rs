//! The progress box below the text: an outline, filled with gray up to the
//! current place in the book, with a black mark at each chapter.

use crate::draw::GrayImage;
use crate::layout::Area;
use crate::settings::Settings;
use crate::ui;

/// The look, in pixels and grays. The user chose it on 2026-12-28.
const HEIGHT: u16 = 14;
const EDGE: u16 = 2;
const FILL_GRAY: u8 = 170;
const MARK_WIDTH: u16 = 2;
/// A mark closer than this to the one before it, or to an end of the box, is
/// left out.
const MARK_DISTANCE: u16 = 6;
/// The space between the text and the box.
const SPACE: u16 = 10;

/// What the box and the space above it take from the height of the text.
pub const STRIP: u16 = SPACE + HEIGHT;

/// The place of the box: as wide as the text, right above the bottom margin.
pub fn area(settings: &Settings) -> Area {
    Area {
        x: settings.margins.left,
        y: settings.screen.height - settings.margins.bottom - HEIGHT,
        width: settings.text_width(),
        height: HEIGHT,
    }
}

/// Draws the box. `share` is the part of the book that is read, from 0 to 1,
/// and `marks` are the places of all chapters of the same kind, in reading
/// order. Those too close to each other are left out.
pub fn draw(image: &mut GrayImage, area: Area, share: f32, marks: &[f32]) {
    ui::frame(image, area, EDGE);
    let inner = area.inside(EDGE);
    let offset = |share| (f32::from(inner.width) * share) as u16;
    let fill = Area {
        width: offset(share),
        ..inner
    };
    image.fill(fill, FILL_GRAY);
    // The first pixel where the next mark may be.
    let mut free = MARK_DISTANCE;
    for &mark in marks {
        let at = offset(mark);
        if at >= free && at + MARK_DISTANCE <= inner.width {
            let mark = Area {
                x: inner.x + at,
                width: MARK_WIDTH,
                ..inner
            };
            image.fill(mark, 0);
            free = at + MARK_DISTANCE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Screen;

    /// The inside of the box is 100 pixels wide, from 6 to 105.
    const AREA: Area = Area {
        x: 4,
        y: 3,
        width: 104,
        height: 14,
    };

    fn drawn(share: f32, marks: &[f32]) -> GrayImage {
        let mut image = GrayImage::new(Screen {
            width: 112,
            height: 20,
            dpi: 300,
        });
        draw(&mut image, AREA, share, marks);
        image
    }

    /// The columns inside the box that have a gray, counted from the inner
    /// edge. All rows inside must be equal.
    fn columns(image: &GrayImage, gray: u8) -> Vec<usize> {
        let row = |y: usize| &image.pixels[y * image.width + 6..][..100];
        for y in 6..15 {
            assert_eq!(row(y), row(5));
        }
        let pixels = row(5).iter().enumerate();
        pixels
            .filter_map(|(x, &pixel)| (pixel == gray).then_some(x))
            .collect()
    }

    #[test]
    fn is_as_wide_as_the_text_and_stands_on_the_bottom_margin() {
        let settings = Settings::default();
        let expected = Area {
            x: 24,
            y: 1448 - 12 - 14,
            width: 1024,
            height: 14,
        };
        assert_eq!(area(&settings), expected);
    }

    #[test]
    fn fills_up_to_the_share() {
        for (share, filled) in [(0.0, 0), (0.5, 50), (0.999, 99), (1.0, 100)] {
            let image = drawn(share, &[]);
            assert_eq!(columns(&image, FILL_GRAY), (0..filled).collect::<Vec<_>>());
            assert_eq!(columns(&image, 255), (filled..100).collect::<Vec<_>>());
        }
    }

    #[test]
    fn has_a_black_outline_on_white() {
        let image = drawn(0.5, &[0.3]);
        for (index, &pixel) in image.pixels.iter().enumerate() {
            let (x, y) = (index % 112, index / 112);
            let boxed = (4..108).contains(&x) && (3..17).contains(&y);
            let inside = (6..106).contains(&x) && (5..15).contains(&y);
            if !boxed {
                assert_eq!(pixel, 255, "{x}, {y}");
            } else if !inside {
                assert_eq!(pixel, 0, "{x}, {y}");
            }
            // The 16 levels of the panel.
            assert_eq!(pixel % 17, 0);
        }
    }

    #[test]
    fn draws_marks_over_the_fill_and_the_rest() {
        let image = drawn(0.4, &[0.25, 0.5]);
        assert_eq!(columns(&image, 0), [25, 26, 50, 51]);
        assert_eq!(columns(&image, FILL_GRAY).len(), 38);
    }

    #[test]
    fn leaves_out_marks_that_are_close_to_another_or_to_an_end() {
        let marks = [0.0, 0.05, 0.06, 0.11, 0.12, 0.17, 0.94, 0.95, 1.0];
        let image = drawn(0.0, &marks);
        // A mark left out does not count for the next one.
        assert_eq!(columns(&image, 0), [6, 7, 12, 13, 94, 95]);
    }
}
