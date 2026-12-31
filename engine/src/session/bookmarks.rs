//! The bookmarks of the open book. A tap in the top right corner of a page sets
//! one there, or removes those that the page has.

use std::io;

use super::{Answer, Session};
use crate::places::{self, Bookmark};

impl Session {
    /// Whether the shown page has a bookmark.
    pub(super) fn is_marked(&self) -> bool {
        let mut bookmarks = self.bookmarks.iter();
        bookmarks.any(|bookmark| self.reader.shows(bookmark.place))
    }

    /// Removes the bookmarks of the shown page, or sets one if it has none.
    pub(super) fn toggle_bookmark(&mut self) -> Answer {
        let count = self.bookmarks.len();
        let reader = &self.reader;
        self.bookmarks
            .retain(|bookmark| !reader.shows(bookmark.place));
        if self.bookmarks.len() == count {
            let place = reader.place();
            let words = reader.words_from(place.position);
            let at = self.bookmarks.partition_point(|other| other.place < place);
            self.bookmarks.insert(at, Bookmark { place, words });
        }
        self.has_unwritten_bookmarks = true;
        // After an error, `save` tries again and reports it.
        let _ = self.write_bookmarks();
        Answer::Page
    }

    pub(super) fn write_bookmarks(&mut self) -> io::Result<()> {
        if self.has_unwritten_bookmarks {
            places::write_bookmarks(&self.bookmarks_file, &self.book, &self.bookmarks)?;
            self.has_unwritten_bookmarks = false;
        }
        Ok(())
    }

    /// Those in a file that the book still has, which come first.
    pub(super) fn listed_bookmarks(&self) -> &[Bookmark] {
        let files = self.reader.item_count();
        let end = self
            .bookmarks
            .partition_point(|bookmark| bookmark.place.item < files);
        &self.bookmarks[..end]
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::tests::{BACK, CONTENTS, NEXT, OUTSIDE, PREVIOUS, Test, linked, open, text};
    use super::*;
    use crate::light::Light;
    use crate::reader::Place;
    use crate::settings::{Margins, Settings};

    const CORNER: (i32, i32) = (1000, 60);
    /// The tabs of the two lists, and the buttons at their foot.
    const CONTENTS_TAB: (i32, i32) = (120, 48);
    const BOOKMARKS_TAB: (i32, i32) = (360, 48);
    const PREVIOUS_SCREEN: (i32, i32) = (92, 1340);
    const NEXT_SCREEN: (i32, i32) = (321, 1340);
    const CLOSE: (i32, i32) = (870, 1340);

    fn tap(session: &mut Session, at: (i32, i32)) -> Answer {
        session.touch(at, at).unwrap()
    }

    fn row(number: i32) -> (i32, i32) {
        (500, 150 + number * 88)
    }

    /// Whether the sign is on the screen. The pixel is right of the text also
    /// in the narrowest margins.
    fn has_sign(session: &mut Session) -> bool {
        session.page()[5 * 1072 + 1062] == 0
    }

    fn file(test: &Test) -> PathBuf {
        test.choices().with_file_name("bookmarks")
    }

    fn lines(test: &Test) -> Vec<String> {
        let text = std::fs::read_to_string(file(test)).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    fn places(session: &Session) -> Vec<Place> {
        session.bookmarks.iter().map(|mark| mark.place).collect()
    }

    /// Sets a bookmark on each of these pages, counted from 1.
    fn mark(session: &mut Session, pages: &[usize]) {
        session.work(&mut || false);
        for &page in pages {
            session.go_to_page(page);
            assert_eq!(session.status().page, page);
            assert_eq!(tap(session, CORNER), Answer::Page);
        }
    }

    /// Two files with a chapter each.
    fn two_chapters() -> [String; 2] {
        ["One", "Two"].map(|title| {
            let heading = format!("<body><h1>{title}</h1>");
            text(100).replace("<body>", &heading)
        })
    }

    #[test]
    fn a_slide_from_the_corner_is_for_the_light() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        let slid = (CORNER.0, CORNER.1 + 200);
        assert_eq!(session.light(CORNER, slid), Some(Light::Warmth));
        assert_eq!(session.touch(CORNER, slid).unwrap(), Answer::Nothing);
        // As far as a swipe is no slide yet, but no tap either.
        let short = (CORNER.0, CORNER.1 + 100);
        assert_eq!(session.light(CORNER, short), None);
        assert_eq!(session.touch(CORNER, short).unwrap(), Answer::Nothing);
        assert!(places(&session).is_empty());
        // Less far is the tap of the bookmark.
        let slipped = (CORNER.0, CORNER.1 + 99);
        assert_eq!(session.light(CORNER, slipped), None);
        assert_eq!(session.touch(CORNER, slipped).unwrap(), Answer::Page);
        assert_eq!(places(&session).len(), 1);
    }

    #[test]
    fn a_tap_in_the_corner_sets_and_removes_a_bookmark() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        session.swipe(NEXT);
        let page = session.page().to_vec();
        assert!(!file(&test).exists(), "a turn writes nothing");

        assert_eq!(tap(&mut session, CORNER), Answer::Page);
        assert!(has_sign(&mut session));
        // Only the corner has changed.
        let differs =
            |(at, (a, b)): (usize, (&u8, &u8))| (a != b).then_some((at % 1072, at / 1072));
        let marked = session.page().to_vec();
        let changed: Vec<_> = marked
            .iter()
            .zip(&page)
            .enumerate()
            .filter_map(differs)
            .collect();
        assert!(!changed.is_empty());
        assert!(changed.iter().all(|&(x, y)| x >= 1072 - 32 && y < 32));
        let [line] = &lines(&test)[..] else {
            panic!("not one line");
        };
        assert!(line.contains(".epub\t"), "{line}");

        assert_eq!(tap(&mut session, CORNER), Answer::Page);
        assert!(session.page() == page);
        assert!(lines(&test).is_empty());
    }

