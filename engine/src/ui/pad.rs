//! The number pad for going to a page: a white panel above the progress box.

use crate::layout::Area;
use crate::settings::Settings;
use crate::ui::{self, Align, Button, Canvas, Style, TITLE, WORDS, words};

/// The number that is typed.
const NUMBER: Style = Style {
    size: 52,
    weight: 600,
};
/// The look, in pixels. The number stands on a line. From the top of its place,
/// which is as large as a button, to its baseline.
const NUMBER_BASELINE: u16 = 62;
/// From the line under the number down to the range of the pages.
const BELOW_NUMBER: u16 = 62;
/// From the range down to the keys.
const BELOW_WORDS: u16 = 42;
/// From the top of the panel to the place of the number.
const ABOVE_NUMBER: u16 = 38;
/// The rows of keys.
const ROWS: u16 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pad {
    /// What is typed so far. 0 if that is nothing.
    number: usize,
    /// The number of pages in the book.
    pages: usize,
    /// "Go" was tapped with a number that is no page.
    is_refused: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Digit(usize),
    Delete,
    Go,
    Cancel,
}

impl Pad {
    pub fn new(pages: usize) -> Self {
        Pad {
            number: 0,
            pages,
            is_refused: false,
        }
    }

    /// Changes the number. Returns false if it stays the same, as with a digit
    /// more than the last page has.
    pub fn press(&mut self, key: Key) -> bool {
        let number = match key {
            Key::Digit(digit) => self.number * 10 + digit,
            Key::Delete => self.number / 10,
            Key::Go | Key::Cancel => self.number,
        };
        let digits = |number: usize| number.checked_ilog10();
        if number == self.number || digits(number) > digits(self.pages) {
            return false;
        }
        self.number = number;
        self.is_refused = false;
        true
    }

    /// The page to go to. If the number is none, the pad then says why.
    pub fn go(&mut self) -> Option<usize> {
        self.is_refused = !(1..=self.pages).contains(&self.number);
        (!self.is_refused).then_some(self.number)
    }

    fn line(&self, settings: &Settings) -> String {
        let &Pad { number, pages, .. } = self;
        match (self.is_refused, number) {
            (false, _) => format!("1 to {pages}"),
            (true, 0) => format!("Type a number first, from 1 to {pages}."),
            (true, _) => words::no_page(settings, number, pages),
        }
    }
}

pub fn draw(pad: &Pad, canvas: &mut Canvas) {
    let settings = canvas.settings;
    canvas.panel(top(&settings));
    canvas.buttons(&keys(&settings));
    let head = head(&settings);
    let title = head + ui::BUTTON_BASELINE;
    let side = ui::side(&settings);
    canvas.text("Go to page", TITLE, side, title, Align::Left);
    // No frame, so that it does not look like a button.
    let field = Button::new(&settings, 1, head, "", ()).area;
    let line = Area {
        y: field.y + field.height - ui::LINE,
        height: ui::LINE,
        ..field
    };
    canvas.image.fill(line, 0);
    if pad.number > 0 {
        let (middle, baseline) = (field.x + field.width / 2, field.y + NUMBER_BASELINE);
        let number = pad.number.to_string();
        canvas.text(&number, NUMBER, middle, baseline, Align::Middle);
    }
    let line = head + ui::BUTTON_HEIGHT + BELOW_NUMBER;
    canvas.text(&pad.line(&settings), WORDS, side, line, Align::Left);
}

pub fn hit(settings: &Settings, at: (i32, i32)) -> Option<Key> {
    ui::hit(&keys(settings), at)
}

/// The top of the panel.
pub fn top(settings: &Settings) -> u16 {
    head(settings) - ABOVE_NUMBER
}

/// The top of the row with the title, the number and "Cancel".
fn head(settings: &Settings) -> u16 {
    let highest_keys = ui::row(ui::bottom(settings), ROWS - 1);
    highest_keys - BELOW_WORDS - BELOW_NUMBER - ui::BUTTON_HEIGHT
}

