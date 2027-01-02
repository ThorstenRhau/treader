//! Turns words into positioned glyphs, in font units and so independent of
//! the text size.

mod font;
mod hyphen;
mod own;
mod words;

use std::collections::HashMap;
use std::mem::size_of;
use std::rc::Rc;

use harfrust::font::Font;
use harfrust::font::metrics::Decoration;
use harfrust::{
    Buffer, Feature, FontFuncs, GlyphId, Language, ShapeOptions, ShapePlan, ShapePlanKey,
    ShaperFont, Tag,
};
use hypher::Lang;

pub(crate) use font::SLANT;
pub use font::{Face, Family, amaron, built_in, literata, optical_size, source_serif};
pub(crate) use own::{OwnFonts, counts_its_glyphs};
pub use own::{families, with_family};
pub use words::{Gap, words};

/// The optical size of a word from another family than the text asks for. It is
/// the one of usual book text.
const FALLBACK_OPTICAL_SIZE: u16 = 11;

/// The word cache is cleared when it grows beyond this many bytes.
const CACHE_LIMIT: usize = 4 << 20;

/// How far punctuation at the edge of a line hangs into the margin, in
/// percent of its width.
const HANG: i32 = 60;

/// Shapes words, and keeps the result by word and face.
pub struct Shaper {
    families: Vec<Family>,
    /// The user's own choice among them, which is tried first for a letter that
    /// a font of the book lacks.
    user: usize,
    language: Option<Lang>,
    /// The same language for the shaper: some fonts draw letters of their own
    /// for it.
    shaping_language: Option<Language>,
    faces: Vec<LoadedFace>,
    cached_bytes: usize,
    /// Empty between two uses. Kept to save an allocation for each word.
    buffer: Option<Buffer>,
    /// See [`for_few_words`](Shaper::for_few_words).
    is_for_few_words: bool,
}

struct LoadedFace {
    face: Face,
    font: Font,
    /// None if they are calculated as they are needed.
    advances: Option<Advances>,
    glyph_count: u32,
    /// One for each script seen so far.
    plans: Vec<ShapePlan>,
    words: HashMap<Box<str>, Rc<Word>>,
    /// See [`end_width`](Shaper::end_width).
    ends: HashMap<Box<str>, i32>,
    metrics: Metrics,
}

/// The width of each glyph. A variable font has to calculate it, which takes
/// a third of the time for shaping, so it is done once.
struct Advances(Vec<i32>);

/// Lengths in font units.
#[derive(Debug, Clone, Copy, Default)]
pub struct Metrics {
    pub units_per_em: i32,
    pub space: i32,
    /// False for any font without a "-", such as one of a book that is cut down
    /// to its letters. Words in it are not hyphenated.
    pub has_hyphen: bool,
    /// The part of a hyphen that hangs into the margin.
    pub hyphen_hang: i32,
    pub capital_height: i32,
    /// False if small capitals must be made from smaller capitals.
    pub has_small_caps: bool,
    pub underline: Stroke,
    pub line_through: Stroke,
}

/// A line under or through text, in font units.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stroke {
    /// From the baseline up to its top.
    pub position: i32,
    pub thickness: i32,
}

/// A shaped word. All lengths are in font units.
#[derive(Debug, PartialEq, Eq)]
pub struct Word {
    /// The loaded face that the glyphs belong to. It is of another family than
    /// the text asks for if that one has more of the characters.
    pub face: usize,
    pub glyphs: Vec<Glyph>,
    pub width: i32,
    /// The part of an opening quote that hangs into the left margin.
    pub hang_left: i32,
    /// The part of a closing quote, full stop, comma or hyphen that hangs
    /// into the right margin.
    pub hang_right: i32,
    pub hyphens: Vec<Hyphen>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glyph {
    pub id: u16,
    pub advance: i16,
    pub x_offset: i16,
    pub y_offset: i16,
    /// The byte offset in the word of the character that the glyph shows.
    pub offset: u16,
}

/// How far the ink of a word reaches from its start on the baseline, in font
/// units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ink {
    pub left: i32,
    pub right: i32,
    pub above: i32,
    pub below: i32,
}

