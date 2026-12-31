//! What tReader draws itself around the book. All about the look of a part is
//! in constants at the top of its file, and what the parts share is here.

pub mod bookmark;
pub mod definition;
#[cfg(test)]
mod fits;
pub mod found;
mod head;
mod icons;
pub mod keyboard;
pub mod list;
pub mod look;
pub mod menu;
pub mod note;
pub mod notice;
pub mod pad;
pub mod progress;
mod words;

use std::borrow::Cow;

use crate::draw::{GrayImage, Painter};
use crate::layout::{Area, Glyph, GlyphRun, PIXEL, Unit};
use crate::settings::Settings;
use crate::text::{Face, Shaper, Word};

/// The text of tReader is in Amaron, the first family, also if the book is
/// shown in another one. Its size does not follow that of the book.
const FAMILY: usize = 0;
const TITLE: Style = Style {
    size: 38,
    weight: 600,
};
const WORDS: Style = Style {
    size: 34,
    weight: 400,
};
/// A value, the current row of a list, the chosen tab or the main action.
const BOLD: Style = Style {
    size: WORDS.size,
    weight: 600,
};
/// The words below an icon or a number.
const SMALL: Style = Style {
    size: 30,
    weight: 400,
};
/// A digit or a letter alone on a button.
const DIGIT: Style = Style {
    size: 44,
    weight: 400,
};
/// One of the signs below alone on a button.
const SIGN: Style = Style {
    size: 52,
    weight: 400,
};
const MINUS: &str = "\u{2212}";
const PLUS: &str = "+";
/// To the screen of a list before or after the shown one, and to a list.
const BEFORE: &str = "\u{2039}";
const AFTER: &str = "\u{203a}";
/// Ends a text that is too long.
const ELLIPSIS: &str = "\u{2026}";
/// No screen has room for more characters of a text in one line.
const LONGEST_LINE: usize = 250;

/// The look of the panels, in pixels. The black line at the top of one.
const LINE: u16 = 3;
/// The line below a head or a part of a panel.
const RULE: u16 = 2;
/// The buttons stand in rows with this many places. They are as high as a row
/// of a list.
const COLUMNS: u16 = 3;
const BUTTON_HEIGHT: u16 = 88;
const BUTTON_EDGE: u16 = 2;
/// The edge of the main action of a panel.
const MAIN_EDGE: u16 = 4;
/// The radius of the corners of a button.
const CORNER: u16 = 10;
/// From the top of a button to the baseline of its words.
const BUTTON_BASELINE: u16 = 56;
const DIGIT_BASELINE: u16 = 60;
const ROW_GAP: u16 = 20;
/// From the lowest buttons to the end of their panel.
const BELOW_BUTTONS: u16 = 38;
/// A touch this far beside a button still means it.
const REACH: u16 = 10;

/// Whether the screen is narrow, as that of the PocketBook Q. The Clara and the
/// Era Lite are not.
fn is_narrow(settings: &Settings) -> bool {
    settings.screen.width < 900
}

/// An image, and what is needed to draw on it.
pub struct Canvas<'a> {
    pub image: &'a mut GrayImage,
    pub painter: &'a mut Painter,
    pub shaper: &'a mut Shaper,
    pub settings: Settings,
}

