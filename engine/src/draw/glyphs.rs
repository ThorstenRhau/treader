//! Keeps the images of glyphs, ready to be put on a page.

use std::mem::size_of;

use skrifa::{DrawMemory, GlyphId, ScalerFont};

use super::raster::{Coverage, Outline, Rasterizer};
use crate::layout::{PIXEL, Unit};
use crate::text::{Face, SLANT, Shaper};

/// The cache is emptied before the next run of glyphs when it holds more than
/// this many bytes. A page of book text needs up to about 0.4 MB, and most
/// chapters fit as a whole.
const CACHE_LIMIT: usize = 1 << 20;

/// The horizontal positions in a pixel at which a glyph can be drawn.
pub const POSITIONS: usize = 4;

/// How many pixels one step of thickness adds on each side of a stroke.
const THICKNESS_STEP: f32 = 0.075;

/// The ink for each coverage: the nearest of the panel's 16 levels. Ink is
/// proportional to coverage, so where two glyphs share a pixel, the sum of
/// their ink is right.
const INK: [u8; 256] = {
    let mut ink = [0; 256];
    let mut coverage = 0;
    while coverage < 256 {
        ink[coverage] = ((coverage * 15 + 127) / 255 * 17) as u8;
        coverage += 1;
    }
    ink
};

#[derive(Default)]
pub struct GlyphCache {
    fonts: Vec<CachedFont>,
    bytes: usize,
    rasterizer: Rasterizer,
    keeps_none: bool,
    /// The last image, if none are kept.
    last: Option<Coverage>,
}

/// The glyphs of one face at one size and thickness.
struct CachedFont {
    face: Face,
    size: Unit,
    thickness: u8,
    scaler: ScalerFont,
    /// See [`fit_to_pixels`]. It depends on the thickness.
    heights: HeightMap,
    /// The upright letters lean, for want of italic ones.
    is_slanted: bool,
    /// By glyph. None until a glyph is used.
    letters: Vec<Option<Box<Letter>>>,
}

/// One image for each position. They are made together, so that the outline is
/// read only once.
type Letter = [Coverage; POSITIONS];

impl GlyphCache {
    /// Makes only the asked position of a glyph, each time anew.
    pub fn keeping_none() -> Self {
        GlyphCache {
            keeps_none: true,
            ..GlyphCache::default()
        }
    }

    /// Loads a font if necessary, and returns its place for
    /// [`image`](Self::image).
    pub fn font(&mut self, face: Face, size: Unit, thickness: u8, shaper: &mut Shaper) -> usize {
        if self.bytes > CACHE_LIMIT {
            self.fonts.clear();
            self.bytes = 0;
        }
        let place = self
            .fonts
            .iter()
            .position(|font| (font.face, font.size, font.thickness) == (face, size, thickness));
        place.unwrap_or_else(|| {
            let is_slanted = shaper.is_slanted(face);
            let font = shaper.font(face);
            let count = match self.keeps_none {
                true => 0,
                false => font.num_glyphs() as usize,
            };
            self.bytes += count * size_of::<Option<Box<Letter>>>();
            let pixels = size as f32 / PIXEL as f32;
            let scaler = ScalerFont::unhinted(font, Some(pixels));
            let heights = fit_to_pixels(&scaler, thickness);
            self.fonts.push(CachedFont {
                face,
                size,
                thickness,
                scaler,
                heights,
                is_slanted,
                letters: (0..count).map(|_| None).collect(),
            });
            self.fonts.len() - 1
        })
    }

    /// How much ink a glyph puts on each pixel at one of the
    /// [`POSITIONS`]. The font must come from the last call of
    /// [`font`](Self::font).
    pub fn image(&mut self, font: usize, glyph: u16, position: usize) -> &Coverage {
        let font = &mut self.fonts[font];
        let (scaler, heights) = (&font.scaler, &font.heights);
        let (slant, thickness) = (font.is_slanted, font.thickness);
        let united = || {
            let mut outline = outline(scaler, heights, slant, glyph, thickness);
            outline.unite();
            outline
        };
        if self.keeps_none {
            let image = ink(&mut self.rasterizer, &united(), position);
            return self.last.insert(image);
        }
        let letter = font.letters[glyph as usize].get_or_insert_with(|| {
            let outline = united();
            let letter: Letter =
                std::array::from_fn(|position| ink(&mut self.rasterizer, &outline, position));
            let pixels = letter.iter().map(|image| image.pixels.len());
            self.bytes += size_of::<Letter>() + pixels.sum::<usize>();
            Box::new(letter)
        });
        &letter[position]
    }
}

