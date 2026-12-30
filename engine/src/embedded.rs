//! The fonts that a book carries, as the `@font-face` rules of its style sheets
//! say. A rule in the `<style>` of a page does not count.

use std::cmp::Reverse;

use simplecss::DeclarationTokenizer;

use crate::epub::{Book, Link};
use crate::text::{Family, counts_its_glyphs};

/// The paths of the regular, italic, bold and bold italic file of a family.
type Files = [Option<String>; 4];

/// Adobe's way to obscure a font changes this many bytes at its start.
const OBSCURED: usize = 1024;

/// The families of a book.
#[derive(Debug, Default)]
pub struct Fonts {
    /// In lower case. [`TextStyle::font`](crate::style::TextStyle::font) counts
    /// them from 1.
    pub names: Vec<String>,
    /// Those of each name, in the same order.
    files: Vec<Files>,
}

impl Fonts {
    /// The families whose files the book has. There are none if no style sheet
    /// gives text any of them, so that they are not offered in vain.
    pub(crate) fn find(book: &Book) -> Self {
        // Without this, a few books with large style sheets open more slowly.
        let has_fonts = book.paths().any(|path| {
            let path = path.to_ascii_lowercase();
            path.ends_with(".ttf") || path.ends_with(".otf")
        });
        if !has_fonts {
            return Self::default();
        }
        let mut sheets: Vec<&str> = book.paths().filter(|p| p.ends_with(".css")).collect();
        // The same family comes first at each opening.
        sheets.sort_unstable();

        let mut fonts = Self::default();
        // How far the weight of each file is from the wanted one, and then its
        // size: of two files for the same, the larger one is the fuller font.
        let mut ranks: Vec<[(u16, Reverse<usize>); 4]> = Vec::new();
        let mut used = Vec::new();
        for path in sheets {
            let Ok(sheet) = book.read_text(path) else {
                continue;
            };
            for (number, part) in sheet.split("@font-face").enumerate() {
                let (rule, rest) = match number {
                    0 => ("", part),
                    _ => part.split_once('}').unwrap_or((part, "")),
                };
                for value in rest.split("font-family").skip(1) {
                    let value = value.split([';', '}', '!']).next().unwrap_or_default();
                    let value = value.trim_start().trim_start_matches(':');
                    used.extend(names(value).map(str::to_ascii_lowercase));
                }
                let rule = rule.split_once('{').map_or("", |(_, rule)| rule);
                let Some(face) = FontFace::parse(rule, path, book) else {
                    continue;
                };
                let place = fonts.names.iter().position(|name| *name == face.name);
                let place = place.unwrap_or_else(|| {
                    fonts.names.push(face.name);
                    fonts.files.push(Files::default());
                    ranks.push([(u16::MAX, Reverse(0)); 4]);
                    fonts.names.len() - 1
                });
                let is_bold = face.weight >= 600;
                let style = usize::from(face.is_italic) + 2 * usize::from(is_bold);
                let distance = face.weight.abs_diff(if is_bold { 700 } else { 400 });
                let rank = (distance, Reverse(book.size(&face.file)));
                if rank < ranks[place][style] {
                    ranks[place][style] = rank;
                    fonts.files[place][style] = Some(face.file);
                }
            }
        }
        match fonts.names.iter().any(|name| used.contains(name)) {
            true => fonts,
            false => Self::default(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

/// The names of a `font-family` value.
pub(crate) fn names(value: &str) -> impl Iterator<Item = &str> {
    value
        .split(',')
        .map(|name| name.trim().trim_matches(['"', '\'']))
}

/// One `@font-face` rule with a file that the book has.
struct FontFace {
    name: String,
    file: String,
    weight: u16,
    is_italic: bool,
}

impl FontFace {
    /// `sheet` is the path of the style sheet with the rule.
    fn parse(rule: &str, sheet: &str, book: &Book) -> Option<Self> {
        let (mut name, mut file, mut weight, mut is_italic) = (None, None, 400, false);
        for declaration in DeclarationTokenizer::from(rule) {
            let value = declaration.value.trim();
            match declaration.name.to_ascii_lowercase().as_str() {
                "font-family" => name = names(value).next().map(str::to_ascii_lowercase),
                "font-weight" if value.eq_ignore_ascii_case("bold") => weight = 700,
                "font-weight" => weight = value.parse().unwrap_or(400),
                "font-style" => is_italic = !value.eq_ignore_ascii_case("normal"),
                "src" => {
                    let urls = value.split("url(").skip(1);
                    let mut paths = urls.filter_map(|url| {
                        let url = url.split_once(')')?.0;
                        Some(Link::resolve(sheet, names(url).next()?).path)
                    });
                    file = paths.find(|path| book.size(path) > 0).or(file);
                }
                _ => {}
            }
        }
        Some(FontFace {
            name: name?,
            file: file?,
            weight,
            is_italic,
        })
    }
}

/// Reads the families of a book into memory, in the order of their names. One
/// file that cannot be used makes all of them unusable, as with an own font.
pub fn read(book: &Book) -> Result<Vec<Family>, String> {
    let read = |path: &String| {
        let mut bytes = book
            .read(path)
            .map_err(|error| format!("{path}: {error}"))?;
        // What does not start as a font does may be obscured.
        let is_font = matches!(bytes.get(..4), Some([0, 1, 0, 0] | b"OTTO"));
        if let Some(uuid) = book.uuid.filter(|_| !is_font) {
            reveal(&mut bytes, uuid);
        }
        match counts_its_glyphs(&bytes) {
            true => Ok(bytes),
            false => Err(format!("{path} is broken")),
        }
    };
    let families = book.fonts.files.iter().map(|files| {
        let mut bytes = [None, None, None, None];
        for (bytes, path) in bytes.iter_mut().zip(files) {
            *bytes = path.as_ref().map(read).transpose()?;
        }
        Family::of_book(bytes).ok_or_else(|| "a font of the book is broken".to_owned())
    });
    families.collect()
}

/// Undoes Adobe's way to obscure a font, which mixes its start with the UUID of
/// the book. Doing it again obscures the font.
fn reveal(font: &mut [u8], uuid: [u8; 16]) {
    for (byte, key) in font.iter_mut().take(OBSCURED).zip(uuid.iter().cycle()) {
        *byte ^= key;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_epub::TestEpub;
    use crate::test_fonts::{AMARON, with_glyphs};
    use crate::text::{Face, Shaper};

    /// A book with a style sheet in a folder, and font files.
    fn book(identifiers: &str, css: &str, files: &[(&str, &[u8])]) -> Book {
        let mut all: Vec<(&str, &[u8])> = vec![("OEBPS/css/a.css", css.as_bytes())];
        all.extend(files);
        let epub = TestEpub::identified(identifiers, "<p>text</p>", &all);
        Book::open(&epub.path).unwrap()
    }

    fn face(name: &str, rest: &str, url: &str) -> String {
        format!("@font-face {{ font-family: {name}; {rest} src: url({url}) }}\n")
    }

    const USED: &str = "p { font-family: One, serif }";

    /// The files of each family, without their folder.
    fn files(book: &Book) -> Vec<(&str, [&str; 4])> {
        fn name(path: &Option<String>) -> &str {
            let path = path.as_deref().unwrap_or("-");
            path.rsplit('/').next().unwrap()
        }
        let families = book.fonts.names.iter().zip(&book.fonts.files);
        families
            .map(|(family, files)| (family.as_str(), files.each_ref().map(name)))
            .collect()
    }

    #[test]
    fn finds_the_families_of_the_style_sheets() {
        let css = [
            face("'ONE'", "", "'../f/r.ttf'"),
            face("\"One\"", "font-style: italic;", "\"../f/i%20.ttf\""),
            face("one", "font-weight: bold;", "../f/b.OTF"),
            face(
                "one",
                "font-weight: 800; font-style: oblique;",
                "../f/bi.ttf",
            ),
            face("Gone", "", "../f/gone.ttf"),
            face("Two Words", "", "../f/gone.woff), url(../f/r.ttf"),
            USED.into(),
        ]
        .concat();
        let font = AMARON[0];
        let names = ["r.ttf", "i .ttf", "b.OTF", "bi.ttf"];
        let paths = names.map(|name| format!("OEBPS/f/{name}"));
        let fonts: Vec<(&str, &[u8])> = paths.iter().map(|path| (path.as_str(), font)).collect();
        let book = book("", &css, &fonts);
        assert_eq!(
            files(&book),
            [
                ("one", ["r.ttf", "i .ttf", "b.OTF", "bi.ttf"]),
                ("two words", ["r.ttf", "-", "-", "-"]),
            ]
        );
    }

    #[test]
    fn of_two_weights_the_usual_one_is_taken() {
        let css = [
            face("one", "font-weight: 100;", "thin.ttf"),
            face("one", "", "regular.ttf"),
            face("one", "font-weight: 500;", "medium.ttf"),
            face("one", "font-weight: 900;", "black.ttf"),
            face("one", "font-weight: 700;", "bold.ttf"),
            USED.into(),
        ]
        .concat();
        let names = ["thin", "regular", "medium", "black", "bold"];
        let paths = names.map(|name| format!("OEBPS/css/{name}.ttf"));
        let fonts: Vec<(&str, &[u8])> = paths.iter().map(|p| (p.as_str(), AMARON[0])).collect();
        let expected = ["regular.ttf", "-", "bold.ttf", "-"];
        assert_eq!(files(&book("", &css, &fonts)), [("one", expected)]);
    }

    #[test]
    fn of_two_files_of_one_weight_the_larger_one_is_taken() {
        let css = [
            face("one", "", "a.ttf"),
            face("one", "", "b.ttf"),
            face("one", "", "c.ttf"),
            USED.into(),
        ]
        .concat();
        let fonts: [(&str, &[u8]); 3] = [
            ("OEBPS/css/a.ttf", &AMARON[0][..100]),
            ("OEBPS/css/b.ttf", AMARON[0]),
            ("OEBPS/css/c.ttf", &AMARON[0][..200]),
        ];
        let expected = ["b.ttf", "-", "-", "-"];
        assert_eq!(files(&book("", &css, &fonts)), [("one", expected)]);
    }

    #[test]
    fn families_that_no_rule_gives_to_text_are_not_offered() {
        let one = face("one", "", "r.ttf");
        let fonts: [(&str, &[u8]); 1] = [("OEBPS/css/r.ttf", AMARON[0])];
        for css in [one.clone(), format!("{one}p {{ font-family: serif }}")] {
            assert!(book("", &css, &fonts).fonts.is_empty(), "{css}");
        }
        for used in [
            "p{font-family:'One'}",
            "p { font-family: x, ONE !important }",
        ] {
            for css in [format!("{used}{one}"), format!("{one}{used}")] {
                assert_eq!(book("", &css, &fonts).fonts.names, ["one"], "{css}");
            }
        }
        // Without a file there is no family.
        assert!(book("", &format!("{one}{USED}"), &[]).fonts.is_empty());
    }

    fn width(families: Vec<Family>) -> i32 {
        let mut shaper = Shaper::new(families, "en");
        let face = shaper.load(Face {
            family: 0,
            italic: false,
            weight: 400,
            optical_size: 11,
            small_caps: false,
        });
        shaper.word(face, "example").width
    }

    #[test]
    fn reads_obscured_fonts_with_the_identifier_that_is_a_uuid() {
        let uuid = 0x0123_4567_89ab_cdef_0123_4567_89ab_cdef_u128.to_be_bytes();
        let mut obscured = AMARON[0].to_vec();
        reveal(&mut obscured, uuid);
        assert_ne!(obscured[..4], AMARON[0][..4]);
        assert_eq!(obscured[OBSCURED..], AMARON[0][OBSCURED..]);

        let identifiers = "<dc:identifier>isbn:9780000000000</dc:identifier>
            <dc:identifier>urn:uuid:01234567-89AB-CDEF-0123-456789abcdef</dc:identifier>
            <dc:identifier>urn:uuid:11111111-1111-1111-1111-111111111111</dc:identifier>";
        let css = [face("one", "", "r.ttf"), USED.into()].concat();
        let files: [(&str, &[u8]); 1] = [("OEBPS/css/r.ttf", &obscured)];
        let families = read(&book(identifiers, &css, &files)).unwrap();
        assert_eq!(width(families), width(vec![crate::text::amaron()]));
        // Without the UUID it stays unreadable.
        let error = read(&book("", &css, &files)).err().unwrap();
        assert_eq!(error, "OEBPS/css/r.ttf is broken");
    }

    #[test]
    fn one_broken_file_makes_all_unusable() {
        let css = [
            face("one", "", "r.ttf"),
            face("two", "", "b.ttf"),
            USED.into(),
        ]
        .concat();
        let cut = with_glyphs(AMARON[1], Some(30));
        for broken in [&cut[..], b"no font at all"] {
            let files = [("OEBPS/css/r.ttf", AMARON[0]), ("OEBPS/css/b.ttf", broken)];
            let error = read(&book("", &css, &files)).err().unwrap();
            assert_eq!(error, "OEBPS/css/b.ttf is broken");
        }
    }
}
