//! Font families, and one style of a family.

use harfrust::font::{Font, Source};

/// The weight from which a family of static fonts uses its bold ones.
const BOLD: u16 = 600;

/// How far a slanted letter leans to the right for each pixel of height, where
/// a font of a book has no italic. It is about the lean of common italics.
pub(crate) const SLANT: f32 = 0.2;

/// The fonts of one design. A variable font covers all weights, so there the
/// bold fonts are the same as the others.
pub struct Family {
    regular: Font,
    italic: Font,
    bold: Font,
    bold_italic: Font,
    /// The hash of the font files if they are the user's own, otherwise 0.
    pub(crate) own: u64,
    /// The name that the user chooses it by. The built-in and own families have
    /// one.
    pub(crate) name: String,
    /// It is a family that the book carries, which lends no letters to others.
    pub(crate) of_book: bool,
    /// The italic font is the upright one, which is slanted when it is drawn.
    /// For the regular and the bold weight.
    slanted: [bool; 2],
}

/// One style of a family. It is all that drawing needs to know about the font
/// of a glyph, besides its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Face {
    /// The place of the family in the list given to the shaper.
    pub family: usize,
    pub italic: bool,
    pub weight: u16,
    /// The size in points that the letter shapes are made for, or 0 if the
    /// font has only one set of them.
    pub optical_size: u16,
    /// Lower case letters are small capitals.
    pub small_caps: bool,
}

/// The built-in fonts, with the default first. A word with a letter that its
/// family lacks is set in another one of them that has it.
pub fn built_in() -> Vec<Family> {
    vec![amaron(), literata(), source_serif()]
}

/// A built-in font, and the default.
pub fn amaron() -> Family {
    Family::fixed([
        include_bytes!("../../../fonts/amaron/Amaron-Regular.ttf").as_slice(),
        include_bytes!("../../../fonts/amaron/Amaron-Italic.ttf").as_slice(),
        include_bytes!("../../../fonts/amaron/Amaron-Bold.ttf").as_slice(),
        include_bytes!("../../../fonts/amaron/Amaron-BoldItalic.ttf").as_slice(),
    ])
    .expect("built-in fonts are valid")
    .named("Amaron")
}

/// A built-in font.
pub fn literata() -> Family {
    Family::variable(
        include_bytes!("../../../fonts/literata/Literata.ttf").as_slice(),
        include_bytes!("../../../fonts/literata/Literata-Italic.ttf").as_slice(),
    )
    .expect("built-in fonts are valid")
    .named("Literata")
}

/// A built-in font.
pub fn source_serif() -> Family {
    Family::variable(
        include_bytes!("../../../fonts/source-serif-4/SourceSerif4.ttf").as_slice(),
        include_bytes!("../../../fonts/source-serif-4/SourceSerif4-Italic.ttf").as_slice(),
    )
    .expect("built-in fonts are valid")
    .named("Source Serif 4")
}

impl Family {
    fn named(mut self, name: &str) -> Self {
        self.name = name.to_owned();
        self
    }

    /// Takes the contents of an upright and an italic variable font. They can
    /// be static, owned or memory-mapped. None if one of them is not a font.
    pub fn variable(upright: impl Into<Source>, italic: impl Into<Source>) -> Option<Self> {
        let upright = Font::new(upright, 0)?;
        let italic = Font::new(italic, 0)?;
        Some(Family {
            bold: upright.clone(),
            bold_italic: italic.clone(),
            regular: upright,
            italic,
            own: 0,
            name: String::new(),
            of_book: false,
            slanted: [false; 2],
        })
    }

    /// Takes the contents of the regular, italic, bold and bold italic font.
    pub fn fixed([regular, italic, bold, bold_italic]: [impl Into<Source>; 4]) -> Option<Self> {
        Some(Family {
            regular: Font::new(regular, 0)?,
            italic: Font::new(italic, 0)?,
            bold: Font::new(bold, 0)?,
            bold_italic: Font::new(bold_italic, 0)?,
            own: 0,
            name: String::new(),
            of_book: false,
            slanted: [false; 2],
        })
    }