/// A place where a word may be hyphenated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hyphen {
    pub offset: u16,
    /// The width of the part before it, with the hyphen.
    pub before: i32,
    /// The width of the part after it.
    pub after: i32,
}

impl Shaper {
    /// `language` is the book's language tag, for hyphenation and shaping. The
    /// families of the book, if any, come after all others.
    pub fn new(families: Vec<Family>, language: &str) -> Self {
        Shaper {
            families,
            user: 0,
            language: hyphen::language(language),
            shaping_language: Language::new(language),
            faces: Vec::new(),
            cached_bytes: 0,
            buffer: Some(Buffer::new()),
            is_for_few_words: false,
        }
    }

    /// For a few words that are shaped once, such as a name in the list of
    /// fonts. The widths of all glyphs are then not calculated ahead.
    pub(crate) fn for_few_words(mut self) -> Self {
        self.is_for_few_words = true;
        self
    }

    /// Takes the place of the user's family.
    pub fn with_user(mut self, family: usize) -> Self {
        self.user = family;
        self
    }

    /// The place of the first family of the book, or the number of families.
    fn first_of_book(&self) -> usize {
        let place = self.families.iter().position(|family| family.of_book);
        place.unwrap_or(self.families.len())
    }

    /// The place of the family of the book with this number, counted from 1, if
    /// the shaper has the families of the book.
    pub fn family_of_book(&self, number: u16) -> Option<usize> {
        let place = self.first_of_book() + usize::from(number.checked_sub(1)?);
        (place < self.families.len()).then_some(place)
    }

    /// Whether the glyphs of a face are those of an upright font, to be slanted.
    pub fn is_slanted(&self, face: Face) -> bool {
        self.families[face.family].is_slanted(face)
    }

    /// The name of one of the families, in the order they were given.
    pub fn family_name(&self, family: usize) -> &str {
        &self.families[family].name
    }

    /// A hash that differs if the user's own font files do.
    pub fn own_fonts(&self) -> u64 {
        self.families.iter().fold(0, |all, family| all ^ family.own)
    }

    /// Loads a face if necessary and returns its place among the loaded ones.
    pub fn load(&mut self, mut face: Face) -> usize {
        // Words do not have to be shaped again for a size that changes
        // nothing.
        if !self.families[face.family].has_optical_sizes(face) {
            face.optical_size = 0;
        }
        if let Some(place) = self.faces.iter().position(|loaded| loaded.face == face) {
            return place;
        }
        let font = self.families[face.family].instance(face);
        let small_a = font.charmap().map_unicode('a').unwrap_or_default();
        self.faces.push(LoadedFace {
            face,
            metrics: Metrics {
                units_per_em: font.units_per_em() as i32,
                ..Metrics::default()
            },
            advances: (!self.is_for_few_words).then(|| Advances::new(&font)),
            glyph_count: font.num_glyphs(),
            font,
            plans: Vec::new(),
            words: HashMap::new(),
            ends: HashMap::new(),
        });
        let place = self.faces.len() - 1;
        let space = self.shape(place, " ", &[]).width;
        let hyphen = self.shape(place, "-", &[]);
        let capital = self.shape(place, "H", &[]);
        let capital_height = self.ink(&capital).above;
        let shaped_a = self.shape(place, "a", &[]).glyphs[0].id;
        let metrics = &mut self.faces[place].metrics;
        metrics.space = space;
        metrics.has_hyphen = hyphen.missing() == 0;
        metrics.hyphen_hang = hyphen.hang_right;
        // A font of a book can be cut down to a few letters, without the "H". Its
        // capitals are then taken to be of a common height, since a drop cap is
        // measured against it.
        metrics.capital_height = match capital_height {
            0 => metrics.units_per_em * 7 / 10,
            height => height,
        };
        metrics.has_small_caps = face.small_caps && small_a.to_u32() != shaped_a.into();
        let style = self.faces[place].font.style_metrics();
        let (underline, line_through) = (style.underline, style.strike_through);
        let metrics = &mut self.faces[place].metrics;
        let em = metrics.units_per_em;
        // A font without the values, or with no thickness, gets usual ones.
        let stroke = |font: Option<Decoration>, position: i32| {
            let font = font.map(|line| Stroke {
                position: line.position.to_f64().round() as i32,
                thickness: line.thickness.to_f64().round() as i32,
            });
            font.filter(|line| line.thickness > 0).unwrap_or(Stroke {
                position,
                thickness: em / 20,
            })
        };
        metrics.underline = stroke(underline, -em / 10);
        metrics.line_through = stroke(line_through, em * 3 / 10);
        place
    }