impl Canvas<'_> {
    /// Clears the page from a height down to the progress box. Without a box,
    /// nothing of the page is left below a panel.
    fn clear(&mut self, top: u16) -> Area {
        let end = match self.settings.strip {
            0 => self.settings.screen.height,
            _ => bottom(&self.settings),
        };
        let area = Area {
            x: 0,
            y: top,
            width: self.settings.screen.width,
            height: end - top,
        };
        self.image.fill(area, 255);
        area
    }

    /// A white panel with a line at its top, over the lower part of the page.
    fn panel(&mut self, top: u16) {
        let area = self.clear(top);
        let line = Area {
            height: LINE,
            ..area
        };
        self.image.fill(line, 0);
    }

    /// A rule over the whole width.
    fn rule(&mut self, y: u16) {
        let rule = Area {
            x: 0,
            y,
            width: self.settings.screen.width,
            height: RULE,
        };
        self.image.fill(rule, 0);
    }

    fn text(&mut self, words: &str, style: Style, x: u16, baseline: u16, align: Align) {
        #[cfg(test)]
        fits::record(fits::Drawn::Words(fits::Words::new(
            self.shaper,
            words,
            style,
            x,
            baseline,
            align,
        )));
        self.put(words, style, x, baseline, align);
    }

    fn put(&mut self, words: &str, style: Style, x: u16, baseline: u16, align: Align) {
        let run = text(self.shaper, words, style, x, baseline, align);
        let thickness = self.settings.thickness;
        self.painter.add(&[run], thickness, self.shaper, self.image);
    }

    fn buttons<T>(&mut self, buttons: &[Button<T>]) {
        for button in buttons {
            let &Button { words, area, .. } = button;
            let (style, baseline) = match words {
                MINUS | PLUS | BEFORE | AFTER => (SIGN, DIGIT_BASELINE),
                _ if words.len() == 1 => (DIGIT, DIGIT_BASELINE),
                _ if button.is_main => (BOLD, BUTTON_BASELINE),
                _ => (WORDS, BUTTON_BASELINE),
            };
            let edge = if button.is_main {
                MAIN_EDGE
            } else {
                BUTTON_EDGE
            };
            icons::frame(self.image, area, edge, CORNER);
            // The button of a head is lower than the others.
            let baseline = area.y + baseline - (BUTTON_HEIGHT - area.height) / 2;
            let middle = area.x + area.width / 2;
            self.text_inside(area, words, style, middle, baseline, Align::Middle);
        }
    }

    /// Words in an area that they must not leave, such as a button.
    fn text_inside(
        &mut self,
        #[cfg_attr(not(test), expect(unused_variables))] area: Area,
        words: &str,
        style: Style,
        x: u16,
        baseline: u16,
        align: Align,
    ) {
        #[cfg(test)]
        fits::record(fits::Drawn::Button(
            area,
            fits::Words::new(self.shaper, words, style, x, baseline, align),
        ));
        self.put(words, style, x, baseline, align);
    }
}

/// From the sides of the screen to words and buttons.
fn side(settings: &Settings) -> u16 {
    if is_narrow(settings) { 24 } else { 48 }
}

/// Between two buttons of a row.
fn column_gap(settings: &Settings) -> u16 {
    if is_narrow(settings) { 16 } else { 32 }
}

/// Where the rows of the panels end, which is the top of the progress box, or
/// of where it would be. So no button moves when the box goes or comes.
fn bottom(settings: &Settings) -> u16 {
    progress::area(settings).y
}

/// Words with their width in pixels, for a touch that depends on it.
struct Label {
    words: &'static str,
    width: u16,
}

impl Label {
    const fn new(words: &'static str, width: u16) -> Self {
        Label { words, width }
    }
}

/// A button, or another part of a panel that a touch can mean.
struct Button<T> {
    means: T,
    words: &'static str,
    area: Area,
    /// The one that a panel is for, which stands out.
    is_main: bool,
}

impl<T: Copy> Button<T> {
    /// A button in a row that starts at `top`. Columns count from 0.
    fn new(settings: &Settings, column: u16, top: u16, words: &'static str, means: T) -> Self {
        Button::in_columns(settings, COLUMNS, column, top, words, means)
    }

    /// The same in a row with another number of places.
    fn in_columns(
        settings: &Settings,
        columns: u16,
        column: u16,
        top: u16,
        words: &'static str,
        means: T,
    ) -> Self {
        let (side, gap) = (side(settings), column_gap(settings));
        let width = (settings.screen.width - 2 * side - (columns - 1) * gap) / columns;
        let area = Area {
            x: side + column * (width + gap),
            y: top,
            width,
            height: BUTTON_HEIGHT,
        };
        Button {
            means,
            words,
            area,
            is_main: false,
        }
    }

    fn main(self) -> Self {
        Button {
            is_main: true,
            ..self
        }
    }
}

/// The top of a row of buttons above an end of the panel. Rows count upwards
/// from 0.
fn row(bottom: u16, number: u16) -> u16 {
    bottom - BELOW_BUTTONS - BUTTON_HEIGHT - number * (BUTTON_HEIGHT + ROW_GAP)
}

/// The button that a touch means: the one that it is on, or else one within
/// reach. Of two of those, as on a narrow screen, it is the left one.
fn hit<T: Copy>(buttons: &[Button<T>], at: (i32, i32)) -> Option<T> {
    let left = buttons
        .iter()
        .filter(|button| is_near(button.area, at))
        .min_by_key(|button| (!contains(button.area, at), button.area.x));
    left.map(|button| button.means)
}

fn contains(area: Area, at: (i32, i32)) -> bool {
    is_within(area, at, 0)
}

/// Whether a touch is on an area or within reach of it.
fn is_near(area: Area, at: (i32, i32)) -> bool {
    is_within(area, at, REACH.into())
}

fn is_within(area: Area, (x, y): (i32, i32), reach: i32) -> bool {
    let inside = |start: u16, length: u16, at: i32| {
        (i32::from(start) - reach..i32::from(start + length) + reach).contains(&at)
    };
    inside(area.x, area.width, x) && inside(area.y, area.height, y)
}

