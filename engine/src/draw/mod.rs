//! Draws pages as gray images.

mod glyphs;
#[cfg(test)]
mod page_images;
pub(crate) mod picture;
mod raster;

use crate::layout::{Area, GlyphRun, PIXEL, Page, Unit};
use crate::settings::Screen;
use crate::text::Shaper;
use glyphs::{GlyphCache, POSITIONS};
pub(crate) use raster::Outline;
use raster::{Coverage, Rasterizer};

/// A quarter of a pixel, the step between the positions of a glyph.
const QUARTER: Unit = PIXEL / POSITIONS as Unit;

/// The box that stands for an image: a light surface with a darker edge.
const BOX_GRAY: u8 = 238;
const BOX_EDGE_GRAY: u8 = 170;
const BOX_EDGE: u16 = 2;

/// An image with one byte per pixel, where 0 is black and 255 white. Text uses
/// only the 16 levels of the panel, which are multiples of 17.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrayImage {
    pub width: usize,
    pub height: usize,
    /// One row after the other.
    pub pixels: Vec<u8>,
}

/// Draws pages, and keeps the images of their glyphs for the next one.
#[derive(Default)]
pub struct Painter {
    glyphs: GlyphCache,
}

impl Painter {
    /// For a few words that are drawn once, such as a name in the list of
    /// fonts. Only the needed image of each glyph is made, and none is kept.
    pub(crate) fn for_few_words() -> Self {
        Painter {
            glyphs: GlyphCache::keeping_none(),
        }
    }

    /// Replaces what is in the image with a page. `thickness` is the one of
    /// the settings, the shaper is the one that made the page, and `read`
    /// gets the file of a picture.
    pub fn draw(
        &mut self,
        page: &Page,
        thickness: u8,
        shaper: &mut Shaper,
        read: impl Fn(&str) -> Option<Vec<u8>>,
        image: &mut GrayImage,
    ) {
        image.pixels.fill(255);
        // One after the other, so that only one file is in memory.
        for shown in &page.images {
            let drawn = read(&shown.path)
                .and_then(|bytes| picture::draw(&bytes, shown.area, image))
                .is_some();
            // SVG files are mostly ornaments between scenes, where a box
            // would disturb more than the empty space.
            if !drawn && !shown.path.ends_with(".svg") {
                image.fill(shown.area, BOX_EDGE_GRAY);
                image.fill(shown.area.inside(BOX_EDGE), BOX_GRAY);
            }
        }
        for rule in &page.rules {
            image.fill(*rule, 0);
        }
        self.add(&page.text, thickness, shaper, image);
    }

    /// Adds text to what is in the image.
    pub(crate) fn add(
        &mut self,
        text: &[GlyphRun],
        thickness: u8,
        shaper: &mut Shaper,
        image: &mut GrayImage,
    ) {
        for run in text {
            let font = self.glyphs.font(run.face, run.size, thickness, shaper);
            for glyph in &run.glyphs {
                let quarters = (glyph.x + QUARTER / 2).div_euclid(QUARTER);
                let position = quarters.rem_euclid(POSITIONS as Unit) as usize;
                let x = quarters.div_euclid(POSITIONS as Unit);
                // The baseline is on a whole row, and the heights of the
                // letters are fitted from there.
                let y = (glyph.y + PIXEL / 2).div_euclid(PIXEL);
                image.add_ink(self.glyphs.image(font, glyph.id, position), x, y);
            }
        }
    }
}

impl GrayImage {
    /// A white image.
    pub fn new(screen: Screen) -> Self {
        let (width, height) = (screen.width as usize, screen.height as usize);
        GrayImage {
            width,
            height,
            pixels: vec![255; width * height],
        }
    }

    pub(crate) fn fill(&mut self, area: Area, gray: u8) {
        let rows = self.pixels.chunks_exact_mut(self.width);
        for row in rows.skip(area.y as usize).take(area.height as usize) {
            let part = row.iter_mut().skip(area.x as usize);
            part.take(area.width as usize)
                .for_each(|pixel| *pixel = gray);
        }
    }

    /// Puts a gray behind what is in an area. Darker pixels stay as they are.
    pub(crate) fn shade(&mut self, area: Area, gray: u8) {
        let rows = self.pixels.chunks_exact_mut(self.width);
        for row in rows.skip(area.y as usize).take(area.height as usize) {
            let part = row.iter_mut().skip(area.x as usize);
            part.take(area.width as usize)
                .for_each(|pixel| *pixel = gray.min(*pixel));
        }
    }

    /// Draws a shape in black that is not from a font, with its origin at `x`
    /// and `y`. Its edges have the 16 levels of the panel.
    pub(crate) fn draw_outline(&mut self, outline: &Outline, x: i32, y: i32) {
        let mut ink = Rasterizer::default().draw(outline, 0.0);
        for ink in &mut ink.pixels {
            *ink = ((u16::from(*ink) + 8) / 17 * 17) as u8;
        }
        self.add_ink(&ink, x, y);
    }