    pub fn metrics(&self, face: usize) -> Metrics {
        self.faces[face].metrics
    }

    pub fn face(&self, face: usize) -> Face {
        self.faces[face].face
    }

    /// The font of a face, for drawing.
    pub fn font(&mut self, face: Face) -> Font {
        let place = self.load(face);
        self.faces[place].font.clone()
    }

    /// Measures the ink of a word. All is 0 if it has none.
    pub fn ink(&self, word: &Word) -> Ink {
        let metrics = self.faces[word.face].font.glyph_metrics();
        let mut ink: Option<Ink> = None;
        let mut x = 0;
        for glyph in &word.glyphs {
            if let Some(extents) = metrics.extents(GlyphId::new(glyph.id.into())) {
                let left = x + i32::from(glyph.x_offset) + extents.x_bearing.floor() as i32;
                let top = i32::from(glyph.y_offset) + extents.y_bearing.ceil() as i32;
                let glyph = Ink {
                    left,
                    right: left + extents.width.ceil() as i32,
                    above: top,
                    below: extents.height.ceil() as i32 - top,
                };
                let all = ink.unwrap_or(glyph);
                ink = Some(Ink {
                    left: all.left.min(glyph.left),
                    right: all.right.max(glyph.right),
                    above: all.above.max(glyph.above),
                    below: all.below.max(glyph.below),
                });
            }
            x += i32::from(glyph.advance);
        }
        let mut ink = ink.unwrap_or_default();
        if self.is_slanted(self.face(word.face)) {
            let lean = |height: i32| (height as f32 * SLANT).round() as i32;
            ink.right += lean(ink.above);
            ink.left -= lean(ink.below);
        }
        ink
    }

    #[cfg(test)]
    pub fn advance(&self, face: usize, glyph: u16) -> i32 {
        self.faces[face].advances.as_ref().unwrap().0[glyph as usize]
    }

    /// A word with the hyphens that the book's language allows.
    pub fn word(&mut self, face: usize, text: &str) -> Rc<Word> {
        if let Some(word) = self.faces[face].words.get(text) {
            return word.clone();
        }
        let word = Rc::new(self.shape_complete(face, text, &self.hyphens(text)));
        if self.cached_bytes > CACHE_LIMIT {
            self.faces.iter_mut().for_each(|face| face.words.clear());
            self.cached_bytes = 0;
        }
        self.cached_bytes += word.bytes() + text.len();
        self.faces[face].words.insert(text.into(), word.clone());
        word
    }

    /// The byte offsets where a word may be hyphenated.
    pub fn hyphens(&self, text: &str) -> Vec<usize> {
        hyphen::points(text, self.language)
    }

    /// Shapes a word like [`shape`](Self::shape), and in another family if the
    /// face lacks one of its characters. The whole word changes, so that its
    /// letters match. The family that lacks the fewest wins, then the one of
    /// the face, then, for a font of the book, the user's, then the first. A
    /// font of the book lends no letters.
    pub fn shape_complete(&mut self, face: usize, text: &str, hyphens: &[usize]) -> Word {
        let mut best = self.shape(face, text, hyphens);
        let wanted = self.face(face);
        let lenders = self.first_of_book();
        let first = (wanted.family >= lenders).then_some(self.user);
        for family in first.into_iter().chain(0..lenders) {
            if best.missing() == 0 {
                break;
            }
            if family != wanted.family {
                let other = self.load(Face {
                    family,
                    optical_size: FALLBACK_OPTICAL_SIZE,
                    ..wanted
                });
                let word = self.shape(other, text, hyphens);
                if word.missing() < best.missing() {
                    best = word;
                }
            }
        }
        best
    }