/// The size in pixels and the weight of a text.
#[derive(Clone, Copy)]
struct Style {
    size: u16,
    weight: u16,
}

/// The point of a line of text that is at the given place.
#[derive(Clone, Copy)]
enum Align {
    Left,
    Middle,
    Right,
}

/// One line of text, with its baseline and `x` in pixels.
fn text(
    shaper: &mut Shaper,
    words: &str,
    style: Style,
    x: u16,
    baseline: u16,
    align: Align,
) -> GlyphRun {
    let word = shape(shaper, words, style.weight);
    let size = Unit::from(style.size) * PIXEL;
    let upem = shaper.metrics(word.face).units_per_em;
    let scale = |units: i32| (i64::from(units) * i64::from(size) / i64::from(upem)) as Unit;
    let before = match align {
        Align::Left => 0,
        Align::Middle => scale(word.width) / 2,
        Align::Right => scale(word.width),
    };
    let start = Unit::from(x) * PIXEL - before;
    let mut advance = 0;
    let glyphs = word.glyphs.iter().map(|glyph| {
        let placed = Glyph {
            id: glyph.id,
            x: start + scale(advance + i32::from(glyph.x_offset)),
            y: Unit::from(baseline) * PIXEL - scale(glyph.y_offset.into()),
        };
        advance += i32::from(glyph.advance);
        placed
    });
    GlyphRun {
        glyphs: glyphs.collect(),
        face: shaper.face(word.face),
        size,
    }
}

/// The width of a line of text in whole pixels, rounded up.
fn width(shaper: &mut Shaper, words: &str, style: Style) -> u16 {
    let word = shape(shaper, words, style.weight);
    let upem = shaper.metrics(word.face).units_per_em;
    (word.width as u32 * u32::from(style.size)).div_ceil(upem as u32) as u16
}

/// The words, or as many of them as fit in a width in pixels and an ellipsis.
fn cut<'a>(shaper: &mut Shaper, words: &'a str, style: Style, width: u16) -> Cow<'a, str> {
    // The longest title in a real book has over 60,000 characters.
    let end = words.char_indices().nth(LONGEST_LINE);
    let words = &words[..end.map_or(words.len(), |(end, _)| end)];
    let word = shape(shaper, words, style.weight);
    let upem = shaper.metrics(word.face).units_per_em;
    let room = i32::from(width) * upem / i32::from(style.size);
    if word.width <= room {
        return words.into();
    }
    let room = room - shape(shaper, ELLIPSIS, style.weight).width;
    // The first glyph that does not fit ends the part that is kept.
    let mut advance = 0;
    let first_out = word.glyphs.iter().find(|glyph| {
        advance += i32::from(glyph.advance);
        advance > room
    });
    let end = first_out.map_or(words.len(), |glyph| glyph.offset.into());
    let mut kept = &words[..end];
    // Whole words, unless the first one is already too long.
    if words[end..].starts_with(char::is_alphanumeric) {
        kept = kept.rsplit_once(' ').map_or(kept, |(whole, _)| whole);
    }
    let kept = kept.trim_end_matches([' ', '.', ',', ':', ';', '-', '\u{2013}', '\u{2014}']);
    format!("{kept}{ELLIPSIS}").into()
}

/// The words, or an ellipsis and as much of their end as fits after it in a
/// width in pixels.
fn end<'a>(shaper: &mut Shaper, words: &'a str, style: Style, width: u16) -> Cow<'a, str> {
    let word = shape(shaper, words, style.weight);
    let upem = shaper.metrics(word.face).units_per_em;
    let room = i32::from(width) * upem / i32::from(style.size);
    if word.width <= room {
        return words.into();
    }
    let room = room - shape(shaper, ELLIPSIS, style.weight).width;
    let mut advance = 0;
    let kept = word.glyphs.iter().rev().take_while(|glyph| {
        advance += i32::from(glyph.advance);
        advance <= room
    });
    let start = kept.last().map_or(words.len(), |glyph| glyph.offset.into());
    format!("{ELLIPSIS}{}", &words[start..]).into()
}

/// The words as one piece, in font units.
fn shape(shaper: &mut Shaper, words: &str, weight: u16) -> Word {
    let face = shaper.load(Face {
        family: FAMILY,
        italic: false,
        weight,
        optical_size: 0,
        small_caps: false,
    });
    shaper.shape_complete(face, words, &[])
}