/// The ink of an outline at one of the [`POSITIONS`].
fn ink(rasterizer: &mut Rasterizer, outline: &Outline, position: usize) -> Coverage {
    let shift = position as f32 / POSITIONS as f32;
    let mut image = rasterizer.draw(outline, shift);
    for pixel in &mut image.pixels {
        *pixel = INK[*pixel as usize];
    }
    image
}

/// How far thickness moves each edge of a glyph, in pixels.
fn added_edge(thickness: u8) -> f32 {
    thickness as f32 * THICKNESS_STEP
}

/// Where each height above the baseline in a font goes on the page, so that the
/// tops of small letters, capitals and tall letters, with the edges that
/// thickness adds at their top and bottom, fall on whole rows of pixels. All
/// letters go through the same map, so letters of the same height in the font
/// stay equal. Widths stay, because the layout has decided about them.
struct HeightMap {
    /// That of the x-height. It also holds below the baseline and above the
    /// highest fitted height.
    factor: f32,
    /// The fitted heights, in the font and on the page, from low to high, the
    /// x-height first. Between two of them the map is linear. Empty in a font
    /// without an "x".
    fitted: Vec<(f32, f32)>,
}

impl HeightMap {
    /// Leaves all heights as they are.
    const NONE: HeightMap = HeightMap {
        factor: 1.0,
        fitted: Vec::new(),
    };

    /// `x` is the x-height and `higher` those of capitals and tall letters. One
    /// that is missing or not above the x-height is not fitted.
    fn new(x: f32, higher: [Option<f32>; 2], thickness: u8) -> Self {
        // The added edges are not stretched.
        let added = 2.0 * added_edge(thickness);
        let fit = |height: f32| (height + added).round() - added;
        let factor = fit(x) / x;
        let mut higher: Vec<f32> = higher.into_iter().flatten().filter(|&h| h > x).collect();
        higher.sort_by(f32::total_cmp);
        let mut fitted = vec![(x, fit(x))];
        for height in higher {
            let (below, on_page) = fitted[fitted.len() - 1];
            // Rounding keeps the order. Heights less than half a pixel apart
            // get the same row, or they could land a row apart and stretch the
            // thin band between them many times. So no band is stretched more
            // than twice as much as the x-height.
            let is_close = (height - below) * factor < 0.5;
            let row = if is_close {
                on_page
            } else {
                fit(height * factor)
            };
            fitted.push((height, row));
        }
        HeightMap { factor, fitted }
    }

    fn apply(&self, height: f32) -> f32 {
        let Some((&(x, x_on_page), higher)) = self.fitted.split_first() else {
            return height;
        };
        if height <= x {
            return height * self.factor;
        }
        let mut below = (x, x_on_page);
        for &(from, to) in higher {
            if height <= from {
                return below.1 + (height - below.0) * (to - below.1) / (from - below.0);
            }
            below = (from, to);
        }
        below.1 + (height - below.0) * self.factor
    }
}

/// Reads the outline of a glyph, fits its heights, lets it lean if it is
/// slanted and then makes its strokes bolder, so that thickness moves each edge
/// as far in both directions. Then it moves the glyph up, so that its bottom
/// edge is back where it was. How high a letter is follows from the fit and not
/// from the thickness alone.
fn outline(
    scaler: &ScalerFont,
    heights: &HeightMap,
    is_slanted: bool,
    glyph: u16,
    thickness: u8,
) -> Outline {
    let mut outline = Outline::default();
    if let Some(glyph) = scaler.outline(GlyphId::new(glyph.into())) {
        // A glyph that the font describes wrongly stays blank.
        let _ = glyph.draw(DrawMemory::Scratch, &mut outline);
    }
    outline.map_heights(|height| heights.apply(height));
    if is_slanted {
        outline.slant(SLANT);
    }
    if thickness > 0 {
        outline.embolden(added_edge(thickness));
        outline.raise(added_edge(thickness));
    }
    // A font can also describe a glyph with numbers that overflow, for example
    // by scaling parts inside parts.
    match outline.is_finite() {
        true => outline,
        false => Outline::default(),
    }
}

