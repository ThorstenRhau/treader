//! Own fonts for the tests, made from fonts of this repository with another
//! family name or other units.

// The tests of `kobo` use only a part of it.
#![allow(dead_code)]

/// Regular, italic, bold and bold italic.
pub const AMARON: [&[u8]; 4] = [
    include_bytes!("../../fonts/amaron/Amaron-Regular.ttf"),
    include_bytes!("../../fonts/amaron/Amaron-Italic.ttf"),
    include_bytes!("../../fonts/amaron/Amaron-Bold.ttf"),
    include_bytes!("../../fonts/amaron/Amaron-BoldItalic.ttf"),
];

/// Upright and italic.
pub const LITERATA: [&[u8]; 2] = [
    include_bytes!("../../fonts/literata/Literata.ttf"),
    include_bytes!("../../fonts/literata/Literata-Italic.ttf"),
];

/// Upright and italic.
pub const SOURCE_SERIF: [&[u8]; 2] = [
    include_bytes!("../../fonts/source-serif-4/SourceSerif4.ttf"),
    include_bytes!("../../fonts/source-serif-4/SourceSerif4-Italic.ttf"),
];

/// A font with the family name `to` in place of `from`, which is as long.
pub fn renamed(font: &[u8], from: &str, to: &str) -> Vec<u8> {
    let utf16 =
        |name: &str| -> Vec<u8> { name.encode_utf16().flat_map(u16::to_be_bytes).collect() };
    let (from, to) = (utf16(from), utf16(to));
    assert_eq!(from.len(), to.len());
    let mut font = font.to_vec();
    for at in 0..font.len() {
        if font[at..].starts_with(&from) {
            font[at..at + to.len()].copy_from_slice(&to);
        }
    }
    font
}

/// A font that says it is drawn on another number of units per em, so that its
/// letters have another size.
pub fn with_units_per_em(font: &[u8], units: u16) -> Vec<u8> {
    let (_, head) = table(font, b"head");
    let mut font = font.to_vec();
    font[head + 18..head + 20].copy_from_slice(&units.to_be_bytes());
    font
}

/// A damaged font that says it has another number of glyphs, or nothing about
/// their number.
pub fn with_glyphs(font: &[u8], count: Option<u16>) -> Vec<u8> {
    let (record, maxp) = table(font, b"maxp");
    let mut font = font.to_vec();
    match count {
        Some(count) => font[maxp + 4..maxp + 6].copy_from_slice(&count.to_be_bytes()),
        None => font[record..record + 4].copy_from_slice(b"gone"),
    }
    font
}

/// A TrueType font in which a glyph has no outline, as in a font that is cut
/// down to a few letters.
pub fn with_empty_glyph(font: &[u8], glyph: u16) -> Vec<u8> {
    let (_, head) = table(font, b"head");
    let size = if font[head + 51] == 1 { 4 } else { 2 };
    let (_, loca) = table(font, b"loca");
    let start = loca + size * usize::from(glyph);
    let mut font = font.to_vec();
    // It starts where the next one does.
    font.copy_within(start + size..start + 2 * size, start);
    font
}

/// A font without its map from characters to glyphs, so that it has no letter
/// of any text.
pub fn without_letters(font: &[u8]) -> Vec<u8> {
    let (record, _) = table(font, b"cmap");
    let mut font = font.to_vec();
    font[record..record + 4].copy_from_slice(b"gone");
    font
}

/// Where the record of a table is, and where the table starts.
fn table(font: &[u8], tag: &[u8; 4]) -> (usize, usize) {
    let records = font[12..].as_chunks::<16>().0;
    let place = records.iter().position(|record| record.starts_with(tag));
    let record = 12 + 16 * place.unwrap();
    let start = u32::from_be_bytes(font[record + 8..record + 12].try_into().unwrap());
    (record, start as usize)
}
