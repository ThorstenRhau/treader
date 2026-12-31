//! The search in the open book: from the keyboard to the list of the matches,
//! and from there to each match on its page, with a bar for the next one.

use super::panels::Panel;
use super::{Answer, Session};
use crate::reader::Reader;
use crate::search::Found;
use crate::ui::found::{self, Bar, Choice};
use crate::ui::keyboard::{self, Key, Keyboard};
use crate::ui::list::{self, List};

/// The matches of the last search. They are kept until the next one or until
/// the book is closed. Empty if there are none.
#[derive(Default)]
pub(super) struct Results {
    found: Found,
    /// The number of the match that was last gone to.
    current: Option<usize>,
    /// The walk through the matches has noted its way back.
    has_way_back: bool,
}

impl Session {
    /// Shows the matches that are kept, or the keyboard if there are none. The
    /// list opens at the match that was last gone to, or at the first one from
    /// the shown page on. A new walk through the matches begins here, because
    /// this is the only way back to them once their list or the bar is left.
    pub(super) fn open_search(&mut self) -> Answer {
        self.results.has_way_back = false;
        let matches = &self.results.found.matches;
        if matches.is_empty() {
            return self.show(Panel::Keyboard(Keyboard::default()));
        }
        let page = self.reader.place();
        let next = matches.partition_point(|found| found.place < page);
        let row = self.results.current.unwrap_or(next.min(matches.len() - 1));
        self.show_matches(List::screen_of(row))
    }

    pub(super) fn tap_keyboard(&mut self, mut keyboard: Keyboard, at: (i32, i32)) -> Answer {
        let settings = self.reader.settings();
        match keyboard::hit(&settings, at) {
            Some(Key::Search) => {
                // The search reads every file, also one that may end the program.
                let _ = self.write_place();
                if let Some(found) = keyboard.words().and_then(|words| self.reader.search(words)) {
                    self.results = Results {
                        found,
                        ..Results::default()
                    };
                    if !self.results.found.matches.is_empty() {
                        return self.open_search();
                    }
                    keyboard.refuse();
                }
                self.show(Panel::Keyboard(keyboard))
            }
            Some(Key::Cancel) => Answer::Page,
            Some(key) if keyboard.press(key) => self.show(Panel::Keyboard(keyboard)),
            None if at.1 < keyboard::top(&settings).into() => Answer::Page,
            _ => self.keep(Panel::Keyboard(keyboard)),
        }
    }

    /// Shows a screen of the list of matches.
    pub(super) fn show_matches(&mut self, screen: usize) -> Answer {
        let Results { found, current, .. } = &self.results;
        let list = List::matches(found, screen, *current, |place| self.about(place));
        self.show(Panel::Matches(list))
    }

    pub(super) fn tap_matches(&mut self, list: List, at: (i32, i32)) -> Answer {
        match list::hit(&list, &self.reader.settings(), at) {
            Some(list::Choice::Row(number)) => {
                self.go_to_match(number);
                // The list covered the page, so the screen is cleaned, as when
                // a panel leaves it.
                self.turns = 0;
                Answer::Flash
            }
            Some(list::Choice::Screen(screen)) => self.show_matches(screen),
            Some(list::Choice::Other) => self.show(Panel::Keyboard(Keyboard::default())),
            Some(list::Choice::Close) => Answer::Page,
            None => self.keep(Panel::Matches(list)),
        }
    }

    pub(super) fn tap_bar(&mut self, bar: Bar, at: (i32, i32)) -> Answer {
        let settings = self.reader.settings();
        match found::hit(&bar, &settings, at) {
            Some(Choice::Previous) => self.go_to_match(bar.number - 1),
            Some(Choice::Next) => self.go_to_match(bar.number + 1),
            Some(Choice::Results) => self.show_matches(List::screen_of(bar.number)),
            Some(Choice::Close) => Answer::Page,
            None if found::is_outside(&bar, &settings, at) => Answer::Page,
            None => self.keep(Panel::Match(bar)),
        }
    }