/// The map for a font, from the heights of its "x", "H" and "l".
fn fit_to_pixels(scaler: &ScalerFont, thickness: u8) -> HeightMap {
    let top = |letter| {
        let glyph = scaler.font().charmap().map_unicode(letter)?;
        let glyph = glyph.to_u32() as u16;
        Some(-outline(scaler, &HeightMap::NONE, false, glyph, 0).top())
    };
    let x = top('x').map(|x| small_height(x, top('v'), scaler.metrics().x_height()));
    // A font without an "x", or with a blank one, stays as it is. The top of a
    // blank glyph is so far below the baseline that the map would overflow.
    let Some(x) = x.filter(|&x| x > 0.0) else {
        return HeightMap::NONE;
    };
    HeightMap::new(x, [top('H'), top('l')], thickness)
}

/// The height of the small letters is that of the "x". But some italics draw an
/// x that rises above the others. If it is more than a hundredth higher than
/// both the "v" and the height that the font states, the higher of those two is
/// taken.
fn small_height(x: f32, v: Option<f32>, stated: Option<f32>) -> f32 {
    match (v, stated) {
        (Some(v), Some(stated)) if x > v.max(stated) * 1.01 => v.max(stated),
        _ => x,
    }
}

#[cfg(test)]
pub mod tests {
    use super::super::raster::LONGEST_SIDE;
    use super::*;
    use crate::test_fonts::{AMARON, with_empty_glyph};
    use crate::text::{Family, amaron, literata, source_serif};

    fn face(family: usize) -> Face {
        Face {
            family,
            italic: false,
            weight: 400,
            optical_size: 11,
            small_caps: false,
        }
    }

    fn shaper() -> Shaper {
        Shaper::new(vec![amaron(), literata()], "en")
    }

    fn glyph(shaper: &mut Shaper, family: usize, letter: char) -> u16 {
        let place = shaper.load(face(family));
        shaper.word(place, &letter.to_string()).glyphs[0].id
    }

    /// The outlines of letters in a static and a variable font, at each size
    /// and thickness.
    pub fn outlines(letters: &str, sizes: &[Unit], thicknesses: &[u8]) -> Vec<Outline> {
        let mut shaper = shaper();
        let mut cache = GlyphCache::default();
        let mut outlines = Vec::new();
        for family in [0, 1] {
            for &size in sizes {
                for &thickness in thicknesses {
                    let font = cache.font(face(family), size, thickness, &mut shaper);
                    for letter in letters.chars() {
                        let glyph = glyph(&mut shaper, family, letter);
                        let font = &cache.fonts[font];
                        let outline = outline(&font.scaler, &font.heights, false, glyph, thickness);
                        outlines.push(outline);
                    }
                }
            }
        }
        outlines
    }

    #[test]
    fn tiny_glyphs_of_the_built_in_fonts_can_be_drawn() {
        let families = [amaron(), literata(), source_serif()];
        let mut shaper = Shaper::new(families.into(), "en");
        let mut cache = GlyphCache::default();
        for family in 0..3 {
            // Printable ASCII, upright.
            let glyphs: Vec<u16> = ('!'..='~')
                .map(|letter| glyph(&mut shaper, family, letter))
                .collect();
            // Each font has letters at these sizes in which two points meet.
            for size in [1, 2, 6, 10] {
                let font = cache.font(face(family), size * PIXEL, 1, &mut shaper);
                for &glyph in &glyphs {
                    let font_of = &cache.fonts[font];
                    let outline = outline(&font_of.scaler, &font_of.heights, false, glyph, 1);
                    // A point that is not a number would leave the glyph blank,
                    // and `top` would be that of a blank outline.
                    assert!(outline.top() < f32::MAX, "{family}, {size}, {glyph}");
                    cache.image(font, glyph, 0);
                }
            }
        }
    }

