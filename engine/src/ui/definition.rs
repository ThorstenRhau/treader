//! The definition of a word over the lower part of its page, in the look of a
//! note. A definition that has no room in the highest panel is shown in parts.

use crate::Error;
use crate::blocks::Section;
use crate::draw::GrayImage;
use crate::layout::Layout;
use crate::reader::Turn;
use crate::settings::Settings;
use crate::ui::note::{self, Note};
use crate::ui::{self, Align, Canvas, Style};

/// Each line of a definition is a paragraph. A gap tells them apart, and after
/// a gap no line has an indent. Half a line is the least gap that stays at the
/// widest line spacing, and the panel has little room.
const CSS: &str = "p { margin: 0.5em 0 }";
/// Which part is shown, such as "2 / 5", in the middle below the text.
const COUNTER: Style = Style {
    size: 30,
    weight: 400,
};
/// The look, in pixels. What the counter takes from the text of each part.
const COUNTER_ROOM: u16 = 48;
/// From the baseline of the counter to the end of the panel.
const BELOW_COUNTER: u16 = 30;

/// A definition with the part of it that is shown.
pub struct Definition {
    /// The whole text. Its pages are the parts.
    layout: Layout,
    /// The number of the shown part, from 0.
    part: usize,
    text: Note,
}

impl Definition {
    /// `image` shows the page `part` of the layout, which was made with the
    /// [`settings`] for this.
    pub fn new(layout: Layout, part: usize, image: GrayImage) -> Self {
        let text = Note::new(image, false);
        Definition { layout, part, text }
    }

    pub fn parts(&self) -> usize {
        self.layout.page_count()
    }

    /// The number of the part before or after the shown one, if there is one.
    pub fn beside(&self, turn: Turn) -> Option<usize> {
        match turn {
            Turn::Next => Some(self.part + 1).filter(|&part| part < self.parts()),
            Turn::Previous => self.part.checked_sub(1),
        }
    }

    /// The text, to draw another part of it.
    pub fn into_layout(self) -> Layout {
        self.layout
    }
}

/// Reads the text of a definition: what stands in the body of an XHTML file.
pub fn read(body: &str) -> Result<Section, Error> {
    Section::from_body(CSS, body)
}

/// The settings for a definition: those of a note, but always with a ragged
/// right edge, because its lines are short and full of abbreviations. With
/// parts, the counter takes a little of the height.
pub fn settings(book: &Settings, is_paged: bool) -> Settings {
    let mut settings = note::settings(book, false);
    if is_paged {
        settings.screen.height -= COUNTER_ROOM;
    }
    settings.justify = false;
    settings
}

/// The top of the panel. All parts are as high as the highest panel, so that it
/// stays in place.
fn top(definition: &Definition, settings: &Settings) -> u16 {
    match definition.parts() {
        0 | 1 => note::top(&definition.text, settings),
        _ => note::highest(settings),
    }
}

/// Whether a touch is on the panel, and not on the page above it.
pub fn hit(definition: &Definition, settings: &Settings, at: (i32, i32)) -> bool {
    at.1 >= top(definition, settings).into()
}