    #[test]
    fn a_bookmark_after_a_jump_is_at_the_start_of_its_page() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        let target = Place::new(0, 1000);
        session.go_to(target);
        let start = session.reader.place();
        assert!(start < target, "it is inside of a page");
        assert_eq!(tap(&mut session, CORNER), Answer::Page);
        assert_eq!(places(&session), [start]);
    }

    #[test]
    fn a_bookmark_is_no_turn_of_a_page() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        for _ in 0..5 {
            assert_eq!(session.swipe(NEXT), Answer::Page);
        }
        for _ in 0..7 {
            assert_eq!(tap(&mut session, CORNER), Answer::Page);
        }
        assert_eq!(session.swipe(NEXT), Answer::Flash);
    }

    #[test]
    fn the_sign_stays_with_its_page() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        session.swipe(NEXT);
        tap(&mut session, CORNER);
        let marked = session.page().to_vec();
        for way in [NEXT, PREVIOUS] {
            session.prepare_page();
            session.swipe(way);
            assert!(!has_sign(&mut session));
            session.prepare_page();
            session.swipe(if way == NEXT { PREVIOUS } else { NEXT });
            assert!(session.page() == marked);
        }
        session.save().unwrap();
        assert!(open(&test).page() == marked);
    }

    #[test]
    fn a_bookmark_is_on_the_page_with_its_place_in_another_look() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        mark(&mut session, &[5]);
        let place = session.reader.place();
        for settings in [
            Settings {
                size: 56,
                ..Settings::default()
            },
            Settings {
                margins: Margins::around(80),
                ..Settings::default()
            },
        ] {
            session.change(settings, None);
            session.work(&mut || false);
            let page = session.page_of(place).unwrap();
            for other in 1..=session.status().pages {
                session.go_to_page(other);
                assert_eq!(has_sign(&mut session), other == page, "{other}");
            }
        }
        session.go_to(place);
        assert_eq!(tap(&mut session, CORNER), Answer::Page);
        assert!(!has_sign(&mut session) && lines(&test).is_empty());
    }

    #[test]
    fn a_bookmark_opened_in_another_look_stays_on_the_page_in_more_looks() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        mark(&mut session, &[9]);
        let place = session.reader.place();
        let resized = |size| Settings {
            size,
            ..Settings::default()
        };
        let mut in_the_middle = 0;
        for size in [30, 35, 44, 50] {
            session.go_to_page(1);
            session.change(resized(size), None);
            tap(&mut session, OUTSIDE);
            tap(&mut session, CONTENTS);
            assert_eq!(tap(&mut session, row(0)), Answer::Flash);
            in_the_middle += usize::from(session.reader.place() < place);
            for step in [2, 4, 7, 9] {
                session.change(resized(size + step), None);
                assert!(has_sign(&mut session), "{size} and {step}");
            }
            session.work(&mut || false);
        }
        assert!(in_the_middle >= 3, "{in_the_middle}");
    }

    #[test]
    fn two_bookmarks_on_one_page_are_removed_together() {
        let test = Test::new(&[&text(200)]);
        let large = Settings {
            size: 70,
            ..Settings::default()
        };
        let mut session = test.open_as_is(large).unwrap();
        mark(&mut session, &[1, 2, 30]);
        session.change(Settings { size: 24, ..large }, None);
        session.go_to(Place::new(0, 0));
        assert!(has_sign(&mut session));
        tap(&mut session, CORNER);
        assert!(!has_sign(&mut session));
        assert_eq!(lines(&test).len(), 1);
    }

    #[test]
    fn bookmarks_are_in_the_order_of_the_book() {
        let test = Test::new(&[&text(60), &text(60)]);
        let mut session = open(&test);
        session.work(&mut || false);
        let last = session.status().pages;
        mark(&mut session, &[last, 2, 4]);
        let found = places(&session);
        assert!(found.is_sorted() && found.len() == 3);
        let positions = |lines: Vec<String>| -> Vec<String> {
            let first_two = |line: &String| line.split(' ').take(2).collect::<Vec<_>>().join(" ");
            lines.iter().map(first_two).collect()
        };
        let expected: Vec<_> = found
            .iter()
            .map(|place| format!("{} {}", place.item, place.position))
            .collect();
        assert_eq!(positions(lines(&test)), expected);
        assert_eq!(places(&open(&test)), found);
    }

    #[test]
    fn keeps_the_first_words_of_the_page() {
        let body = "<html><body><h1>One</h1><p>The&#160;river<br/>ran slowly.</p></body></html>";
        let test = Test::new(&[body]);
        let mut session = open(&test);
        tap(&mut session, CORNER);
        let book = session.book.clone();
        let line = format!("0 0 0 {book}\tOne The river ran slowly.");
        assert_eq!(lines(&test), [line]);
    }

    #[test]
    fn keeps_the_lines_of_other_books_and_passes_over_strange_ones() {
        let test = Test::new(&[&text(9)]);
        let book = open(&test).book.clone();
        let others = "3 5 0 /books/other.epub\tOther words\ndamaged\n\n";
        // A file that the book no longer has, and a line without its words.
        let mine = format!("7 0 0 {book}\tGone\n1 x 0 {book}\tBad\n0 5 0 {book}\n");
        std::fs::write(file(&test), format!("{others}{mine}")).unwrap();
        let mut session = open(&test);
        assert!(!has_sign(&mut session));
        assert!(session.listed_bookmarks().is_empty());
        tap(&mut session, CORNER);
        assert_eq!(session.listed_bookmarks().len(), 1);
        tap(&mut session, CORNER);
        let kept = lines(&test);
        assert!(kept.contains(&"3 5 0 /books/other.epub\tOther words".into()));
        assert!(kept.contains(&format!("7 0 0 {book}\tGone")));
        assert!(kept.contains(&"damaged".into()));
        assert_eq!(kept.len(), 6);
    }

    #[test]
    fn a_bookmark_that_cannot_be_written_is_written_later() {
        let test = Test::new(&[&text(9)]);
        let mut session = open(&test);
        // A folder is where the file should be.
        std::fs::create_dir(file(&test)).unwrap();
        assert_eq!(tap(&mut session, CORNER), Answer::Page);
        assert!(has_sign(&mut session));
        assert!(session.save().is_err());
        std::fs::remove_dir(file(&test)).unwrap();
        session.save().unwrap();
        assert_eq!(lines(&test).len(), 1);
    }

    #[test]
    fn a_tap_beside_the_corner_and_a_swipe_from_it_do_as_before() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        for at in [(941, 60), (1000, 130)] {
            assert_eq!(tap(&mut session, at), Answer::Page);
            assert!(session.panel.is_some());
            assert_eq!(tap(&mut session, OUTSIDE), Answer::Flash);
        }
        assert!(session.bookmarks.is_empty());
        assert_eq!(session.touch(CORNER, (600, 70)).unwrap(), Answer::Page);
        assert!(session.status().page == 2 && session.bookmarks.is_empty());
        for at in [(942, 129), (1071, 0)] {
            tap(&mut session, at);
            assert!(session.panel.is_none() && has_sign(&mut session));
            tap(&mut session, at);
        }
    }

    #[test]
    fn a_link_in_the_corner_loses_to_it() {
        let link = linked("1").replace("<p>", "<p style='text-align: right'>");
        let test = Test::new(&[&link, &text(1)]);
        let mut session = open(&test);
        let at = (1035, 40);
        assert!(session.link_at(1035, 40).is_some());
        assert_eq!(tap(&mut session, at), Answer::Page);
        assert!(session.item() == 0 && has_sign(&mut session));
    }

    #[test]
    fn no_tap_in_the_corner_acts_while_a_panel_is_open() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        session.work(&mut || false);
        // The menu closes, and so does the number pad.
        for button in [None, Some((536, 1330))] {
            tap(&mut session, OUTSIDE);
            button.map(|button| tap(&mut session, button));
            assert_eq!(tap(&mut session, CORNER), Answer::Flash);
        }
        // A list stays.
        tap(&mut session, OUTSIDE);
        tap(&mut session, CONTENTS);
        assert_eq!(tap(&mut session, CORNER), Answer::Nothing);
        assert!(session.bookmarks.is_empty() && !file(&test).exists());
    }

    #[test]
    fn a_book_without_contents_has_the_bookmarks_in_their_place() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        session.work(&mut || false);
        tap(&mut session, OUTSIDE);
        let page = session.page().to_vec();
        assert_eq!(tap(&mut session, CONTENTS), Answer::Page);
        assert!(session.page() != page);
        // The list is empty, and has no way to contents.
        assert_eq!(tap(&mut session, row(0)), Answer::Nothing);
        assert_eq!(tap(&mut session, CONTENTS_TAB), Answer::Nothing);
        assert_eq!(tap(&mut session, BOOKMARKS_TAB), Answer::Nothing);
        assert_eq!(session.swipe(NEXT), Answer::Nothing);
        assert_eq!(tap(&mut session, CLOSE), Answer::Flash);
        assert!(session.panel.is_none() && session.status().page == 1);
    }

    #[test]
    fn a_tap_on_a_bookmark_goes_there_and_back_leads_back() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        mark(&mut session, &[5, 9]);
        session.go_to_page(2);
        let page = session.page().to_vec();
        tap(&mut session, OUTSIDE);
        tap(&mut session, CONTENTS);
        assert_eq!(tap(&mut session, row(1)), Answer::Flash);
        assert_eq!(session.status().page, 9);
        assert!(has_sign(&mut session));
        tap(&mut session, OUTSIDE);
        assert_eq!(tap(&mut session, BACK), Answer::Flash);
        assert!(session.page() == page);
    }

    #[test]
    fn the_list_has_as_many_screens_as_it_needs() {
        let test = Test::new(&two_chapters().each_ref().map(String::as_str));
        let mut session = open(&test);
        let pages: Vec<usize> = (1..=15).collect();
        mark(&mut session, &pages);
        session.go_to_page(1);
        tap(&mut session, OUTSIDE);
        tap(&mut session, CONTENTS);
        assert_eq!(tap(&mut session, BOOKMARKS_TAB), Answer::Page);
        let first = session.page().to_vec();
        assert_eq!(session.swipe(PREVIOUS), Answer::Nothing);
        assert_eq!(session.swipe(NEXT), Answer::Page);
        assert!(session.page() != first);
        assert_eq!(session.swipe(NEXT), Answer::Nothing);
        assert_eq!(tap(&mut session, PREVIOUS_SCREEN), Answer::Page);
        assert!(session.page() == first);
        assert_eq!(tap(&mut session, NEXT_SCREEN), Answer::Page);
        // The second row of the second screen is the last one.
        assert_eq!(tap(&mut session, row(2)), Answer::Nothing);
        assert_eq!(tap(&mut session, row(1)), Answer::Flash);
        assert_eq!(session.status().page, 15);
    }

    #[test]
    fn the_contents_and_the_bookmarks_lead_to_each_other() {
        let test = Test::new(&two_chapters().each_ref().map(String::as_str));
        let mut session = open(&test);
        session.work(&mut || false);
        let page = session.page().to_vec();
        tap(&mut session, OUTSIDE);
        tap(&mut session, CONTENTS);
        let contents = session.page().to_vec();
        assert_eq!(tap(&mut session, BOOKMARKS_TAB), Answer::Page);
        assert!(session.page() != contents);
        assert_eq!(tap(&mut session, CONTENTS_TAB), Answer::Page);
        assert!(session.page() == contents);
        tap(&mut session, BOOKMARKS_TAB);
        assert_eq!(tap(&mut session, CLOSE), Answer::Flash);
        assert!(session.page() == page);
    }

    /// The line breaks at the end of a paragraph can leave a blank page, which
    /// has the same place as the page after it.
    #[test]
    fn a_blank_page_shows_its_own_bookmark() {
        let breaks = "<br/>".repeat(40);
        let heading = "<h2 style='page-break-before: always'>Two</h2>";
        let body = format!("<html><body><p>one{breaks}</p>{heading}</body></html>");
        let test = Test::new(&[&body]);
        let mut session = open(&test);
        mark(&mut session, &[2]);
        assert!(has_sign(&mut session));
        // The next page is at the same place.
        let blank = session.reader.place();
        session.go_to_page(3);
        assert!(session.reader.place() == blank && has_sign(&mut session));
        session.go_to_page(2);
        tap(&mut session, CORNER);
        assert!(!has_sign(&mut session) && lines(&test).is_empty());
    }

    /// A page of pictures has no words of its own.
    #[test]
    fn a_page_without_words_can_be_listed() {
        let test = Test::new(&["<html><body><img src='p'/></body></html>"]);
        let mut session = open(&test);
        session.work(&mut || false);
        tap(&mut session, CORNER);
        tap(&mut session, OUTSIDE);
        tap(&mut session, CONTENTS);
        session.page();
        assert_eq!(tap(&mut session, row(0)), Answer::Flash);
    }
}
