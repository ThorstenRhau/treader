//! The words that are shorter on a narrow screen, where the usual ones have no
//! room. The user accepted those of notes, messages and lists on 2026-12-29,
//! after reading on the Q, and chose most of the others from mock-ups on
//! 2026-12-30.

use crate::settings::Settings;
use crate::ui::{Label, is_narrow};

/// The page and the number of pages in the menu, with the words below them.
/// With up to four digits they have room on a narrow screen in one line.
pub(super) fn page_of(settings: &Settings, page: usize, pages: usize) -> [String; 2] {
    match is_narrow(settings) && pages >= 10_000 {
        true => [page.to_string(), format!("of {pages}")],
        false => [format!("{page} of {pages}"), "page".into()],
    }
}

/// Below the percent.
pub(super) fn of_the_book(settings: &Settings) -> &'static str {
    match is_narrow(settings) {
        true => "of book",
        false => "of the book",
    }
}

/// The choices of the menu that open the bookmarks and the number pad, and that
/// close the book.
pub(super) fn bookmarks(settings: &Settings) -> &'static str {
    match is_narrow(settings) {
        true => "Marks",
        false => "Bookmarks",
    }
}

pub(super) fn go_to_page(settings: &Settings) -> &'static str {
    match is_narrow(settings) {
        true => "Go to",
        false => "Go to page",
    }
}

pub(super) fn close_book(settings: &Settings) -> &'static str {
    match is_narrow(settings) {
        true => "Close",
        false => "Close book",
    }
}

pub(super) fn line_spacing(settings: &Settings) -> &'static str {
    match is_narrow(settings) {
        true => "Spacing",
        false => "Line spacing",
    }
}

pub(super) const HYPHENATION: Label = Label::new("Hyphenation", 220);
pub(super) const HYPHENS: Label = Label::new("Hyphens", 150);

/// Beside the check box for hyphenation.
pub(super) fn hyphenation(settings: &Settings) -> &'static Label {
    match is_narrow(settings) {
        true => &HYPHENS,
        false => &HYPHENATION,
    }
}

pub(super) fn go_to_note(settings: &Settings) -> &'static str {
    match is_narrow(settings) {
        true => "Go to note",
        false => "Go to the note",
    }
}

pub(super) fn no_page(settings: &Settings, number: usize, pages: usize) -> String {
    match is_narrow(settings) {
        true => format!("No page {number}. The last is {pages}."),
        false => format!("There is no page {number}. The last page is {pages}."),
    }
}

/// Why something does not work in a book whose count crashed.
pub(super) fn not_counted(settings: &Settings) -> &'static str {
    match is_narrow(settings) {
        true => "The pages are not counted.",
        false => "Not possible: the pages are not counted.",
    }
}

/// What a list without bookmarks says, one row of the list each.
pub(super) fn no_bookmarks(settings: &Settings) -> &'static [&'static str] {
    match is_narrow(settings) {
        true => &[
            "No bookmarks yet.",
            "Tap the top right corner",
            "of a page to set one.",
        ],
        false => &[
            "No bookmarks yet.",
            "Tap the top right corner of a page to set one.",
        ],
    }
}