    /// Shapes a word that may be hyphenated at the given byte offsets, if the
    /// face has a "-".
    pub fn shape(&mut self, face: usize, text: &str, hyphens: &[usize]) -> Word {
        let glyphs = self.glyphs(face, text);
        let has_hyphen = self.metrics(face).has_hyphen;
        let hyphens = hyphens
            .iter()
            .filter(|_| has_hyphen)
            .map(|&offset| self.hyphen(face, text, &glyphs, offset))
            .collect();
        let hang = |c: Option<char>, hangs: fn(char) -> bool, glyph: Option<&Glyph>| {
            let glyph = glyph.filter(|_| c.is_some_and(hangs));
            glyph.map_or(0, |glyph| glyph.advance as i32 * HANG / 100)
        };
        Word {
            face,
            width: width(&glyphs),
            hang_left: hang(text.chars().next(), hangs_left, glyphs.first()),
            hang_right: hang(text.chars().next_back(), hangs_right, glyphs.last()),
            hyphens,
            glyphs,
        }
    }

    /// Measures both parts of a word that is broken at a byte offset.
    fn hyphen(&mut self, face: usize, text: &str, glyphs: &[Glyph], offset: usize) -> Hyphen {
        let is_after = |glyph: &Glyph| glyph.offset as usize >= offset;
        let (before, after) = match glyphs.iter().position(is_after) {
            Some(next) if next > 0 && glyphs[next].offset as usize == offset => {
                // The last letter is now kerned with the hyphen instead of the
                // next letter.
                let (before, after) = glyphs.split_at(next);
                // A soft hyphen has no width, and the letter before it is
                // the one that is kerned.
                let last = before.iter().rfind(|glyph| glyph.advance > 0);
                let last = last.map_or(0, |glyph| glyph.offset);
                let others = before.iter().take_while(|glyph| glyph.offset != last);
                let others: i32 = others.map(|glyph| glyph.advance as i32).sum();
                let end = self.end_width(face, &text[last as usize..offset]);
                (others + end, width(after))
            }
            // The break divides a ligature.
            _ => {
                let (before, after) = text.split_at(offset);
                let before = width(&self.glyphs(face, &[before, "-"].concat()));
                (before, width(&self.glyphs(face, after)))
            }
        };
        Hyphen {
            offset: offset as u16,
            before,
            after,
        }
    }

    /// The width of the last letter before a hyphen, with the hyphen.
    fn end_width(&mut self, face: usize, letter: &str) -> i32 {
        if let Some(width) = self.faces[face].ends.get(letter) {
            return *width;
        }
        let width = width(&self.glyphs(face, &[letter, "-"].concat()));
        self.faces[face].ends.insert(letter.into(), width);
        width
    }

    fn glyphs(&mut self, face: usize, text: &str) -> Vec<Glyph> {
        const SMALL_CAPS: Feature = Feature {
            tag: Tag::new(b"smcp"),
            value: 1,
            start: Feature::GLOBAL_START,
            end: Feature::GLOBAL_END,
        };
        let face = &mut self.faces[face];
        let features = if face.face.small_caps {
            [SMALL_CAPS].as_slice()
        } else {
            &[]
        };
        let mut buffer = self.buffer.take().unwrap_or_default();
        buffer.reset();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        buffer.set_language(self.shaping_language.clone());

        let (script, direction) = (buffer.script(), buffer.direction());
        let language = self.shaping_language.as_ref();
        let key = ShapePlanKey::new(&face.font, script, direction)
            .language(language)
            .features(features);
        let plan = face.plans.iter().position(|plan| key.matches(plan));
        let plan = plan.unwrap_or_else(|| {
            let plan = ShapePlan::new(&face.font, direction, script, language, features);
            face.plans.push(plan);
            face.plans.len() - 1
        });
        let options = ShapeOptions::new()
            .plan(Some(&face.plans[plan]))
            .features(features);
        let advances = face
            .advances
            .as_ref()
            .map(|advances| advances as &dyn FontFuncs);
        let font = ShaperFont::new(&face.font).with_font_funcs(advances);
        harfrust::shape(&font, &mut buffer, options).expect("the plan was made for this text");

        // A damaged own font can name a glyph that it does not have. It counts
        // as a missing one, so that drawing does not end the program.
        let count = face.glyph_count;
        let glyphs = buffer
            .glyph_infos()
            .iter()
            .zip(buffer.glyph_positions())
            .map(|(info, position)| Glyph {
                id: if info.glyph_id < count {
                    info.glyph_id as u16
                } else {
                    0
                },
                advance: position.x_advance as i16,
                x_offset: position.x_offset as i16,
                y_offset: position.y_offset as i16,
                offset: info.cluster as u16,
            })
            .collect();
        self.buffer = Some(buffer);
        glyphs
    }
}