    #[test]
    fn a_glyph_with_a_point_that_has_no_place_stays_blank() {
        // A made up font can lead to such points. Here the map of the heights
        // does, with heights that are not a number or too large for one.
        for factor in [f32::NAN, f32::MAX] {
            for (thickness, is_slanted) in [(0, false), (1, false), (0, true), (3, true)] {
                let mut shaper = shaper();
                let mut cache = GlyphCache::default();
                let letter = glyph(&mut shaper, 0, 'H');
                let font = cache.font(face(0), 38 * PIXEL, thickness, &mut shaper);
                let font_of = &mut cache.fonts[font];
                font_of.is_slanted = is_slanted;
                // Every height is below the fitted one, so the factor holds.
                font_of.heights = HeightMap {
                    factor,
                    fitted: vec![(f32::MAX, 0.0)],
                };
                let outline = outline(
                    &font_of.scaler,
                    &font_of.heights,
                    is_slanted,
                    letter,
                    thickness,
                );
                // `unite` never returns for such a point, so this comes first.
                assert!(outline.is_finite(), "{factor}, {thickness}, {is_slanted}");
                assert_eq!(cache.image(font, letter, 0), &Coverage::default());
            }
        }
    }

    #[test]
    fn small_letters_capitals_and_tall_letters_stand_on_whole_rows() {
        let families = [amaron(), literata(), source_serif()];
        let mut shaper = Shaper::new(families.into(), "en");
        for (family, thickness) in (0..3).flat_map(|family| [0, 1, 6].map(|t| (family, t))) {
            for size in 24..=70 {
                let mut cache = GlyphCache::default();
                let font = cache.font(face(family), size * PIXEL, thickness, &mut shaper);
                for letter in ['x', 'H', 'l'] {
                    let glyph = glyph(&mut shaper, family, letter);
                    let font = &cache.fonts[font];
                    let outline = outline(&font.scaler, &font.heights, false, glyph, thickness);
                    let top = -outline.top();
                    // Thickness moves the corners of a sloped serif, as in
                    // Amaron, a little further than its flat edges.
                    let off = if thickness == 0 { 0.001 } else { 0.03 };
                    assert!(
                        (top - top.round()).abs() < off,
                        "{family}, {thickness}, {size}, {letter}: {top}"
                    );
                }
            }
        }
    }

    #[test]
    fn heights_keep_their_order() {
        // Capitals lower than tall letters, higher, almost as high, as high as
        // small letters, missing, lower than small letters, and blank.
        let fonts = [
            [Some(27.3), Some(29.8)],
            [Some(30.6), Some(29.2)],
            // On two sides of half a row, when x is 19.8.
            [Some(28.21), Some(28.22)],
            [Some(28.0), Some(28.0)],
            [Some(19.8), Some(19.9)],
            [Some(19.81), Some(30.0)],
            [None, Some(29.4)],
            [Some(27.6), None],
            [None, None],
            [Some(15.0), Some(29.4)],
            // The top of a blank glyph.
            [Some(-f32::MAX), Some(29.4)],
        ];
        for (higher, thickness) in fonts.into_iter().flat_map(|h| [0, 1, 6].map(|t| (h, t))) {
            let added = 2.0 * added_edge(thickness);
            for x in [19.4, 19.6, 19.8] {
                let heights = HeightMap::new(x, higher, thickness);
                let mapped = |step: i32| heights.apply(step as f32 / 100.0);
                for step in -1000..4000 {
                    assert!(
                        mapped(step) <= mapped(step + 1) + 0.001,
                        "{higher:?}: {step}"
                    );
                }
                // No band is stretched more than twice as much as the x.
                for ends in heights.fitted.windows(2) {
                    let [(from, to), (next_from, next_to)] = [ends[0], ends[1]];
                    let limit = 2.0 * heights.factor * (next_from - from) + 0.001;
                    assert!(next_to - to <= limit, "{higher:?}: {ends:?}");
                }
                for height in higher.into_iter().flatten().chain([x]) {
                    let top = heights.apply(height) + added;
                    let is_fitted = height >= x;
                    assert!(
                        !is_fitted || (top - top.round()).abs() < 0.001,
                        "{higher:?}"
                    );
                }
                // Below the baseline and far above, the factor of the x-height.
                let factor = heights.apply(x) / x;
                assert!((heights.apply(-5.0) + 5.0 * factor).abs() < 0.001);
                let above = heights.apply(50.0) - heights.apply(40.0);
                assert!((above - 10.0 * factor).abs() < 0.001, "{higher:?}: {above}");
            }
        }
    }

