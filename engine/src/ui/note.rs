//! A note over the lower part of its page, in the font of the book.

use crate::draw::GrayImage;
use crate::settings::{Margins, Settings};
use crate::ui::{self, Button, Canvas, LINE, words};

/// The text of a note is this much smaller than that of the book, in percent.
const SIZE: u16 = 90;
/// What a note may cover of the screen, in percent.
const MOST: u16 = 60;
/// The look, in pixels. From the top of the panel to the first line.
const ABOVE_TEXT: u16 = 26;
/// From the last line to the end of the panel, or down to the button.
const BELOW_TEXT: u16 = 34;

/// A note, or as much of it as has room in its panel.
pub struct Note {
    /// As wide as the screen, and cut off below the last line.
    image: GrayImage,
    /// The rest had no room.
    is_cut: bool,
}

impl Note {
    /// A note from the first page that it makes with the [`settings`] for
    /// this.
    pub fn new(mut image: GrayImage, is_cut: bool) -> Self {
        let last = image.pixels.iter().rposition(|&pixel| pixel < 255);
        image.height = last.map_or(0, |last| last / image.width + 1);
        image.pixels.truncate(image.height * image.width);
        Note { image, is_cut }
    }
}

/// The settings for a note: its text, on a page that is as high as the largest
/// panel, or as what the button leaves of it.
pub fn settings(book: &Settings, is_cut: bool) -> Settings {
    let mut settings = *book;
    settings.screen.height = text_end(book, is_cut) - highest(book);
    settings.size = book.size * SIZE / 100;
    settings.strip = 0;
    settings.margins = Margins {
        top: ABOVE_TEXT,
        right: ui::side(book),
        bottom: 0,
        left: ui::side(book),
    };
    settings
}

/// The top of the panel of a note, which is as high as its text.
pub(super) fn top(note: &Note, settings: &Settings) -> u16 {
    text_end(settings, note.is_cut) - note.image.height as u16
}

/// The top of the highest panel.
pub(super) fn highest(settings: &Settings) -> u16 {
    settings.screen.height - (settings.screen.height / 100 * MOST)
}

pub fn draw(note: &Note, canvas: &mut Canvas) {
    let settings = canvas.settings;
    draw_from(note, top(note, &settings), canvas);
    canvas.buttons(&buttons(note, &settings));
}

/// Draws the panel from a height down, with the text at its top.
pub(super) fn draw_from(note: &Note, top: u16, canvas: &mut Canvas) {
    canvas.panel(top);
    // Below the line of the panel, where the note has only its margin.
    let from = usize::from(LINE) * note.image.width;
    let to = usize::from(top) * note.image.width;
    // A note can be without ink, and its image without rows.
    let pixels = note.image.pixels.get(from..).unwrap_or_default();
    canvas.image.pixels[to + from..][..pixels.len()].copy_from_slice(pixels);
}

/// Whether a touch means the button that goes to the note.
pub fn hit(note: &Note, settings: &Settings, at: (i32, i32)) -> bool {
    ui::hit(&buttons(note, settings), at).is_some()
}

/// Where the last line may end.
fn text_end(settings: &Settings, is_cut: bool) -> u16 {
    let end = ui::bottom(settings);
    let end = if is_cut { ui::row(end, 0) } else { end };
    end - BELOW_TEXT
}

fn buttons(note: &Note, settings: &Settings) -> Vec<Button<()>> {
    let top = ui::row(ui::bottom(settings), 0);
    let button = || Button::new(settings, 0, top, words::go_to_note(settings), ());
    note.is_cut.then(button).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_as_high_as_its_text() {
        let settings = settings(&Settings::default(), false);
        let mut image = GrayImage::new(settings.screen);
        image.pixels[1072 * 90 + 500] = 0;
        let note = Note::new(image, false);
        assert_eq!(
            (note.image.height, note.image.pixels.len()),
            (91, 91 * 1072)
        );
    }

    #[test]
    fn covers_no_more_than_60_percent() {
        let book = Settings::default();
        for is_cut in [false, true] {
            let height = settings(&book, is_cut).screen.height;
            let top = text_end(&book, is_cut) - height;
            assert_eq!(top, 1448 - 840);
        }
    }

    #[test]
    fn the_text_of_a_cut_note_ends_above_its_button() {
        let book = Settings::default();
        // Ink down to the last row of the page that the note has.
        let mut image = GrayImage::new(settings(&book, true).screen);
        image.pixels.fill(0);
        let note = Note::new(image, true);
        let end = top(&note, &book) + note.image.height as u16;
        let button = buttons(&note, &book)[0].area.y;
        assert!(end <= button, "text ends at {end}, button at {button}");
    }

    #[test]
    fn a_touch_on_a_narrow_screen_finds_the_button_where_it_is() {
        // The first column is from 24 to 260.
        let mut book = Settings::default();
        (book.screen.width, book.screen.height) = (788, 1576);
        let image = GrayImage::new(settings(&book, true).screen);
        let note = Note::new(image, true);
        assert!(hit(&note, &book, (30, 1450)));
        assert!(hit(&note, &book, (265, 1450)));
        assert!(!hit(&note, &book, (275, 1450)));
    }

    #[test]
    fn only_a_note_without_room_has_a_button() {
        let book = Settings::default();
        let hits = [false, true].map(|is_cut| {
            let image = GrayImage::new(settings(&book, is_cut).screen);
            hit(&Note::new(image, is_cut), &book, (200, 1330))
        });
        assert_eq!(hits, [false, true]);
    }
}