/// Draws a white area with a black edge.
fn frame(image: &mut GrayImage, area: Area, edge: u16) {
    image.fill(area, 0);
    image.fill(area.inside(edge), 255);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::amaron;

    const STYLE: Style = Style {
        size: 40,
        weight: 400,
    };

    fn shaper() -> Shaper {
        Shaper::new(vec![amaron()], "en")
    }

    /// Where the first glyph starts and the last one ends.
    fn edges(words: &str, align: Align) -> (Unit, Unit) {
        let mut shaper = shaper();
        let run = text(&mut shaper, words, STYLE, 500, 100, align);
        assert!(run.glyphs.iter().all(|glyph| glyph.y == 100 * PIXEL));
        let word = shape(&mut shaper, words, STYLE.weight);
        let upem = shaper.metrics(word.face).units_per_em;
        let last = word.glyphs.last().unwrap().advance;
        let last = Unit::from(last) * 40 * PIXEL / upem;
        (run.glyphs[0].x, run.glyphs.last().unwrap().x + last)
    }

    #[test]
    fn places_text_by_its_left_end_middle_or_right_end() {
        let (left, right) = edges("Close book", Align::Left);
        let length = right - left;
        assert_eq!(left, 500 * PIXEL);
        assert!(length > 150 * PIXEL);
        let (left, right) = edges("Close book", Align::Middle);
        assert!((left + right - 1000 * PIXEL).abs() <= 2);
        let (_, right) = edges("Close book", Align::Right);
        assert!((right - 500 * PIXEL).abs() <= 2);
    }

    #[test]
    fn leaves_a_text_that_fits() {
        let mut shaper = shaper();
        let whole = width(&mut shaper, "one two three", STYLE);
        let cut = cut(&mut shaper, "one two three", STYLE, whole);
        assert!(matches!(cut, Cow::Borrowed("one two three")));
    }

    #[test]
    fn cuts_a_long_text_after_a_word() {
        let mut shaper = shaper();
        // Room for the second word and no more, or for a part of it.
        for (room, expected) in [("one two\u{2026}", "one two"), ("one tw\u{2026}", "one")] {
            let room = width(&mut shaper, room, STYLE);
            let cut = cut(&mut shaper, "one two three four", STYLE, room);
            assert_eq!(cut, format!("{expected}\u{2026}"));
        }
        // No comma or full stop before the ellipsis.
        let room = width(&mut shaper, "one, two\u{2026}", STYLE);
        let cut = cut(&mut shaper, "one, two, three", STYLE, room);
        assert_eq!(cut, "one, two\u{2026}");
    }

    #[test]
    fn shows_the_end_of_words_that_are_too_long() {
        let mut shaper = shaper();
        let room = width(&mut shaper, "\u{2026}ree four", STYLE);
        let shown = end(&mut shaper, "one two three four", STYLE, room);
        assert_eq!(shown, "\u{2026}ree four");
        let shown = end(&mut shaper, "e four", STYLE, room);
        assert!(matches!(shown, Cow::Borrowed("e four")));
    }

    #[test]
    fn nothing_of_the_page_shows_below_a_panel_without_a_progress_box() {
        let settings = Settings {
            strip: 0,
            ..Settings::default()
        };
        // A page that is all ink.
        let mut image = GrayImage::new(settings.screen);
        image.pixels.fill(0);
        let mut canvas = Canvas {
            image: &mut image,
            painter: &mut Painter::default(),
            shaper: &mut shaper(),
            settings,
        };
        canvas.panel(1000);
        let below = usize::from(1000 + LINE) * image.width;
        assert!(image.pixels[below..].iter().all(|&pixel| pixel == 255));
    }

    #[test]
    fn a_touch_right_beside_a_button_means_it() {
        let settings = Settings::default();
        let top = row(bottom(&settings), 0);
        let buttons = [0, 1].map(|column| Button::new(&settings, column, top, "", column));
        // From 48 to 351 and from 384 to 687 across, from 1296 to 1383 down.
        let row = |xs: [i32; 6]| xs.map(|x| hit(&buttons, (x, 1300)));
        assert_eq!(
            row([37, 38, 361, 362, 373, 374]),
            [None, Some(0), Some(0), None, None, Some(1)]
        );
        let column = [1285, 1286, 1393, 1394].map(|y| hit(&buttons, (400, y)));
        assert_eq!(column, [None, Some(1), Some(1), None]);
    }

    #[test]
    fn cuts_within_a_first_word_that_is_too_long() {
        let mut shaper = shaper();
        let room = width(&mut shaper, "abcde\u{2026}", STYLE);
        let cut = cut(&mut shaper, "abcdefghijklmnop", STYLE, room);
        assert_eq!(cut, "abcde\u{2026}");
    }
}