fn keys(settings: &Settings) -> Vec<Button<Key>> {
    const DIGITS: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];
    let row = |number| ui::row(ui::bottom(settings), number);
    let key = |column, top, words, key| Button::new(settings, column, top, words, key);
    let digits = DIGITS.iter().enumerate().map(|(index, words)| {
        let place = index as u16;
        key(place % 3, row(3 - place / 3), words, Key::Digit(index + 1))
    });
    digits
        .chain([
            key(0, row(0), "Delete", Key::Delete),
            key(1, row(0), "0", Key::Digit(0)),
            key(2, row(0), "Go", Key::Go).main(),
            key(2, head(settings), "Cancel", Key::Cancel),
        ])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(pages: usize, digits: &[usize]) -> Pad {
        let mut pad = Pad::new(pages);
        for &digit in digits {
            pad.press(Key::Digit(digit));
        }
        pad
    }

    #[test]
    fn types_and_deletes_digits() {
        let mut pad = typed(4168, &[1, 0, 7]);
        assert_eq!(pad.number, 107);
        assert!(pad.press(Key::Delete) && pad.press(Key::Delete));
        assert_eq!(pad.number, 1);
        assert!(pad.press(Key::Delete) && !pad.press(Key::Delete));
        // No page number starts with 0.
        assert!(!pad.press(Key::Digit(0)));
        assert_eq!(pad.number, 0);
    }

    #[test]
    fn takes_no_more_digits_than_the_last_page_has() {
        assert_eq!(typed(456, &[9, 9, 9, 9]).number, 999);
        assert_eq!(typed(1000, &[9, 9, 9, 9, 9]).number, 9999);
        assert_eq!(typed(9, &[1, 0]).number, 1);
    }

    #[test]
    fn goes_only_to_pages_that_are_there_and_says_why() {
        for page in [&[1][..], &[4, 5, 6]] {
            assert!(typed(456, page).go().is_some());
        }
        let settings = Settings::default();
        let mut empty = typed(456, &[]);
        assert_eq!(empty.line(&settings), "1 to 456");
        assert_eq!(empty.go(), None);
        assert_eq!(empty.line(&settings), "Type a number first, from 1 to 456.");
        let mut large = typed(456, &[4, 5, 7]);
        assert_eq!(large.go(), None);
        assert_eq!(
            large.line(&settings),
            "There is no page 457. The last page is 456."
        );
        // Until the number changes.
        assert!(!large.press(Key::Digit(1)) && large.is_refused);
        large.press(Key::Delete);
        assert_eq!(large.line(&settings), "1 to 456");
    }

    #[test]
    fn a_touch_on_a_narrow_screen_finds_the_keys_where_they_are() {
        // The last column is from 528 to 764.
        let mut settings = Settings::default();
        (settings.screen.width, settings.screen.height) = (788, 1576);
        assert_eq!(hit(&settings, (770, 1450)), Some(Key::Go));
        assert_eq!(hit(&settings, (30, 1450)), Some(Key::Delete));
    }

    #[test]
    fn has_all_keys_and_large_ones() {
        let settings = Settings::default();
        let keys = keys(&settings);
        for digit in 0..10 {
            let is_there = |key: &&Button<Key>| {
                key.means == Key::Digit(digit) && key.words == digit.to_string()
            };
            assert_eq!(keys.iter().filter(is_there).count(), 1);
        }
        for key in &keys {
            let area = key.area;
            assert!(area.width >= 100 && area.height >= 88);
            assert!(area.y > top(&settings) && area.y + area.height < ui::bottom(&settings));
            let middle = (area.x + area.width / 2, area.y + area.height / 2);
            assert_eq!(
                hit(&settings, (middle.0.into(), middle.1.into())),
                Some(key.means)
            );
        }
    }
}