    /// Puts a glyph on the image with its origin at `x` and `y`. The ink of
    /// glyphs that touch adds up. Parts beyond the edges are left out.
    fn add_ink(&mut self, ink: &Coverage, x: i32, y: i32) {
        let (left, top) = (x + ink.left, y + ink.top);
        let column = |x: i32| (x - left).clamp(0, ink.width as i32) as usize;
        let visible = column(0)..column(self.width as i32);
        if visible.is_empty() {
            return;
        }
        for (y, ink) in (top..).zip(ink.pixels.chunks_exact(ink.width)) {
            if (0..self.height as i32).contains(&y) {
                let start = y as usize * self.width + (left + visible.start as i32) as usize;
                let pixels = &mut self.pixels[start..][..visible.len()];
                for (pixel, ink) in pixels.iter_mut().zip(&ink[visible.clone()]) {
                    *pixel = pixel.saturating_sub(*ink);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Glyph, GlyphRun, Image};
    use crate::text::{Face, amaron};

    const SCREEN: Screen = Screen {
        width: 80,
        height: 60,
        dpi: 300,
    };
    const FACE: Face = Face {
        family: 0,
        italic: false,
        weight: 400,
        optical_size: 0,
        small_caps: false,
    };

    fn shaper() -> Shaper {
        Shaper::new(vec![amaron()], "en")
    }

    /// One H of 40 px at each of the places, which are in 1/64 pixel.
    fn draw(places: &[(Unit, Unit)], thickness: u8) -> GrayImage {
        let mut shaper = shaper();
        let face = shaper.load(FACE);
        let id = shaper.word(face, "H").glyphs[0].id;
        let glyphs = places.iter().map(|&(x, y)| Glyph { id, x, y }).collect();
        let page = Page {
            text: vec![GlyphRun {
                face: FACE,
                size: 40 * PIXEL,
                glyphs,
            }],
            ..Page::default()
        };
        let mut image = GrayImage::new(SCREEN);
        Painter::default().draw(&page, thickness, &mut shaper, |_| None, &mut image);
        image
    }

    /// The amount of ink, and its middle in pixels.
    fn ink(image: &GrayImage) -> (f32, f32, f32) {
        let (mut sum, mut x, mut y) = (0.0, 0.0, 0.0);
        for (index, pixel) in image.pixels.iter().enumerate() {
            let ink = (255 - pixel) as f32 / 255.0;
            sum += ink;
            x += ink * (index % image.width) as f32;
            y += ink * (index / image.width) as f32;
        }
        (sum, x / sum, y / sum)
    }

    fn at(x: Unit, y: Unit) -> (Unit, Unit) {
        (x * PIXEL, y * PIXEL)
    }

    #[test]
    fn places_glyphs_at_the_nearest_quarter_pixel() {
        let (_, start, _) = ink(&draw(&[at(20, 40)], 0));
        for (offset, expected) in [(7, 0.0), (8, 0.25), (24, 0.5), (55, 0.75), (56, 1.0)] {
            let (_, x, _) = ink(&draw(&[(20 * PIXEL + offset, 40 * PIXEL)], 0));
            assert!(
                (x - start - expected).abs() < 0.03,
                "{offset}: {}",
                x - start
            );
        }
    }

    #[test]
    fn places_raised_glyphs_on_whole_rows() {
        let place = |y| draw(&[(20 * PIXEL, y)], 0);
        assert_eq!(place(40 * PIXEL + 31), place(40 * PIXEL));
        assert_eq!(place(40 * PIXEL + 32), place(41 * PIXEL));
        assert_ne!(place(40 * PIXEL), place(41 * PIXEL));
    }

    #[test]
    fn quarters_are_the_same_left_of_the_page() {
        let hanging = draw(&[(-10 * PIXEL - 20, 40 * PIXEL)], 0);
        let inside = draw(&[(30 * PIXEL - 20, 40 * PIXEL)], 0);
        for row in 0..hanging.height {
            let start = row * hanging.width;
            assert_eq!(
                hanging.pixels[start..][..40],
                inside.pixels[start + 40..][..40]
            );
        }
        assert_ne!(hanging, GrayImage::new(SCREEN));
    }

    #[test]
    fn thickness_adds_ink_without_moving_the_text() {
        let steps = [0, 1, 2].map(|thickness| ink(&draw(&[at(20, 40)], thickness)));
        for (thin, bold) in steps.iter().zip(&steps[1..]) {
            assert!(bold.0 > thin.0 * 1.02);
            assert!((bold.1 - thin.1).abs() < 0.05);
            assert!((bold.2 - thin.2).abs() < 0.05);
        }
    }

    #[test]
    fn a_painter_for_few_words_draws_the_same() {
        let mut shaper = shaper();
        let face = shaper.load(FACE);
        let id = shaper.word(face, "H").glyphs[0].id;
        // Twice the same letter, at two of the positions in a pixel.
        let places = [at(2, 40), (40 * PIXEL + PIXEL / 2, 40 * PIXEL)];
        let run = GlyphRun {
            face: FACE,
            size: 40 * PIXEL,
            glyphs: places.map(|(x, y)| Glyph { id, x, y }).into(),
        };
        let mut drawn = |mut painter: Painter| {
            let mut image = GrayImage::new(SCREEN);
            painter.add(std::slice::from_ref(&run), 2, &mut shaper, &mut image);
            image
        };
        let kept = drawn(Painter::default());
        assert_ne!(kept, GrayImage::new(SCREEN));
        assert_eq!(drawn(Painter::for_few_words()), kept);
    }

    #[test]
    fn a_new_page_replaces_the_old_one() {
        let mut image = draw(&[at(20, 40)], 1);
        Painter::default().draw(&Page::default(), 1, &mut shaper(), |_| None, &mut image);
        assert_eq!(image, GrayImage::new(SCREEN));
    }

    #[test]
    fn ink_adds_up_where_glyphs_touch() {
        let one = draw(&[at(20, 40)], 1);
        let two = draw(&[at(20, 40), at(20, 40)], 1);
        for (one, two) in one.pixels.iter().zip(&two.pixels) {
            assert_eq!(*two, 255 - (255 - one).saturating_mul(2));
        }
    }

    #[test]
    fn cuts_glyphs_at_the_edges() {
        let (whole, ..) = ink(&draw(&[at(20, 40)], 1));
        for (x, y) in [(-10, 40), (60, 40), (20, 15), (20, 70)] {
            let (part, ..) = ink(&draw(&[at(x, y)], 1));
            assert!(part > 0.0 && part < whole, "{x}, {y}");
        }
        for (x, y) in [(-90, 40), (90, 40), (20, -9), (20, 120)] {
            assert_eq!(draw(&[at(x, y)], 1), GrayImage::new(SCREEN));
        }
    }

    fn area(x: u16, y: u16, width: u16, height: u16) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn draws_pictures_and_boxes_for_those_it_cannot_read() {
        let picture = include_bytes!("../../test-pictures/interlaced.png");
        let image_at = |path: &str, x| Image {
            path: path.into(),
            area: area(x, 4, 16, 16),
        };
        let page = Page {
            images: vec![
                image_at("cut.png", 0),
                image_at("good.png", 20),
                image_at("gone.png", 40),
                image_at("line.svg", 60),
                // Too small for more than an edge.
                Image {
                    path: "gone.png".into(),
                    area: area(79, 59, 1, 1),
                },
            ],
            ..Page::default()
        };
        let read = |path: &str| match path {
            "good.png" => Some(picture.to_vec()),
            "cut.png" => Some(picture[..picture.len() / 2].to_vec()),
            "line.svg" => Some(b"<svg width='144' height='64'/>".to_vec()),
            _ => None,
        };
        let mut image = GrayImage::new(SCREEN);
        Painter::default().draw(&page, 1, &mut shaper(), read, &mut image);
        let gray = |x, y| image.pixels[y * image.width + x];
        for x in [0, 40] {
            assert_eq!([gray(x, 4), gray(x + 8, 12)], [BOX_EDGE_GRAY, BOX_GRAY]);
        }
        // The black and the white square of the picture.
        assert_eq!([gray(24, 8), gray(32, 16)], [0, 255]);
        assert_eq!([gray(60, 4), gray(68, 12)], [255, 255]);
        assert_eq!(gray(79, 59), BOX_EDGE_GRAY);
    }

    #[test]
    fn draws_rules_and_boxes() {
        let page = Page {
            rules: vec![area(10, 5, 20, 2)],
            images: vec![Image {
                path: "a.png".into(),
                area: area(10, 20, 20, 10),
            }],
            ..Page::default()
        };
        let mut image = GrayImage::new(SCREEN);
        Painter::default().draw(&page, 1, &mut shaper(), |_| None, &mut image);
        let count = |gray| image.pixels.iter().filter(|pixel| **pixel == gray).count();
        assert_eq!(count(0), 20 * 2);
        assert_eq!(count(BOX_GRAY), 16 * 6);
        assert_eq!(count(BOX_EDGE_GRAY), 20 * 10 - 16 * 6);
        let gray = |x, y| image.pixels[y * image.width + x];
        assert_eq!([gray(9, 5), gray(10, 5), gray(29, 6)], [255, 0, 0]);
        assert_eq!([gray(12, 21), gray(12, 22)], [BOX_EDGE_GRAY, BOX_GRAY]);
    }
}