impl Advances {
    fn new(font: &Font) -> Self {
        let font = ShaperFont::new(font);
        let advance = |glyph| font.glyph_h_advance(GlyphId::new(glyph));
        Advances((0..font.num_glyphs()).map(advance).collect())
    }
}

impl FontFuncs for Advances {
    fn glyph_h_advance(&self, _: &ShaperFont, glyph: GlyphId) -> i32 {
        self.0.get(glyph.to_u32() as usize).copied().unwrap_or(0)
    }
}

impl Word {
    /// The number of characters that are shown as the face's empty box.
    fn missing(&self) -> usize {
        self.glyphs.iter().filter(|glyph| glyph.id == 0).count()
    }

    /// An estimate of the memory it takes, with its place in the cache.
    fn bytes(&self) -> usize {
        size_of::<(Box<str>, Rc<Word>)>()
            + size_of::<Word>()
            + self.glyphs.len() * size_of::<Glyph>()
            + self.hyphens.len() * size_of::<Hyphen>()
    }
}

fn width(glyphs: &[Glyph]) -> i32 {
    glyphs.iter().map(|glyph| glyph.advance as i32).sum()
}

fn hangs_left(c: char) -> bool {
    matches!(c, '\u{201c}' | '\u{2018}' | '"' | '\'' | '\u{ab}')
}