    /// Shows the page with a match, with the match marked and the bar for the
    /// others. A walk through the matches notes one way back, when it first
    /// leaves the page where it began.
    fn go_to_match(&mut self, number: usize) -> Answer {
        let place = self.results.found.matches[number].place;
        self.results.current = Some(number);
        let go = |reader: &mut Reader| reader.go_to(place).map(|()| Some(place));
        let answer = match self.results.has_way_back {
            true => self.go(go),
            false => self.jump(go),
        };
        self.results.has_way_back |= answer != Answer::Nothing;
        let found = &self.results.found;
        self.panel = Some(Panel::Match(Bar {
            number,
            count: found.matches.len(),
            is_similar: found.is_similar,
            is_cut: found.is_cut,
            marked: self.reader.areas_of(&found.matches[number]),
        }));
        match answer {
            // The page stays, but the mark and the bar are new.
            Answer::Nothing => Answer::Page,
            answer => answer,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{BACK, NEXT, OUTSIDE, PREVIOUS, Test, open, text};
    use super::*;
    use crate::layout::Area;
    use crate::settings::Settings;

    const SEARCH: (i32, i32) = (321, 1340);
    /// The button in the head of the list, and two at its foot.
    const NEW_SEARCH: (i32, i32) = (914, 48);
    const CLOSE: (i32, i32) = (870, 1340);
    const NEXT_SCREEN: (i32, i32) = (321, 1340);

    fn tap(session: &mut Session, at: (i32, i32)) -> Answer {
        session.touch(at, at).unwrap()
    }

    fn row(number: i32) -> (i32, i32) {
        (500, 150 + number * 88)
    }

    fn press(session: &mut Session, key: Key) -> Answer {
        let at = keyboard::tests::place(&session.reader.settings(), key);
        tap(session, at)
    }

    /// Types on the open keyboard and taps Search.
    fn search_for(session: &mut Session, words: &str) {
        for character in words.chars() {
            let key = keyboard::tests::key(character);
            assert_eq!(press(session, key), Answer::Page);
        }
        assert_eq!(press(session, Key::Search), Answer::Page);
    }

    fn open_menu_and_search(session: &mut Session) {
        assert_eq!(tap(session, OUTSIDE), Answer::Page);
        assert_eq!(tap(session, SEARCH), Answer::Page);
    }

    fn bar(session: &Session) -> &Bar {
        match &session.panel {
            Some(Panel::Match(bar)) => bar,
            _ => panic!("no match is open"),
        }
    }

    /// Taps a button of the bar, which is at the bottom or at the top.
    fn step(session: &mut Session, choice: Choice) -> Answer {
        let x = match choice {
            Choice::Previous => 158,
            Choice::Next => 410,
            Choice::Results => 662,
            Choice::Close => 914,
        };
        let is_there =
            |at| found::hit(bar(session), &session.reader.settings(), at) == Some(choice);
        let at = [(x, 1340), (x, 132)].into_iter().find(|&at| is_there(at));
        tap(session, at.expect("the button"))
    }

    fn is_list(session: &Session) -> bool {
        matches!(session.panel, Some(Panel::Matches(_)))
    }

    fn is_keyboard(session: &Session) -> bool {
        matches!(session.panel, Some(Panel::Keyboard(_)))
    }

    /// A file with so many matches of "Jonathan opens the door", each after two
    /// pages or so of other text.
    fn file(matches: usize) -> String {
        let far = text(20).replace("</body></html>", "<p>There Jonathan opens the door.</p>");
        let far = far.replace("<html><body>", "").repeat(matches);
        format!("<html><body>{far}</body></html>")
    }

    /// Whether the shown page has the match of the bar, and marks it.
    fn shows_match(session: &mut Session) -> bool {
        let (number, marked) = (bar(session).number, bar(session).marked.clone());
        let place = session.results.found.matches[number].place;
        session.reader.shows(place) && !marked.is_empty()
    }

    #[test]
    fn searches_and_steps_through_the_matches() {
        let test = Test::new(&[&file(2), &file(2)]);
        let mut session = open(&test);
        let first = session.page().to_vec();
        open_menu_and_search(&mut session);
        assert!(is_keyboard(&session));
        search_for(&mut session, "jonathan opens the door");
        assert!(is_list(&session));
        // The screen was covered, so it flashes.
        assert_eq!(tap(&mut session, row(1)), Answer::Flash);
        assert_eq!((bar(&session).number, bar(&session).count), (1, 4));
        assert!(shows_match(&mut session) && session.item() == 0);

        assert_eq!(step(&mut session, Choice::Next), Answer::Page);
        assert!(shows_match(&mut session) && session.item() == 1);
        assert_eq!(step(&mut session, Choice::Next), Answer::Page);
        assert_eq!(bar(&session).number, 3);
        assert_eq!(step(&mut session, Choice::Previous), Answer::Page);
        assert_eq!(bar(&session).number, 2);
        assert!(shows_match(&mut session));

        assert_eq!(step(&mut session, Choice::Results), Answer::Page);
        assert!(is_list(&session));
        assert_eq!(tap(&mut session, NEW_SEARCH), Answer::Page);
        assert_eq!(session.panel_words(), "");
        assert_eq!(press(&mut session, Key::Cancel), Answer::Flash);
        assert!(session.panel.is_none() && session.page() != first);

        // The matches are still there, and the match is left from the list.
        open_menu_and_search(&mut session);
        assert!(is_list(&session));
        assert_eq!(tap(&mut session, row(0)), Answer::Flash);
        assert_eq!(bar(&session).number, 0);
        let shown = session.page().to_vec();
        assert_eq!(step(&mut session, Choice::Close), Answer::Flash);
        assert!(session.panel.is_none() && session.page() != shown);
        open_menu_and_search(&mut session);
        assert_eq!(tap(&mut session, CLOSE), Answer::Flash);
        assert!(session.panel.is_none());
    }

    impl Session {
        /// What is typed on the keyboard.
        fn panel_words(&mut self) -> String {
            match &mut self.panel {
                Some(Panel::Keyboard(keyboard)) => keyboard.words().unwrap_or("").to_owned(),
                _ => panic!("no keyboard is open"),
            }
        }
    }

    #[test]
    fn the_keyboard_stays_without_words_or_matches() {
        let test = Test::new(&[&file(1)]);
        let mut session = open(&test);
        let page = session.page().to_vec();
        open_menu_and_search(&mut session);
        let empty = session.page().to_vec();
        assert_eq!(press(&mut session, Key::Search), Answer::Page);
        assert!(is_keyboard(&session) && session.page() != empty);
        // Keys that change nothing, and a tap beside the lowest letters.
        assert_eq!(press(&mut session, Key::Space), Answer::Nothing);
        assert_eq!(press(&mut session, Key::Delete), Answer::Nothing);
        assert_eq!(tap(&mut session, (100, 1230)), Answer::Nothing);

        search_for(&mut session, "zeppelin");
        assert_eq!(session.panel_words(), "zeppelin");
        assert!(session.results.found.matches.is_empty());
        let refused = session.page().to_vec();
        press(&mut session, Key::Delete);
        press(&mut session, Key::Character('n'));
        assert_eq!(session.panel_words(), "zeppelin");
        assert!(session.page() != refused, "the message is gone");

        // The panel starts at 560, and the page is right above it.
        assert_eq!(tap(&mut session, (500, 560)), Answer::Nothing);
        assert_eq!(tap(&mut session, (500, 559)), Answer::Flash);
        assert!(session.panel.is_none() && session.page() == page);
        open_menu_and_search(&mut session);
        assert!(is_keyboard(&session));
        assert_eq!(session.swipe(NEXT), Answer::Flash);
        assert!(session.panel.is_none() && session.page() == page);
    }

    #[test]
    fn finds_a_typed_number() {
        let body = "<p>Mill 7 burned in 1984, and in 1985 it stood again.</p>";
        let test = Test::new(&[&format!("<html><body>{body}</body></html>")]);
        for words in ["1984", "mill 7 burned in 1984 and"] {
            let mut session = open(&test);
            open_menu_and_search(&mut session);
            search_for(&mut session, words);
            tap(&mut session, row(0));
            assert_eq!((bar(&session).count, bar(&session).is_similar), (1, false));
        }
    }

    #[test]
    fn a_search_without_a_match_forgets_the_matches_before_it() {
        let test = Test::new(&[&file(1)]);
        let mut session = open(&test);
        open_menu_and_search(&mut session);
        search_for(&mut session, "jonathan");
        tap(&mut session, NEW_SEARCH);
        search_for(&mut session, "zeppelin");
        press(&mut session, Key::Cancel);
        open_menu_and_search(&mut session);
        assert!(is_keyboard(&session));
    }

    #[test]
    fn offers_similar_matches_without_an_exact_one() {
        let test = Test::new(&[&file(3)]);
        let mut session = open(&test);
        open_menu_and_search(&mut session);
        search_for(&mut session, "jonathon opens");
        tap(&mut session, row(2));
        assert!(shows_match(&mut session));
        assert_eq!((bar(&session).count, bar(&session).is_similar), (3, true));
    }

    #[test]
    fn a_walk_through_the_matches_has_one_way_back() {
        let test = Test::new(&[&file(15)]);
        let mut session = open(&test);
        session.work(&mut || false);
        session.go_to_page(4);
        session.jumps.clear();
        open_menu_and_search(&mut session);
        search_for(&mut session, "jonathan");
        tap(&mut session, row(5));
        assert_eq!(session.jumps.len(), 1);
        for _ in 0..8 {
            step(&mut session, Choice::Next);
        }
        step(&mut session, Choice::Previous);
        step(&mut session, Choice::Results);
        session.swipe(NEXT);
        session.swipe(PREVIOUS);
        tap(&mut session, row(1));
        assert_eq!(session.jumps.len(), 1);

        // Once the bar is closed, the next match begins a new walk, also from
        // the page of the last one.
        step(&mut session, Choice::Close);
        let page = session.status().page;
        open_menu_and_search(&mut session);
        tap(&mut session, row(9));
        step(&mut session, Choice::Next);
        assert_eq!(session.jumps.len(), 2);
        step(&mut session, Choice::Close);
        go_back_to(&mut session, &[page, 4]);
    }

    /// Goes all ways back, which lead to these pages.
    fn go_back_to(session: &mut Session, pages: &[usize]) {
        for &page in pages {
            tap(session, OUTSIDE);
            assert_eq!(tap(session, BACK), Answer::Flash);
            assert_eq!(session.status().page, page);
        }
        assert!(!session.can_go_back());
    }

    #[test]
    fn a_walk_that_begins_at_a_match_on_the_shown_page_leads_back_there() {
        let test = Test::new(&[&file(15)]);
        let mut session = open(&test);
        session.work(&mut || false);
        open_menu_and_search(&mut session);
        search_for(&mut session, "jonathan");
        let place = session.results.found.matches[2].place;
        let page = session.page_of(place).unwrap();
        tap(&mut session, CLOSE);
        session.go_to_page(page);
        session.jumps.clear();

        open_menu_and_search(&mut session);
        tap(&mut session, row(2));
        assert_eq!((session.status().page, session.jumps.len()), (page, 0));
        for _ in 0..2 {
            step(&mut session, Choice::Next);
            assert_eq!(session.jumps.len(), 1);
        }
        assert!(session.status().page > page);

        // A new search ends the walk too.
        let last = session.status().page;
        step(&mut session, Choice::Results);
        tap(&mut session, NEW_SEARCH);
        search_for(&mut session, "opens the door");
        tap(&mut session, row(9));
        assert_eq!(session.jumps.len(), 2);
        step(&mut session, Choice::Close);
        go_back_to(&mut session, &[last, page]);
    }

    #[test]
    fn a_step_on_the_same_page_shows_the_new_mark() {
        let test = Test::new(&["<html><body><p>A mill and a mill</p></body></html>"]);
        let mut session = open(&test);
        open_menu_and_search(&mut session);
        search_for(&mut session, "mill");
        tap(&mut session, row(0));
        let marked = bar(&session).marked.clone();
        assert_eq!(step(&mut session, Choice::Next), Answer::Page);
        assert!(bar(&session).marked != marked);
        assert_eq!(step(&mut session, Choice::Previous), Answer::Page);
        assert!(bar(&session).marked == marked && !session.can_go_back());
    }

    #[test]
    fn the_bar_knows_whether_the_search_stopped_at_the_limit() {
        for (count, is_cut) in [(99, false), (101, true)] {
            let body = "<p>A mill</p>".repeat(count);
            let test = Test::new(&[&format!("<html><body>{body}</body></html>")]);
            let mut session = open(&test);
            open_menu_and_search(&mut session);
            search_for(&mut session, "mill");
            tap(&mut session, row(0));
            assert_eq!(
                (bar(&session).is_cut, bar(&session).count),
                (is_cut, count.min(100))
            );
        }
    }

    #[test]
    fn the_list_opens_at_its_last_screen_after_all_matches() {
        // As many as fill one screen and two.
        for (count, first) in [(13, 0), (26, 13)] {
            let body = "<p>A mill</p>".repeat(count);
            let far = text(60).replace("the old mill", "the bridge");
            let test = Test::new(&[&format!("<html><body>{body}</body></html>"), &far]);
            let mut session = open(&test);
            session.work(&mut || false);
            session.go_to_page(session.status().pages);
            open_menu_and_search(&mut session);
            search_for(&mut session, "mill");
            tap(&mut session, row(0));
            assert_eq!(bar(&session).number, first);
        }
    }

    #[test]
    fn a_match_on_the_shown_page_is_marked_without_a_jump() {
        let test = Test::new(&["<html><body><p>The old mill</p></body></html>"]);
        let mut session = open(&test);
        let page = session.page().to_vec();
        open_menu_and_search(&mut session);
        search_for(&mut session, "mill");
        assert_eq!(tap(&mut session, row(0)), Answer::Flash);
        assert!(shows_match(&mut session) && !session.can_go_back());
        assert!(session.page() != page);
        // Between the buttons, and where the missing ones would be.
        for at in [(284, 1340), (158, 1340), (410, 1340), (500, 1440)] {
            assert_eq!(tap(&mut session, at), Answer::Nothing);
        }
        assert_eq!(tap(&mut session, OUTSIDE), Answer::Flash);
        assert!(session.page() == page && session.panel.is_none());
    }

    #[test]
    fn a_swipe_or_a_tap_on_the_page_closes_the_bar_without_a_turn() {
        let test = Test::new(&[&file(4)]);
        let mut session = open(&test);
        for swipe in [NEXT, PREVIOUS, ((300, 900), (300, 300))] {
            open_menu_and_search(&mut session);
            if is_keyboard(&session) {
                search_for(&mut session, "jonathan");
            }
            tap(&mut session, row(2));
            let place = session.place();
            assert_eq!(session.swipe(swipe), Answer::Flash);
            assert!(session.panel.is_none() && session.place() == place);
        }
    }

    /// It reads every file of the book, also one that ends the program.
    #[test]
    fn the_place_is_written_before_a_search() {
        let test = Test::new(&[&file(15)]);
        let mut session = open(&test);
        session.swipe(NEXT);
        let place = session.place();
        open_menu_and_search(&mut session);
        search_for(&mut session, "zzzz");
        assert_eq!(open(&test).place(), place);
    }

    #[test]
    fn steps_count_as_turns_to_the_flash() {
        let test = Test::new(&[&file(15)]);
        let mut session = open(&test);
        open_menu_and_search(&mut session);
        search_for(&mut session, "jonathan");
        assert_eq!(tap(&mut session, row(0)), Answer::Flash);
        for number in 1..=12 {
            let expected = match number % 6 {
                0 => Answer::Flash,
                _ => Answer::Page,
            };
            assert_eq!(step(&mut session, Choice::Next), expected, "{number}");
        }
    }

    #[test]
    fn the_list_opens_at_the_last_match_or_from_the_shown_page_on() {
        let test = Test::new(&[&file(30)]);
        let mut session = open(&test);
        session.work(&mut || false);
        let last = session.status().pages;
        // The number of the first match on the open screen of the list.
        let first = |session: &mut Session| {
            tap(session, row(0));
            let number = bar(session).number;
            step(session, Choice::Results);
            number
        };
        for (page, expected) in [(1, 0), (last / 2, 13), (last, 26)] {
            session.go_to_page(page);
            open_menu_and_search(&mut session);
            if is_list(&session) {
                tap(&mut session, NEW_SEARCH);
            }
            search_for(&mut session, "jonathan");
            assert_eq!(first(&mut session), expected, "page {page}");
            tap(&mut session, CLOSE);
        }
        // After the last page, from the match that was gone to.
        open_menu_and_search(&mut session);
        assert_eq!(session.swipe(PREVIOUS), Answer::Page);
        assert_eq!(first(&mut session), 13);
        tap(&mut session, CLOSE);
        session.go_to_page(1);
        open_menu_and_search(&mut session);
        assert_eq!(first(&mut session), 13);
        // Swipes and buttons turn it.
        assert_eq!(tap(&mut session, NEXT_SCREEN), Answer::Page);
        assert_eq!(session.swipe(NEXT), Answer::Nothing);
        assert_eq!(first(&mut session), 26);
    }

    #[test]
    fn a_match_is_on_its_page_in_every_look() {
        // Also right after a picture that takes the rest of a page or more.
        let picture = "<img src='gone' height='900'/>";
        let body = file(9).replace("<p>There", &format!("{picture}<p>Jonathan. There"));
        let test = Test::new(&[&body]);
        let mut session = open(&test);
        open_menu_and_search(&mut session);
        search_for(&mut session, "jonathan");
        assert_eq!(session.results.found.matches.len(), 18);
        for size in [38, 25, 71, 44] {
            let settings = Settings {
                size,
                ..session.reader.settings()
            };
            session.panel = None;
            session.change(settings, None);
            open_menu_and_search(&mut session);
            session.show_matches(0);
            tap(&mut session, row(0));
            loop {
                assert!(shows_match(&mut session), "{size}");
                if bar(&session).number == 17 {
                    break;
                }
                step(&mut session, Choice::Next);
            }
            step(&mut session, Choice::Close);
        }
    }

    /// The pixels that differ between the bare page and the page with the bar.
    fn changed(session: &mut Session) -> Vec<(i32, i32)> {
        let with_bar = session.page().to_vec();
        let panel = session.panel.take();
        let page = session.page().to_vec();
        session.panel = panel;
        let pixels = with_bar.iter().zip(&page).enumerate();
        let changed = pixels.filter(|(_, (a, b))| a != b);
        changed
            .map(|(at, _)| ((at % 1072) as i32, (at / 1072) as i32))
            .collect()
    }

    #[test]
    fn only_the_match_is_marked_and_the_bar_never_covers_it() {
        // A match on each line or so, down to the end of the page.
        let line = "<p>There Jonathan opens the door and goes.</p>";
        let test = Test::new(&[&format!("<html><body>{}</body></html>", line.repeat(60))]);
        let mut session = open(&test);
        open_menu_and_search(&mut session);
        search_for(&mut session, "jonathan opens");
        tap(&mut session, row(0));
        let (mut below, mut above) = (0, 0);
        while session.reader.page() == 0 {
            let marked = bar(&session).marked.clone();
            assert_eq!(marked.len(), 2);
            let is_in = |area: &Area, (x, y): (i32, i32)| {
                (i32::from(area.x)..i32::from(area.x + area.width)).contains(&x)
                    && (i32::from(area.y)..i32::from(area.y + area.height)).contains(&y)
            };
            let is_at_top = found::is_outside(bar(&session), &Settings::default(), (500, 1447));
            let changed = changed(&mut session);
            for area in &marked {
                assert!(changed.iter().any(|&at| is_in(area, at)));
                let end = i32::from(area.y + area.height);
                assert!(if is_at_top {
                    end > 1208 && area.y > 214
                } else {
                    end <= 1208
                });
            }
            for &at in &changed {
                let is_bar = if is_at_top { at.1 < 214 } else { at.1 >= 1208 };
                assert!(
                    is_bar || marked.iter().any(|area| is_in(area, at)),
                    "{at:?}"
                );
            }
            *(if is_at_top { &mut above } else { &mut below }) += 1;
            step(&mut session, Choice::Next);
        }
        assert!(below > 5 && above > 1, "{below} {above}");
    }

    #[test]
    fn a_match_over_a_page_break_is_marked_as_far_as_it_is_on_the_page() {
        // One paragraph of the same words, so that some match is at each break.
        let words = "opens the door while Jonathan ".repeat(400);
        let test = Test::new(&[&format!("<html><body><p>{words}</p></body></html>")]);
        let mut session = open(&test);
        open_menu_and_search(&mut session);
        search_for(&mut session, "opens the door while jonathan opens the door");
        tap(&mut session, row(0));
        let mut counts = Vec::new();
        for _ in 1..bar(&session).count {
            assert!(shows_match(&mut session));
            counts.push(bar(&session).marked.len());
            step(&mut session, Choice::Next);
        }
        assert!(counts.contains(&8), "{counts:?}");
        assert!(counts.iter().any(|&count| count < 8), "{counts:?}");
    }

    #[test]
    fn the_list_has_page_numbers_and_chapters_once_they_are_known() {
        let heading = "<body><h1>The Mill</h1>";
        let chapter = file(3).replace("<body>", heading);
        let test = Test::new(&[&chapter, &chapter]);
        let mut session = open(&test);
        open_menu_and_search(&mut session);
        search_for(&mut session, "jonathan");
        let place = session.results.found.matches[2].place;
        assert_eq!(session.about(place), (None, None));
        let before = session.page().to_vec();
        session.work(&mut || false);
        tap(&mut session, row(2));
        assert_eq!(
            session.about(place),
            (Some(session.status().page), Some("The Mill".into()))
        );
        step(&mut session, Choice::Results);
        assert!(session.page() != before);
    }
}
