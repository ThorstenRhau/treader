//! The keyboard for the words to search for: a white panel above the progress
//! box. It has only digits, small letters and a space, because a search passes
//! over case, accents and punctuation.

use crate::layout::Area;
use crate::search::LONGEST;
use crate::settings::Settings;
use crate::ui::{self, Align, Button, Canvas, Style, TITLE, WORDS};

/// The words that are typed.
const TYPED: Style = Style {
    size: 40,
    weight: 400,
};
/// The rows of digits and letters from the lowest one up, each with how far it is
/// shifted to the right, in halves of a key.
const CHARACTERS: [(&str, u16); 4] = [
    ("zxcvbnm", 3),
    ("asdfghjkl", 1),
    ("qwertyuiop", 0),
    ("1234567890", 0),
];
/// A row has room for this many keys.
const KEYS: u16 = 10;
/// The look, in pixels. The typed words stand on a line. From their baseline
/// down to it.
const BELOW_TYPED: u16 = 20;
/// From the title and "Cancel" down to the line.
const FIELD_HEIGHT: u16 = 84;
/// From the line down to the message.
const BELOW_LINE: u16 = 56;
/// From the message down to the keys.
const BELOW_WORDS: u16 = 38;
/// From the top of the panel to "Cancel".
const ABOVE_HEAD: u16 = 38;

const NOTHING_TYPED: &str = "Type a word first.";
const NO_MATCH: &str = "No match in this book.";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Keyboard {
    typed: String,
    /// Why there is nothing to show. Empty until a search fails, and after the
    /// words change.
    message: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A small letter or a digit.
    Character(char),
    Space,
    Delete,
    Search,
    Cancel,
}

impl Keyboard {
    /// Changes the words. Returns false if they stay the same, as with a space
    /// at their start or after another one.
    pub fn press(&mut self, key: Key) -> bool {
        let has_room = self.typed.len() < LONGEST;
        match key {
            Key::Character(character) if has_room => self.typed.push(character),
            Key::Space if has_room && self.typed.ends_with(char::is_alphanumeric) => {
                self.typed.push(' ');
            }
            Key::Delete if !self.typed.is_empty() => {
                self.typed.pop();
            }
            _ => return false,
        }
        self.message = "";
        true
    }

    /// The words to search for. If there are none, the keyboard then says so.
    pub fn words(&mut self) -> Option<&str> {
        if self.typed.is_empty() {
            self.message = NOTHING_TYPED;
        }
        Some(self.typed.as_str()).filter(|words| !words.is_empty())
    }

    /// Says that the book does not have the words.
    pub fn refuse(&mut self) {
        self.message = NO_MATCH;
    }
}

pub fn draw(keyboard: &Keyboard, canvas: &mut Canvas) {
    let settings = canvas.settings;
    canvas.panel(top(&settings));
    canvas.buttons(&keys(&settings));
    let side = ui::side(&settings);
    let title = head(&settings) + ui::BUTTON_BASELINE;
    canvas.text("Search", TITLE, side, title, Align::Left);
    let line = Area {
        x: side,
        y: line(&settings),
        width: settings.screen.width - 2 * side,
        height: ui::LINE,
    };
    canvas.image.fill(line, 0);
    if !keyboard.typed.is_empty() {
        let typed = ui::end(canvas.shaper, &keyboard.typed, TYPED, line.width);
        canvas.text(&typed, TYPED, side, line.y - BELOW_TYPED, Align::Left);
    }
    if !keyboard.message.is_empty() {
        let baseline = line.y + BELOW_LINE;
        canvas.text(keyboard.message, WORDS, side, baseline, Align::Left);
    }
}

pub fn hit(settings: &Settings, at: (i32, i32)) -> Option<Key> {
    ui::hit(&keys(settings), at)
}

/// The top of the panel.
pub fn top(settings: &Settings) -> u16 {
    head(settings) - ABOVE_HEAD
}

/// The top of the row with the title and "Cancel".
fn head(settings: &Settings) -> u16 {
    line(settings) - FIELD_HEIGHT - ui::BUTTON_HEIGHT
}

/// The line under the typed words.
fn line(settings: &Settings) -> u16 {
    ui::row(ui::bottom(settings), CHARACTERS.len() as u16) - BELOW_WORDS - BELOW_LINE
}