    #[test]
    fn a_font_with_a_blank_x_is_not_fitted() {
        let x = glyph(&mut shaper(), 0, 'x');
        let blank = with_empty_glyph(AMARON[0], x);
        let family = Family::of_book([Some(blank), None, None, None]);
        let mut shaper = Shaper::new(vec![family.unwrap()], "en");
        let mut cache = GlyphCache::default();
        let font = cache.font(face(0), 38 * PIXEL, 1, &mut shaper);
        assert!(cache.fonts[font].heights.fitted.is_empty());
        let capital = glyph(&mut shaper, 0, 'H');
        assert!(!cache.image(font, capital, 0).pixels.is_empty());
    }

    #[test]
    fn an_x_that_rises_above_the_small_letters_is_not_fitted() {
        // An italic with such an x, in font units.
        assert_eq!(small_height(561.0, Some(550.0), Some(550.0)), 550.0);
        // In the built-in fonts the x is as high as the v or the stated
        // height, or hardly higher than both.
        assert_eq!(small_height(523.0, Some(523.0), Some(509.0)), 523.0);
        assert_eq!(small_height(526.0, Some(523.0), Some(526.0)), 526.0);
        assert_eq!(small_height(520.8, Some(521.6), Some(522.0)), 520.8);
        assert_eq!(small_height(561.0, Some(550.0), None), 561.0);
    }

    #[test]
    fn ink_has_the_16_levels_of_the_panel() {
        assert!(INK.iter().all(|ink| ink % 17 == 0));
        assert!(INK.is_sorted());
        assert_eq!(
            [INK[0], INK[8], INK[9], INK[128], INK[255]],
            [0, 0, 17, 136, 255]
        );
    }