    /// Takes the files that a book has of a family, at least one, in the order
    /// of [`fixed`](Self::fixed). A missing italic is the upright font,
    /// slanted when it is drawn, since italic has a meaning. A missing bold is
    /// the regular one. None if a file is not a font.
    pub fn of_book(files: [Option<Vec<u8>>; 4]) -> Option<Self> {
        let font = |file: Option<Vec<u8>>| match file {
            Some(bytes) => Font::new(bytes, 0).map(Some),
            None => Some(None),
        };
        let [regular, italic, bold, bold_italic] = files;
        let (regular, italic) = (font(regular)?, font(italic)?);
        let (bold, bold_italic) = (font(bold)?, font(bold_italic)?);
        // Without an upright font, what there is stands for all.
        let has_upright = regular.is_some() || bold.is_some();
        let slanted_regular = has_upright && italic.is_none();
        let slanted = [slanted_regular, slanted_regular && bold_italic.is_none()];
        let regular = regular
            .or_else(|| bold.clone())
            .or_else(|| italic.clone())
            .or_else(|| bold_italic.clone())?;
        let bold = bold.unwrap_or_else(|| regular.clone());
        let bold_italic = bold_italic
            .or_else(|| italic.clone())
            .unwrap_or_else(|| bold.clone());
        Some(Family {
            italic: italic.unwrap_or_else(|| regular.clone()),
            regular,
            bold,
            bold_italic,
            own: 0,
            name: String::new(),
            of_book: true,
            slanted,
        })
    }

    /// Whether the glyphs of a face are those of an upright font, to be slanted.
    pub fn is_slanted(&self, face: Face) -> bool {
        face.italic && self.slanted[usize::from(face.weight >= BOLD)]
    }

    /// The font at the weight and optical size of a face.
    pub fn instance(&self, face: Face) -> Font {
        // A static font ignores the variations.
        self.font(face)
            .instance_builder()
            .variations([
                ("wght", face.weight as f32),
                ("opsz", face.optical_size as f32),
            ])
            .build()
    }

    pub fn has_optical_sizes(&self, face: Face) -> bool {
        self.font(face)
            .axes()
            .iter()
            .any(|axis| axis.tag() == "opsz")
    }

    fn font(&self, face: Face) -> &Font {
        match (face.italic, face.weight >= BOLD) {
            (false, false) => &self.regular,
            (true, false) => &self.italic,
            (false, true) => &self.bold,
            (true, true) => &self.bold_italic,
        }
    }
}

/// The optical size for text of a size in points. There are only four, one
/// for each usual group of text sizes, because letters have other widths in
/// each, so that every one needs its own shaped words. All usual sizes of book
/// text share the second.
pub fn optical_size(points: f32) -> u16 {
    match points {
        ..8.0 => 8,
        ..14.0 => 11,
        ..24.0 => 18,
        _ => 36,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fonts::AMARON;

    #[test]
    fn rejects_what_is_no_font() {
        assert!(Family::variable(b"text".as_slice(), b"text".as_slice()).is_none());
        assert!(Family::fixed([b"text".as_slice(); 4]).is_none());
    }

    #[test]
    fn a_family_of_a_book_makes_do_with_the_files_that_it_has() {
        let widths = |files: [Option<usize>; 4]| {
            let files = files.map(|file| file.map(|style| AMARON[style].to_vec()));
            let family = Family::of_book(files).unwrap();
            [(false, 400), (true, 400), (false, 700), (true, 700)].map(|(italic, weight)| {
                let face = Face {
                    family: 0,
                    italic,
                    weight,
                    optical_size: 0,
                    small_caps: false,
                };
                let font = family.instance(face);
                let style = AMARON.iter().position(|bytes| {
                    let other = Font::new(*bytes, 0).unwrap();
                    let glyph = |font: &Font| {
                        let shaper = harfrust::ShaperFont::new(font);
                        let a = font.charmap().map_unicode('a').unwrap();
                        shaper.glyph_h_advance(a)
                    };
                    glyph(&other) == glyph(&font)
                });
                (style.unwrap(), family.is_slanted(face))
            })
        };
        let all = [Some(0), Some(1), Some(2), Some(3)];
        let plain = [(0, false), (1, false), (2, false), (3, false)];
        assert_eq!(widths(all), plain);
        let regular = [Some(0), None, None, None];
        assert_eq!(
            widths(regular),
            [(0, false), (0, true), (0, false), (0, true)]
        );
        let no_bold = [Some(0), Some(1), None, None];
        assert_eq!(
            widths(no_bold),
            [(0, false), (1, false), (0, false), (1, false)]
        );
        let no_italic = [Some(0), None, Some(2), None];
        assert_eq!(
            widths(no_italic),
            [(0, false), (0, true), (2, false), (2, true)]
        );
        // Without an upright font nothing is slanted.
        let italic = [None, Some(1), None, None];
        assert_eq!(widths(italic), [1, 1, 1, 1].map(|style| (style, false)));
        assert!(Family::of_book([None, None, None, None]).is_none());
        let broken = [Some(AMARON[0].to_vec()), Some(b"text".to_vec()), None, None];
        assert!(Family::of_book(broken).is_none());
    }

    #[test]
    fn usual_text_sizes_share_an_optical_size() {
        assert_eq!([7.9, 8.0, 13.9].map(optical_size), [8, 11, 11]);
        assert_eq!([14.0, 24.0].map(optical_size), [18, 36]);
    }
}