fn hangs_right(c: char) -> bool {
    const HANGING: [char; 9] = [
        '.', ',', '-', '\u{2010}', '\u{201d}', '\u{2019}', '"', '\'', '\u{bb}',
    ];
    HANGING.contains(&c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fonts::{AMARON, SOURCE_SERIF, with_glyphs};

    const UPRIGHT: Face = Face {
        family: 0,
        italic: false,
        weight: 400,
        optical_size: 11,
        small_caps: false,
    };

    fn shaper() -> Shaper {
        Shaper::new(vec![literata(), source_serif(), amaron()], "en")
    }

    fn widths(shaper: &mut Shaper, face: Face, texts: &[&str]) -> Vec<i32> {
        let face = shaper.load(face);
        texts
            .iter()
            .map(|text| shaper.word(face, text).width)
            .collect()
    }

    #[test]
    fn applies_kerning() {
        let widths = widths(&mut shaper(), UPRIGHT, &["AV", "A", "V"]);
        assert!(widths[0] < widths[1] + widths[2]);
    }

    #[test]
    fn applies_ligatures() {
        let mut shaper = shaper();
        let serif = shaper.load(Face {
            family: 1,
            ..UPRIGHT
        });
        assert!(shaper.word(serif, "fi").glyphs.len() < 2);
    }

    #[test]
    fn the_language_of_the_book_chooses_the_letters() {
        let glyphs = |language: &str, text: &str| {
            let mut shaper = Shaper::new(vec![literata()], language);
            let face = shaper.load(UPRIGHT);
            let word = shaper.word(face, text);
            word.glyphs.iter().map(|glyph| glyph.id).collect::<Vec<_>>()
        };
        // Turkish has an i without a dot, so no ligature may swallow the dot.
        assert_eq!(glyphs("en", "fi").len(), 1);
        assert_eq!(glyphs("tr-TR", "fi").len(), 2);
        // Romanian puts a comma under the s, not a cedilla.
        assert_ne!(glyphs("ro", "\u{15f}"), glyphs("en", "\u{15f}"));
        for language in ["en-US", "sv", "und", "no such tag"] {
            let text = "fi\u{15f}";
            assert_eq!(glyphs(language, text), glyphs("", text), "{language}");
        }
    }

    #[test]
    fn faces_differ_in_width() {
        let mut shaper = shaper();
        let width = |face| widths(&mut shaper, face, &["example"])[0];
        let faces = [
            UPRIGHT,
            Face {
                italic: true,
                ..UPRIGHT
            },
            Face {
                weight: 700,
                ..UPRIGHT
            },
            Face {
                optical_size: 36,
                ..UPRIGHT
            },
            Face {
                small_caps: true,
                ..UPRIGHT
            },
            Face {
                family: 1,
                ..UPRIGHT
            },
        ];
        let mut widths: Vec<i32> = faces.map(width).to_vec();
        widths.sort();
        widths.dedup();
        assert_eq!(widths.len(), faces.len());
    }

    #[test]
    fn static_fonts_have_regular_italic_and_bold() {
        let mut shaper = Shaper::new(vec![amaron()], "en");
        let mut load = |italic, weight, optical_size| {
            shaper.load(Face {
                italic,
                weight,
                optical_size,
                ..UPRIGHT
            })
        };
        let faces = [
            load(false, 400, 11),
            load(true, 400, 11),
            load(false, 700, 11),
            load(true, 700, 11),
        ];
        assert_eq!(faces, [0, 1, 2, 3]);
        // The letters are the same at every size.
        assert_eq!(load(false, 400, 36), 0);

        let mut widths = faces.map(|face| shaper.word(face, "example").width);
        widths.sort();
        assert!(widths.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn knows_whether_a_font_has_small_capitals() {
        let mut shaper = shaper();
        let mut has_small_caps = |face| {
            let place = shaper.load(face);
            shaper.metrics(place).has_small_caps
        };
        let small_caps = Face {
            small_caps: true,
            ..UPRIGHT
        };
        assert!(has_small_caps(small_caps));
        assert!(!has_small_caps(Face {
            family: 1,
            italic: true,
            ..small_caps
        }));
    }

    #[test]
    fn hyphens_have_the_widths_of_both_parts() {
        let mut shaper = shaper();
        // Letters are kerned with the hyphen. The second hyphen of "official"
        // would split a ligature, and a soft hyphen has no width.
        for (family, text) in [
            (0, "representation"),
            (1, "official"),
            (1, "representation"),
            (2, "representation"),
            (2, "exten\u{ad}sive"),
            (0, "over\u{ad}all"),
            (1, "over\u{ad}all"),
            (2, "over\u{ad}all"),
        ] {
            let face = shaper.load(Face { family, ..UPRIGHT });
            let word = shaper.word(face, text);
            assert!(!word.hyphens.is_empty());
            for point in &word.hyphens {
                let (before, after) = text.split_at(point.offset as usize);
                let before = format!("{before}-");
                assert_eq!(point.before, shaper.shape(face, &before, &[]).width);
                assert_eq!(point.after, shaper.shape(face, after, &[]).width);
            }
        }
    }

    #[test]
    fn punctuation_at_the_edges_hangs() {
        let mut shaper = shaper();
        let face = shaper.load(UPRIGHT);
        let hang = |shaper: &mut Shaper, text| {
            let word = shaper.word(face, text);
            (word.hang_left > 0, word.hang_right > 0)
        };
        assert_eq!(hang(&mut shaper, "\u{201c}No\u{201d}"), (true, true));
        assert_eq!(hang(&mut shaper, "No,"), (false, true));
        assert_eq!(hang(&mut shaper, "No"), (false, false));
        assert!(shaper.metrics(face).hyphen_hang > 0);
    }

    #[test]
    fn measures_the_ink_of_a_word() {
        let mut shaper = built_in_shaper();
        let face = shaper.load(UPRIGHT);
        let mut ink = |text| {
            let word = shaper.word(face, text);
            (shaper.ink(&word), word.width)
        };
        let (h, width) = ink("H");
        // Capitals stand on the baseline, with space on both sides.
        assert!(h.left > 0 && h.right < width && h.below == 0);
        assert!((600..750).contains(&h.above));
        let (q, _) = ink("Q");
        assert!(q.below > 50);
        let (both, _) = ink("HQ");
        assert_eq!((both.left, both.below), (h.left, q.below));
        assert!(both.right > width + q.left);
        assert_eq!(shaper.metrics(face).capital_height, h.above);
    }

    #[test]
    fn the_ink_of_a_slanted_letter_leans_with_it() {
        let upright = Family::of_book([Some(AMARON[0].to_vec()), None, None, None]);
        let mut shaper = Shaper::new(vec![upright.unwrap()], "en");
        let mut ink = |italic| {
            let face = shaper.load(Face { italic, ..UPRIGHT });
            let word = shaper.word(face, "p");
            shaper.ink(&word)
        };
        let (straight, slanted) = (ink(false), ink(true));
        let lean = |height| (height as f32 * SLANT).round() as i32;
        assert_eq!(slanted.right, straight.right + lean(straight.above));
        assert_eq!(slanted.left, straight.left - lean(straight.below));
    }

    /// The built-in fonts in their order, with Amaron as family 0.
    fn built_in_shaper() -> Shaper {
        Shaper::new(built_in(), "en")
    }

    const GREEK: &str = "\u{3bb}\u{3cc}\u{3b3}\u{3bf}\u{3c2},";

    /// The face that a word is set in, if the text asks for `face`.
    fn face_of(shaper: &mut Shaper, face: Face, text: &str) -> Face {
        let place = shaper.load(face);
        let word = shaper.word(place, text);
        shaper.face(word.face)
    }

    #[test]
    fn a_word_is_set_in_another_family_if_a_letter_is_missing() {
        let mut shaper = built_in_shaper();
        let amaron = shaper.load(UPRIGHT);
        let word = shaper.word(amaron, GREEK);
        let literata = Face {
            family: 1,
            ..UPRIGHT
        };
        assert_eq!(shaper.face(word.face), literata);
        // The whole word, with the comma that Amaron has.
        assert!(word.glyphs.iter().all(|glyph| glyph.id != 0));
        let literata = shaper.load(literata);
        assert_eq!(*word, shaper.shape(literata, GREEK, &[]));
    }

    #[test]
    fn the_family_that_lacks_the_fewest_letters_wins() {
        let mut shaper = built_in_shaper();
        // Only Source Serif has a ballot box, though Literata comes first.
        assert_eq!(face_of(&mut shaper, UPRIGHT, "\u{2610}").family, 2);
        // No family has the Chinese letter.
        assert_eq!(face_of(&mut shaper, UPRIGHT, "\u{3bb}\u{6f22}").family, 1);
    }

    #[test]
    fn a_word_that_no_family_has_keeps_its_face() {
        let mut shaper = built_in_shaper();
        for family in [0, 1] {
            let face = Face { family, ..UPRIGHT };
            assert_eq!(face_of(&mut shaper, face, "\u{6f22}").family, family);
        }
    }

    #[test]
    fn an_ordinary_word_loads_no_other_face() {
        let mut shaper = built_in_shaper();
        let amaron = shaper.load(UPRIGHT);
        let word = shaper.word(amaron, "word");
        assert_eq!(word.face, amaron);
        assert_eq!(shaper.faces.len(), 1);
        assert!(Rc::ptr_eq(&word, &shaper.word(amaron, "word")));

        // A word from another family is kept in the same way.
        let greek = shaper.word(amaron, GREEK);
        assert!(Rc::ptr_eq(&greek, &shaper.word(amaron, GREEK)));
    }

    #[test]
    fn a_font_of_the_book_lends_no_letters_and_borrows_from_the_users_first() {
        // Amaron, Literata and Source Serif, then two families of a book: one
        // with almost no letters, and one that has Greek.
        let cut = with_glyphs(AMARON[0], Some(30));
        let empty = Family::of_book([Some(cut), None, None, None]).unwrap();
        let greek = Family::of_book([Some(SOURCE_SERIF[0].to_vec()), None, None, None]);
        let families = || {
            let mut families = built_in();
            families.push(Family::fixed([AMARON[0]; 4]).unwrap());
            families.push(Family::of_book([Some(AMARON[0].to_vec()), None, None, None]).unwrap());
            families.push(Family::of_book([Some(AMARON[0].to_vec()), None, None, None]).unwrap());
            families
        };
        let mut shaper = Shaper::new(families(), "en").with_user(2);
        assert_eq!(
            [1, 2, 3, 0].map(|number| shaper.family_of_book(number)),
            [Some(4), Some(5), None, None]
        );
        // A letter that both lack comes from the user's family, though the
        // first one has it too.
        let of_book = Face {
            family: 4,
            ..UPRIGHT
        };
        assert_eq!(face_of(&mut shaper, of_book, GREEK).family, 2);
        assert_eq!(face_of(&mut shaper, of_book, "word").family, 4);

        // Another family of the book has the letter, but lends it to nobody.
        let mut families = built_in();
        families.extend([empty, greek.unwrap()]);
        let mut shaper = Shaper::new(families, "en");
        let of_book = Face {
            family: 3,
            ..UPRIGHT
        };
        assert_eq!(face_of(&mut shaper, of_book, "word").family, 0);
        assert_eq!(face_of(&mut shaper, of_book, "\u{2610}").family, 2);
        assert_eq!(face_of(&mut shaper, UPRIGHT, GREEK).family, 1);
        assert_eq!(Shaper::new(built_in(), "en").family_of_book(1), None);
    }

    #[test]
    fn another_family_keeps_weight_and_slant() {
        let mut shaper = built_in_shaper();
        let bold_italic = Face {
            italic: true,
            weight: 700,
            ..UPRIGHT
        };
        let face = face_of(&mut shaper, bold_italic, GREEK);
        assert_eq!(
            face,
            Face {
                family: 1,
                ..bold_italic
            }
        );
    }

    #[test]
    fn missing_characters_are_visible() {
        let mut shaper = shaper();
        let face = shaper.load(UPRIGHT);
        let word = shaper.word(face, "\u{6f22}");
        assert_eq!(word.glyphs[0].id, 0);
        assert!(word.width > 0);
    }

    #[test]
    fn a_glyph_that_a_damaged_font_does_not_have_counts_as_missing() {
        let cut = AMARON.map(|font| with_glyphs(font, Some(30)));
        let mut shaper = Shaper::new(vec![Family::fixed(cut).unwrap()], "en");
        let face = shaper.load(UPRIGHT);
        let word = shaper.word(face, "example");
        assert!(word.glyphs.iter().all(|glyph| glyph.id == 0));
    }

    /// Also of variable fonts, whose widths are calculated for each weight.
    #[test]
    fn a_shaper_for_few_words_shapes_the_same() {
        let mut all = shaper();
        let mut few = shaper().for_few_words();
        for family in [0, 1, 2] {
            for weight in [400, 600] {
                let face = Face {
                    family,
                    weight,
                    ..UPRIGHT
                };
                let (a, b) = (all.load(face), few.load(face));
                let word = |shaper: &mut Shaper, face| shaper.shape(face, "AVoid fjord", &[]);
                assert_eq!(word(&mut all, a), word(&mut few, b), "{family} {weight}");
            }
        }
    }

    #[test]
    fn special_hyphens_and_spaces_need_no_glyph_of_their_own() {
        let mut shaper = shaper();
        for family in [0, 1, 2] {
            let face = shaper.load(Face { family, ..UPRIGHT });
            for c in ['\u{2011}', '\u{202f}', '\u{2003}', '\u{2060}', '\u{ad}'] {
                let word = shaper.word(face, &format!("a{c}b"));
                assert!(word.glyphs.iter().all(|glyph| glyph.id != 0), "{c:?}");
            }
        }
    }

    #[test]
    fn shapes_other_scripts() {
        let mut shaper = shaper();
        let face = shaper.load(UPRIGHT);
        for text in ["\u{3b1}\u{3b2}", "\u{434}\u{430}", "abc"] {
            let word = shaper.word(face, text);
            assert!(word.glyphs.iter().all(|glyph| glyph.id != 0), "{text}");
        }
    }

    #[test]
    fn keeps_words_until_the_limit() {
        let mut shaper = shaper();
        let face = shaper.load(UPRIGHT);
        let first = shaper.word(face, "word");
        assert!(Rc::ptr_eq(&first, &shaper.word(face, "word")));

        shaper.cached_bytes = CACHE_LIMIT + 1;
        shaper.word(face, "another");
        assert!(!Rc::ptr_eq(&first, &shaper.word(face, "word")));
        assert!(shaper.cached_bytes < 1000);
    }
}