    #[test]
    fn letters_stand_on_whole_pixels_at_every_thickness() {
        let mut shaper = shaper();
        for family in [0, 1] {
            for thickness in 0..=6 {
                let mut cache = GlyphCache::default();
                let font = cache.font(face(family), 38 * PIXEL, thickness, &mut shaper);
                for letter in ['x', 'z'] {
                    let glyph = glyph(&mut shaper, family, letter);
                    let image = cache.image(font, glyph, 0);
                    // The rows with ink, with their places from the baseline.
                    // Rounding can leave an empty row at an edge of an image.
                    let rows = image.pixels.chunks_exact(image.width).zip(image.top..);
                    let inked: Vec<(&[u8], i32)> = rows
                        .filter(|(row, _)| row.iter().any(|&ink| ink > 0))
                        .collect();
                    let [(top, _), .., (bottom, place)] = inked[..] else {
                        panic!("no letter");
                    };
                    // The serifs fill the row on the baseline, and nothing is
                    // below it.
                    assert_eq!(place, -1, "{family}, {thickness}, {letter}");
                    assert!(bottom.contains(&255), "{family}, {thickness}, {letter}");
                    // Those of Literata also fill the row at the top. Those of
                    // an "x" in Amaron slope, so its top row is partly gray.
                    if family == 1 {
                        assert!(top.contains(&255), "{thickness}, {letter}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_upright_letters_of_a_book_without_italic_lean() {
        let family = Family::of_book([Some(AMARON[0].to_vec()), None, None, None]);
        let mut shaper = Shaper::new(vec![family.unwrap()], "en");
        let mut cache = GlyphCache::default();
        let l = glyph(&mut shaper, 0, 'l');
        // How far the ink a quarter of the way down is right of that three
        // quarters of the way down.
        let mut lean = |italic| {
            let face = Face { italic, ..face(0) };
            let font = cache.font(face, 80 * PIXEL, 0, &mut shaper);
            let image = cache.image(font, l, 0);
            let rows: Vec<&[u8]> = image.pixels.chunks(image.width).collect();
            let middle = |row: &[u8]| {
                let ink = row.iter().enumerate();
                let sum: usize = ink.clone().map(|(_, &ink)| usize::from(ink)).sum();
                let weighed: usize = ink.map(|(x, &ink)| x * usize::from(ink)).sum();
                weighed as f32 / sum as f32
            };
            let [top, bottom] = [rows.len() / 4, rows.len() * 3 / 4].map(|row| middle(rows[row]));
            (top - bottom) / (rows.len() / 2) as f32
        };
        assert!(lean(false).abs() < 0.02);
        assert!((lean(true) - SLANT).abs() < 0.04);
    }

    #[test]
    fn makes_all_positions_of_a_letter_at_once() {
        let mut shaper = shaper();
        let mut cache = GlyphCache::default();
        let l = glyph(&mut shaper, 0, 'l');
        let font = cache.font(face(0), 38 * PIXEL, 1, &mut shaper);
        let empty = cache.bytes;
        // The place of the middle of the stem, in pixels.
        let middle = |image: &Coverage| {
            let row = image.pixels.chunks_exact(image.width).nth(15).unwrap();
            let ink = row.iter().map(|ink| *ink as f32).sum::<f32>();
            let columns = row.iter().zip(image.left..);
            columns.map(|(ink, x)| *ink as f32 * x as f32).sum::<f32>() / ink
        };
        let first = middle(cache.image(font, l, 0));
        let bytes = cache.bytes;
        assert!(bytes > empty);
        for position in 1..POSITIONS {
            let moved = middle(cache.image(font, l, position)) - first;
            assert!((moved - position as f32 / 4.0).abs() < 0.05, "{moved}");
        }
        assert_eq!(cache.bytes, bytes);
    }

    #[test]
    fn spaces_have_no_image() {
        let mut shaper = shaper();
        let mut cache = GlyphCache::default();
        let space = glyph(&mut shaper, 0, ' ');
        let font = cache.font(face(0), 38 * PIXEL, 1, &mut shaper);
        assert_eq!(cache.image(font, space, 1), &Coverage::default());
    }

    #[test]
    fn a_letter_larger_than_a_screen_has_no_image() {
        let mut shaper = shaper();
        let mut cache = GlyphCache::default();
        let l = glyph(&mut shaper, 0, 'l');
        let mut height = |size: Unit| {
            let font = cache.font(face(0), size * PIXEL, 0, &mut shaper);
            let before = cache.bytes;
            let image = cache.image(font, l, 0);
            let height = image.pixels.len() / image.width.max(1);
            (height, cache.bytes - before)
        };
        // How many pixels the size has for each pixel of height.
        let per_pixel = 1000.0 / height(1000).0 as f32;
        let size_of_height = |pixels: usize| (pixels as f32 * per_pixel) as Unit;
        let (tallest, _) = height(size_of_height(LONGEST_SIDE - 4));
        assert!((LONGEST_SIDE - 8..=LONGEST_SIDE).contains(&tallest));
        let nothing = (0, size_of::<Letter>());
        assert_eq!(height(size_of_height(LONGEST_SIDE + 8)), nothing);
    }

    #[test]
    fn keeps_faces_sizes_and_thicknesses_apart() {
        let mut shaper = shaper();
        let mut cache = GlyphCache::default();
        let mut font = |family, size, thickness| {
            cache.font(face(family), size * PIXEL, thickness, &mut shaper)
        };
        assert_eq!(font(0, 38, 1), 0);
        assert_eq!(font(1, 38, 1), 1);
        assert_eq!(font(0, 40, 1), 2);
        assert_eq!(font(0, 38, 2), 3);
        assert_eq!(font(0, 38, 1), 0);
    }

    #[test]
    fn the_cache_is_emptied_at_its_limit() {
        let mut shaper = shaper();
        let mut cache = GlyphCache::default();
        let mut size = 200;
        while cache.bytes <= CACHE_LIMIT {
            size += 1;
            let font = cache.font(face(0), size * PIXEL, 1, &mut shaper);
            assert_eq!(cache.fonts.len(), font + 1);
            cache.image(font, 1, 0);
        }
        assert!(cache.fonts.len() > 1);
        cache.font(face(0), size * PIXEL, 1, &mut shaper);
        assert_eq!(cache.fonts.len(), 1);
        assert!(cache.bytes < CACHE_LIMIT / 10);
    }
}