/// Between two keys with a letter or a digit.
fn key_gap(settings: &Settings) -> u16 {
    if ui::is_narrow(settings) { 8 } else { 12 }
}

fn keys(settings: &Settings) -> Vec<Button<Key>> {
    let row = |number| ui::row(ui::bottom(settings), number);
    let (side, gap) = (ui::side(settings), key_gap(settings));
    // Of ten keys, each with the gap after it.
    let room = settings.screen.width - 2 * side + gap;
    // Above the row of "Delete".
    let rows = CHARACTERS.iter().zip((1..).map(row));
    let characters = rows.flat_map(|(&(characters, shift), y)| {
        (0..)
            .zip(characters.char_indices())
            .map(move |(place, (at, character))| {
                let area = Area {
                    x: side + (2 * place + shift) * room / (2 * KEYS),
                    y,
                    width: room / KEYS - gap,
                    height: ui::BUTTON_HEIGHT,
                };
                Button {
                    means: Key::Character(character),
                    words: &characters[at..=at],
                    area,
                    is_main: false,
                }
            })
    });
    let button = |column, top, words, key| Button::new(settings, column, top, words, key);
    characters
        .chain([
            button(0, row(0), "Delete", Key::Delete),
            button(1, row(0), "Space", Key::Space),
            button(2, row(0), "Search", Key::Search).main(),
            button(2, head(settings), "Cancel", Key::Cancel),
        ])
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The key of a character of the words.
    pub fn key(character: char) -> Key {
        match character {
            ' ' => Key::Space,
            other => Key::Character(other),
        }
    }

    /// The middle of a key.
    pub fn place(settings: &Settings, key: Key) -> (i32, i32) {
        let keys = keys(settings);
        let area = keys.iter().find(|other| other.means == key).unwrap().area;
        let middle = (area.x + area.width / 2, area.y + area.height / 2);
        (middle.0.into(), middle.1.into())
    }

    pub fn typed(words: &str) -> Keyboard {
        let mut keyboard = Keyboard::default();
        for character in words.chars() {
            keyboard.press(key(character));
        }
        keyboard
    }

    /// The settings for the Clara, the Era Lite and the Q.
    fn screens() -> [Settings; 3] {
        [(1072, 1448), (1264, 1680), (788, 1576)].map(|(width, height)| {
            let mut settings = Settings::default();
            (settings.screen.width, settings.screen.height) = (width, height);
            settings
        })
    }

    #[test]
    fn types_and_deletes() {
        let mut keyboard = typed("the mil");
        assert_eq!(keyboard.words(), Some("the mil"));
        for left in ["the mi", "the m", "the ", "the"] {
            assert!(keyboard.press(Key::Delete));
            assert_eq!(keyboard.typed, left);
        }
        let mut empty = Keyboard::default();
        assert!(!empty.press(Key::Delete));
        assert!(!empty.press(Key::Search) && !empty.press(Key::Cancel));
    }

    #[test]
    fn takes_a_space_only_after_a_letter_or_a_digit() {
        let mut keyboard = Keyboard::default();
        assert!(!keyboard.press(Key::Space));
        for typed in ["a", "a 4"] {
            keyboard.press(key(typed.chars().last().unwrap()));
            assert!(keyboard.press(Key::Space) && !keyboard.press(Key::Space));
            assert_eq!(keyboard.typed, format!("{typed} "));
        }
    }

    #[test]
    fn takes_no_more_than_sixty_characters() {
        let mut keyboard = typed(&"m4".repeat(35));
        assert_eq!(keyboard.typed.len(), 60);
        assert!(!keyboard.press(Key::Character('a')) && !keyboard.press(Key::Space));
        assert!(keyboard.press(Key::Delete) && keyboard.press(Key::Space));
    }

    #[test]
    fn says_why_there_is_nothing_until_the_words_change() {
        let mut keyboard = Keyboard::default();
        assert_eq!(keyboard.words(), None);
        assert_eq!(keyboard.message, "Type a word first.");
        // A key that changes nothing leaves it.
        assert!(!keyboard.press(Key::Space));
        assert_eq!(keyboard.message, "Type a word first.");
        keyboard.press(Key::Character('a'));
        assert_eq!((keyboard.message, keyboard.words()), ("", Some("a")));
        keyboard.refuse();
        assert_eq!(keyboard.message, "No match in this book.");
        keyboard.press(Key::Character('b'));
        assert_eq!(keyboard.message, "");
    }

    #[test]
    fn has_all_letters_and_digits_on_keys_of_one_size_without_overlap() {
        for settings in screens() {
            let keys = keys(&settings);
            for character in ('a'..='z').chain('0'..='9') {
                let means = Key::Character(character);
                let same = keys.iter().filter(|key| key.means == means);
                let words: Vec<_> = same.map(|key| key.words).collect();
                assert_eq!(words, [character.to_string()]);
            }
            let characters = &keys[..36];
            let width = characters[0].area.width;
            assert!(characters.iter().all(|key| key.area.width == width));
            for (index, key) in keys.iter().enumerate() {
                let middle = place(&settings, key.means);
                assert_eq!(hit(&settings, middle), Some(key.means));
                let end = key.area.y + key.area.height;
                assert!(key.area.y > top(&settings) && end < ui::bottom(&settings));
                for other in &keys[index + 1..] {
                    let is_beside = other.area.x >= key.area.x + key.area.width
                        || key.area.x >= other.area.x + other.area.width;
                    let is_below = other.area.y >= end;
                    let is_above = key.area.y >= other.area.y + other.area.height;
                    assert!(is_beside || is_below || is_above);
                }
            }
        }
    }

    #[test]
    fn the_keys_are_where_they_are_on_wide_and_narrow_screens() {
        let [clara, _, narrow] = screens();
        // The first and the last key of each row, from side to side.
        let ends = |settings: &Settings, first, last| {
            let keys = keys(settings);
            let area = |letter| {
                let mut keys = keys.iter();
                keys.find(|key| key.means == Key::Character(letter))
                    .unwrap()
                    .area
            };
            let last = area(last);
            (area(first).x, last.x + last.width)
        };
        for settings in screens() {
            // Each digit is right above a letter of the first row.
            for (digit, letter) in "1234567890".chars().zip("qwertyuiop".chars()) {
                let [digit, letter] = [digit, letter].map(|c| place(&settings, key(c)));
                assert_eq!((digit.0, digit.1 + 108), letter);
            }
        }
        // The first row of letters stays where it was without digits.
        assert_eq!(place(&clara, key('q')).1, 1016);
        assert_eq!(ends(&clara, 'q', 'p'), (48, 1023));
        assert_eq!(ends(&clara, 'a', 'l'), (97, 973));
        assert_eq!(ends(&clara, 'z', 'm'), (196, 875));
        assert_eq!(ends(&narrow, 'q', 'p'), (24, 763));
        assert_eq!(ends(&narrow, 'a', 'l'), (61, 725));
        assert_eq!(ends(&narrow, 'z', 'm'), (136, 651));
    }

    #[test]
    fn a_touch_on_a_key_means_it_and_one_beside_a_row_nothing() {
        let [clara, _, narrow] = screens();
        let tap = |settings: &Settings, x, y| hit(settings, (x, y));
        // "q" ends at 134 and "w" starts at 146. Between them it is the nearest
        // that is in reach, the left one if both are.
        let row = [134, 143, 144, 146].map(|x| tap(&clara, x, 1010));
        let [q, w] = ['q', 'w'].map(|letter| Some(Key::Character(letter)));
        assert_eq!(row, [q, q, w, w]);
        // On a narrow screen "w" starts at 98, within reach of "q" too.
        let row = [90, 97, 98].map(|x| tap(&narrow, x, 1140));
        assert_eq!(row, [q, q, w]);
        // The same in the row of digits, and from there down to the letters.
        let [one, two] = ['1', '2'].map(|digit| Some(Key::Character(digit)));
        let row = [134, 143, 144, 146].map(|x| tap(&clara, x, 908));
        assert_eq!(row, [one, one, two, two]);
        let row = [90, 97, 98].map(|x| tap(&narrow, x, 1036));
        assert_eq!(row, [one, one, two]);
        let column = [951, 961, 962, 972].map(|y| tap(&clara, 90, y));
        assert_eq!(column, [one, one, q, q]);
        // Beside the letters of the lowest row, and between two buttons.
        assert_eq!(tap(&clara, 100, 1230), None);
        assert_eq!(tap(&clara, 1000, 1230), None);
        assert_eq!(tap(&clara, 368, 1340), None);
    }
}