pub fn draw(definition: &Definition, canvas: &mut Canvas) {
    let (part, parts) = (definition.part, definition.parts());
    let settings = canvas.settings;
    note::draw_from(&definition.text, top(definition, &settings), canvas);
    if parts < 2 {
        return;
    }
    let counter = format!("{} / {parts}", part + 1);
    let baseline = ui::bottom(&settings) - BELOW_COUNTER;
    let middle = settings.screen.width / 2;
    canvas.text(&counter, COUNTER, middle, baseline, Align::Middle);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::reader::{Place, Reader};
    use crate::test_epub::TestEpub;

    /// A made-up definition with so many senses, as a device hands it over.
    pub fn body(senses: usize) -> String {
        let sense = |number| {
            format!(
                "<p><b>{number}.</b> A low wall that is built across a river to hold \
                 the water back, so that a mill below it has a steady stream.</p>\
                 <p><i>The miller mended the weir before the rain came.</i></p>"
            )
        };
        let senses: String = (1..=senses).map(sense).collect();
        format!("<p><b>weir</b></p><p><i>noun</i>, from an old word for a dam</p>{senses}")
    }

    /// A book with one page of text, shown on a screen.
    pub fn reader(settings: Settings) -> (TestEpub, Reader) {
        let text = "<p>The river ran slowly past the old mill, and nobody in the
            village could remember a summer that had been so quiet.</p>";
        let file = format!("<html><body>{}</body></html>", text.repeat(12));
        let epub = TestEpub::files(&[&file]);
        let mut reader = Reader::open(&epub.path, Place::default(), settings).unwrap();
        reader.draw();
        (epub, reader)
    }

    /// A part of that definition, laid out and drawn as for a touch.
    pub fn definition(reader: &mut Reader, senses: usize, part: usize) -> Definition {
        let first = reader.define(read(&body(senses)).unwrap());
        match part {
            0 => first,
            _ => reader.draw_definition(first.into_layout(), part),
        }
    }

    /// A book in this look, without the progress box, which follows the pages of
    /// the book.
    fn book(size: u16, line_spacing: u16) -> Settings {
        Settings {
            size,
            line_spacing,
            strip: 0,
            ..Settings::default()
        }
    }

    /// The rows of the screen from the top of the panel on, with this text in
    /// it.
    fn panel(book: Settings, body: &str) -> Vec<u8> {
        let (_epub, mut reader) = reader(book);
        let definition = reader.define(read(body).unwrap());
        rows(&mut reader, &definition)
    }

    /// The same for a definition that is drawn already.
    fn rows(reader: &mut Reader, definition: &Definition) -> Vec<u8> {
        let image = reader.draw_over_page(|canvas| draw(definition, canvas));
        let mut rows = image.pixels.chunks(image.width);
        let top = rows.position(|row| row.iter().all(|&pixel| pixel == 0));
        image.pixels[top.unwrap() * image.width..].to_vec()
    }

    /// The rows of the counter in a panel of the widest screen, and how many
    /// white rows part it from the text above.
    fn counter(panel: &[u8]) -> (&[u8], usize) {
        let has_ink = |row: &[u8]| row.iter().any(|&pixel| pixel < 255);
        let rows: Vec<bool> = panel.chunks(1072).map(has_ink).collect();
        // From the end of the screen up: white, the counter, white, the text.
        let mut runs = rows.chunk_by(|a, b| a == b).rev();
        let (below, counter, gap) = (runs.next(), runs.next(), runs.next());
        let (below, counter, gap) = (below.unwrap(), counter.unwrap(), gap.unwrap());
        assert!(!below[0] && counter[0] && !gap[0]);
        let end = panel.len() - below.len() * 1072;
        (&panel[end - counter.len() * 1072..end], gap.len())
    }

    #[test]
    fn the_indent_and_the_straight_edge_of_the_book_do_not_reach_a_definition() {
        for line_spacing in [90, 125, 170] {
            let plain = Settings {
                indent: 0,
                justify: false,
                ..book(38, line_spacing)
            };
            let usual = panel(plain, &body(3));
            let indented = Settings {
                indent: 120,
                ..plain
            };
            let straight = Settings {
                justify: true,
                ..plain
            };
            assert!(panel(indented, &body(3)) == usual, "{line_spacing}");
            assert!(panel(straight, &body(3)) == usual, "{line_spacing}");
        }
    }

    #[test]
    fn a_gap_parts_the_lines_in_every_look() {
        // The smallest and the largest text and line spacing of the panels.
        for size in [25, 38, 71] {
            for line_spacing in [90, 125, 170] {
                let book = book(size, line_spacing);
                let apart = panel(book, "<p>one</p><p>two</p>");
                let together = panel(book, "<p>one<br/>two</p>");
                assert!(apart.len() > together.len(), "{size} {line_spacing}");
            }
        }
    }

    #[test]
    fn the_counter_stands_clear_below_a_part_that_is_full() {
        let line = "The miller mended the weir before the rain came. ";
        let rows = panel(book(38, 125), &format!("<p>{}</p>", line.repeat(300)));
        let (counter, gap) = counter(&rows);
        assert!(counter.len() <= 30 * 1072, "{}", counter.len() / 1072);
        assert!(gap >= 12, "{gap}");
    }

    #[test]
    fn a_touch_is_on_the_panel_from_its_line_down() {
        let book = book(38, 125);
        let (_epub, mut reader) = reader(book);
        for senses in [1, 30] {
            let shown = definition(&mut reader, senses, 0);
            let height = rows(&mut reader, &shown).len() / 1072;
            let top = i32::from(book.screen.height) - height as i32;
            assert!(hit(&shown, &book, (0, top)), "{senses}");
            assert!(!hit(&shown, &book, (0, top - 1)), "{senses}");
        }
    }

    #[test]
    fn two_parts_are_enough_for_the_counter_and_the_highest_panel() {
        for size in [25, 38, 71] {
            let book = book(size, 125);
            let (_epub, mut reader) = reader(book);
            let highest = usize::from(book.screen.height - note::highest(&book)) * 1072;
            // The shortest definition that has no room in one panel.
            let mut parts = |senses| definition(&mut reader, senses, 0).parts();
            let senses = (1..).find(|&senses| parts(senses) > 1).unwrap();
            assert_eq!(parts(senses), 2, "{size}");

            let first = definition(&mut reader, senses, 0);
            let first = rows(&mut reader, &first);
            let second = definition(&mut reader, senses, 1);
            let second = rows(&mut reader, &second);
            assert_eq!((first.len(), second.len()), (highest, highest), "{size}");
            let ((one, gap), (two, _)) = (counter(&first), counter(&second));
            assert!(one.len() <= 30 * 1072 && two.len() <= 30 * 1072, "{size}");
            assert!(gap >= 12, "{size}: {gap}");
            assert!(one != two, "{size}: each names its part");

            // One sense less has room in one panel, which is as high as its
            // text.
            let one_part = definition(&mut reader, senses - 1, 0);
            assert_eq!(one_part.parts(), 1, "{size}");
            assert!(rows(&mut reader, &one_part).len() < highest, "{size}");
        }
    }
}
