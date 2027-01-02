//! What a tap does: it sets a bookmark in the top right corner, follows a link,
//! or in the top third opens the menu and what is behind it. All of the latter
//! lies over the page, and the place in the book is always that of the page.
//! `search` has the part for the search.

use std::time::SystemTime;

use super::{Answer, Gesture, Session};
use crate::chapters::Chapter;
use crate::layout::PageLink;
use crate::light::Light;
use crate::reader::Place;
use crate::ui::definition::{self, Definition};
use crate::ui::found::{self, Bar};
use crate::ui::keyboard::{self, Keyboard};
use crate::ui::list::{self, List, Previews};
use crate::ui::menu::{self, Choice, Pages};
use crate::ui::note::{self, Note};
use crate::ui::pad::{self, Key, Pad};
use crate::ui::{bookmark, look, notice};

pub(super) enum Panel {
    Menu(menu::Info),
    Pad(Pad),
    Contents(List),
    Bookmarks(List),
    /// For the words to search for.
    Keyboard(Keyboard),
    /// What the search found.
    Matches(List),
    /// One match, marked on its page.
    Match(Bar),
    /// One of the two tabs of the settings.
    Look(look::Info),
    /// With the names of the families in the list, and what is kept to draw
    /// them.
    Fonts(List, Vec<String>, Previews),
    /// With the link that leads to the note.
    Note(Note, PageLink),
    /// Of a word, as the program around the engine found it in a
    /// [`dictionary`](crate::dictionary). In a box, because it is much larger
    /// than the others.
    Definition(Box<Definition>),
}

impl Session {
    /// Shows the definition of a word in a panel over the page, in parts if it
    /// is long. `xhtml` is what stands in the body of a well-formed file, such
    /// as paragraphs with `b` and `i`, and each paragraph is a line of its own.
    /// Text that cannot be read, or that shows nothing, changes nothing.
    pub fn define(&mut self, xhtml: &str) -> Answer {
        match definition::read(xhtml) {
            Ok(text) if text.blocks.iter().any(|block| !block.is_blank()) => {
                let definition = self.reader.define(text);
                self.show(Panel::Definition(Box::new(definition)))
            }
            _ => Answer::Nothing,
        }
    }

    /// A tap on a page without a panel.
    pub(super) fn tap(&mut self, (x, y): (i32, i32)) -> Answer {
        if bookmark::is_in_corner(&self.reader.settings(), (x, y)) {
            return self.toggle_bookmark();
        }
        let link = self.link_at(x.max(0) as u16, y.max(0) as u16);
        if let Some(link) = link
            && let Some(note) = self.note(&link)
        {
            let note = self.reader.draw_note(note);
            return self.show(Panel::Note(note, link));
        }
        // Page swipes start below the top third, so a tap there opens nothing.
        let is_top = self.is_in_top_third(y);
        match link.map_or(Answer::Nothing, |link| self.follow(&link)) {
            // Also for a link that leads to this page or nowhere.
            Answer::Nothing if is_top => self.show(Panel::Menu(self.menu())),
            answer => answer,
        }
    }

    /// A touch while a panel is open. The panel is closed, unless it is shown
    /// again here. When it leaves the screen, the screen flashes.
    pub(super) fn touch_panel(&mut self, panel: Panel, gesture: Gesture) -> Answer {
        let answer = match (panel, gesture) {
            (Panel::Menu(info), Gesture::Tap(at)) => self.tap_menu(info, at),
            (Panel::Pad(pad), Gesture::Tap(at)) => self.tap_pad(pad, at),
            (Panel::Note(note, link), Gesture::Tap(at)) => {
                match note::hit(&note, &self.reader.settings(), at) {
                    true => self.follow(&link),
                    false => Answer::Page,
                }
            }
            (Panel::Contents(list), gesture) => self.touch_contents(list, gesture),
            (Panel::Bookmarks(list), gesture) => self.touch_bookmarks(list, gesture),
            (Panel::Keyboard(keyboard), Gesture::Tap(at)) => self.tap_keyboard(keyboard, at),
            (Panel::Matches(list), gesture) => self.touch_matches(list, gesture),
            (Panel::Match(bar), Gesture::Tap(at)) => self.tap_bar(bar, at),
            (Panel::Look(info), Gesture::Tap(at)) => self.tap_look(info, at),
            (Panel::Fonts(list, names, previews), gesture) => {
                self.touch_fonts(list, names, previews, gesture)
            }
            // Only a tap on the page above it closes it.
            (Panel::Definition(definition), Gesture::Tap(at)) => {
                match definition::hit(&definition, &self.reader.settings(), at) {
                    true => self.keep(Panel::Definition(definition)),
                    false => Answer::Page,
                }
            }
            (Panel::Definition(definition), Gesture::Swipe(turn) | Gesture::Upright(turn)) => {
                match definition.beside(turn) {
                    Some(part) => {
                        let text = definition.into_layout();
                        let definition = self.reader.draw_definition(text, part);
                        self.show(Panel::Definition(Box::new(definition)))
                    }
                    None => self.keep(Panel::Definition(definition)),
                }
            }
            (_, Gesture::Swipe(_) | Gesture::Upright(_)) => Answer::Page,
        };
        if self.panel.is_none() && answer != Answer::Close {
            // The screen is clean, so the count to a flash starts again.
            self.turns = 0;
            return Answer::Flash;
        }
        answer
    }

    fn tap_menu(&mut self, info: menu::Info, at: (i32, i32)) -> Answer {
        let settings = self.reader.settings();
        match menu::hit(&info, &settings, self.reader.shaper(), at) {
            Some(Choice::Search) => self.open_search(),
            // All can have been counted since the menu was opened.
            Some(Choice::Contents) if self.chapters().is_empty() => self.refuse(self.menu()),
            Some(Choice::Contents) => {
                let current = self.current_chapter().unwrap_or(0);
                self.show_contents(List::screen_of(current))
            }
            Some(Choice::Bookmarks) => self.show_bookmarks(0),
            Some(Choice::GoToPage) => match self.menu() {
                menu::Info {
                    pages: Pages::Counted(_, pages),
                    ..
                } => self.show(Panel::Pad(Pad::new(pages))),
                info => self.refuse(info),
            },
            Some(Choice::Back) => self.back(),
            Some(Choice::Settings) => self.show_text(None),
            Some(Choice::CloseBook) => Answer::Close,
            None if at.1 < menu::top(&info, &settings).into() => Answer::Page,
            None => self.keep(Panel::Menu(info)),
        }
    }

    fn tap_pad(&mut self, mut pad: Pad, at: (i32, i32)) -> Answer {
        let settings = self.reader.settings();
        match pad::hit(&settings, at) {
            Some(Key::Go) => match pad.go() {
                Some(page) => self.go_to_page(page),
                None => self.show(Panel::Pad(pad)),
            },
            Some(Key::Cancel) => Answer::Page,
            Some(key) if pad.press(key) => self.show(Panel::Pad(pad)),
            None if at.1 < pad::top(&settings).into() => Answer::Page,
            _ => self.keep(Panel::Pad(pad)),
        }
    }

    /// What a touch chooses in a list: a tap what it hits, and a swipe the
    /// screen beside the shown one, if there is one.
    pub(super) fn choice(&self, list: &List, gesture: Gesture) -> Option<list::Choice> {
        match gesture {
            Gesture::Tap(at) => list::hit(list, &self.reader.settings(), at),
            Gesture::Swipe(turn) | Gesture::Upright(turn) => {
                list.beside(turn).map(list::Choice::Screen)
            }
        }
    }

    fn touch_contents(&mut self, list: List, gesture: Gesture) -> Answer {
        match self.choice(&list, gesture) {
            Some(list::Choice::Row(number)) => {
                let place = self.chapters()[number].place;
                let answer = self.go_to(place);
                // After a jump to a damaged file the page is in another file
                // than the chapter, and `current_chapter` passes over it.
                self.chosen = Some((self.reader.place(), number));
                answer
            }
            Some(list::Choice::Screen(screen)) => self.show_contents(screen),
            Some(list::Choice::Other) => self.show_bookmarks(0),
            Some(list::Choice::Close) => Answer::Page,
            None => self.keep(Panel::Contents(list)),
        }
    }

    fn touch_bookmarks(&mut self, list: List, gesture: Gesture) -> Answer {
        match self.choice(&list, gesture) {
            Some(list::Choice::Row(number)) => self.go_to(self.listed_bookmarks()[number].place),
            Some(list::Choice::Screen(screen)) => self.show_bookmarks(screen),
            Some(list::Choice::Other) => {
                let current = self.current_chapter().unwrap_or(0);
                self.show_contents(List::screen_of(current))
            }
            Some(list::Choice::Close) => Answer::Page,
            None => self.keep(Panel::Bookmarks(list)),
        }
    }

    /// A button or a check box changes a setting, and the page is shown in the
    /// new look.
    fn tap_look(&mut self, info: look::Info, at: (i32, i32)) -> Answer {
        let mut settings = self.reader.settings();
        match look::hit(&info, &settings, at) {
            Some(look::Choice::Less(setting)) if setting.step(&mut settings, false) => {}
            Some(look::Choice::More(setting)) if setting.step(&mut settings, true) => {}
            Some(look::Choice::Flip(switch)) => switch.flip(&mut settings),
            Some(look::Choice::Fonts) => {
                let previews = Previews::new(self.own_fonts());
                let names = self.with_book_fonts(previews.families());
                let shown = names.iter().position(|name| name == self.font());
                let screen = List::screen_of(shown.unwrap_or(0));
                return self.show_fonts(names, previews, screen);
            }
            Some(look::Choice::Other) => {
                return match info {
                    look::Info::Text { .. } => self.show(Panel::Look(look::Info::Layout)),
                    look::Info::Layout => self.show_text(None),
                };
            }
            Some(look::Choice::Done) => return Answer::Page,
            None if at.1 < look::top(&info, &settings).into() => return Answer::Page,
            // Also a button at an end of its range.
            _ => return self.keep(Panel::Look(info)),
        }
        self.change(settings, None);
        match info {
            // Without the message about a font.
            look::Info::Text { .. } => self.show_text(None),
            look::Info::Layout => self.show(Panel::Look(info)),
        }
    }

    fn touch_fonts(
        &mut self,
        list: List,
        names: Vec<String>,
        previews: Previews,
        gesture: Gesture,
    ) -> Answer {
        let unreadable = match self.choice(&list, gesture) {
            Some(list::Choice::Row(number)) => {
                let name = &names[number];
                (!self.choose_font(name)).then(|| name.clone())
            }
            Some(list::Choice::Screen(screen)) => {
                return self.show_fonts(names, previews, screen);
            }
            // The list of fonts leads to no other one.
            Some(list::Choice::Close | list::Choice::Other) => None,
            None => return self.keep(Panel::Fonts(list, names, previews)),
        };
        self.show_text(unreadable);
        // The list covered the page, so the screen is cleaned, as when the menu
        // leaves it.
        self.turns = 0;
        Answer::Flash
    }

    fn show_text(&mut self, unreadable: Option<String>) -> Answer {
        let font = self.font().to_owned();
        self.show(Panel::Look(look::Info::Text { font, unreadable }))
    }

    /// Shows a screen of the list of font families.
    fn show_fonts(&mut self, names: Vec<String>, mut previews: Previews, screen: usize) -> Answer {
        let settings = self.reader.settings();
        let list = List::fonts(&names, screen, self.font(), &mut previews, settings);
        self.show(Panel::Fonts(list, names, previews))
    }

    /// The page number of a chapter in the contents. One in a last file that
    /// shows nothing has the last page.
    fn listed_page(&self, chapter: &Chapter) -> Option<usize> {
        let page = self.page_of(chapter.place)?;
        Some(page.min(self.status().pages))
    }

    /// Shows a screen of the list of chapters.
    fn show_contents(&mut self, screen: usize) -> Answer {
        let page_of = |chapter: &Chapter| self.listed_page(chapter);
        let current = self.current_chapter();
        let list = List::contents(self.chapters(), screen, current, page_of);
        self.show(Panel::Contents(list))
    }

    /// Shows a screen of the list of bookmarks.
    fn show_bookmarks(&mut self, screen: usize) -> Answer {
        let has_contents = !self.chapters().is_empty();
        let about = |place| self.about(place);
        let list = List::bookmarks(self.listed_bookmarks(), screen, has_contents, about);
        self.show(Panel::Bookmarks(list))
    }

    /// The page number and the chapter of a place, for a list. The chapter is
    /// that of its page, or of the place itself until the pages are counted.
    pub(super) fn about(&self, place: Place) -> (Option<usize>, Option<String>) {
        let page = self.page_of(place);
        let chapter = self.chapters().iter().rfind(|chapter| match page {
            Some(_) => self.page_of(chapter.place) <= page,
            None => chapter.place <= place,
        });
        (page, chapter.map(|chapter| chapter.title.clone()))
    }

    /// Draws what lies over the page, if anything does: the sign of a bookmark,
    /// above it the panel, and on top the notice of a light.
    pub(super) fn draw_over(&mut self, light: Option<(Light, i32)>) {
        let (is_marked, panel) = (self.is_marked(), self.panel.as_ref());
        self.shown = (is_marked || panel.is_some() || light.is_some()).then(|| {
            self.reader.draw_over_page(|canvas| {
                if is_marked {
                    bookmark::draw(canvas.image, &canvas.settings);
                }
                match panel {
                    Some(Panel::Menu(info)) => menu::draw(info, canvas),
                    Some(Panel::Pad(pad)) => pad::draw(pad, canvas),
                    Some(
                        Panel::Contents(list)
                        | Panel::Bookmarks(list)
                        | Panel::Matches(list)
                        | Panel::Fonts(list, ..),
                    ) => list::draw(list, canvas),
                    Some(Panel::Keyboard(keyboard)) => keyboard::draw(keyboard, canvas),
                    Some(Panel::Match(bar)) => found::draw(bar, canvas),
                    Some(Panel::Look(info)) => look::draw(info, canvas),
                    Some(Panel::Note(note, _)) => note::draw(note, canvas),
                    Some(Panel::Definition(definition)) => definition::draw(definition, canvas),
                    None => {}
                }
                if let Some((light, level)) = light {
                    notice::draw(light, level, canvas);
                }
            })
        });
    }

    pub(super) fn show(&mut self, panel: Panel) -> Answer {
        self.panel = Some(panel);
        Answer::Page
    }

    /// The touch meant nothing.
    pub(super) fn keep(&mut self, panel: Panel) -> Answer {
        self.panel = Some(panel);
        Answer::Nothing
    }

    /// Shows the menu again, which now says why something does not work.
    fn refuse(&mut self, info: menu::Info) -> Answer {
        self.show(Panel::Menu(menu::Info {
            is_refused: true,
            ..info
        }))
    }

    fn menu(&self) -> menu::Info {
        let (status, chapters) = (self.status(), self.chapters());
        let current = self.current_chapter();
        let chapter = current.map(|number| &chapters[number].title);
        // Those before the page of the next chapter, which can be this one.
        let pages_left = |number: usize| {
            let next = chapters.get(number + 1);
            let next = next.and_then(|next| self.page_of(next.place));
            let last = next.map_or(status.pages, |page| page - 1);
            last.saturating_sub(status.page)
        };
        menu::Info {
            chapter: chapter.cloned().unwrap_or_default(),
            pages_left: current.filter(|_| self.is_counted()).map(pages_left),
            pages: if self.is_counted() {
                Pages::Counted(status.page, status.pages)
            } else if self.counts {
                Pages::Counting
            } else {
                Pages::Unknown
            },
            percent: status.percent(),
            minutes: self.time.time(SystemTime::now()).as_secs() / 60,
            can_go_back: self.can_go_back(),
            // In a book that is not counted, unknown chapters stay unknown.
            has_contents: !chapters.is_empty() || self.counts && !self.reader.knows_chapters(),
            is_refused: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{
        BACK, CONTENTS, NEXT, OUTSIDE, PREVIOUS, Test, anchored, linked, open, text,
    };
    use super::*;
    use crate::reader::{Place, Turn};
    use crate::session::BOOK_FONTS;
    use crate::settings::{Margins, Settings};
    use crate::test_epub::TestEpub;
    use crate::test_fonts::{AMARON, LITERATA, renamed, with_glyphs};

    const CLOSE_BOOK: (i32, i32) = (964, 1340);
    const GO_TO_PAGE: (i32, i32) = (536, 1340);
    /// The lowest button at the right, also "Close" and "Cancel" of a list.
    const GO: (i32, i32) = (870, 1340);
    const CLOSE: (i32, i32) = GO;
    const CANCEL: (i32, i32) = (870, 824);

    impl Session {
        fn tap_at(&mut self, at: (i32, i32)) -> Answer {
            // A finger slips a little.
            self.touch(at, (at.0 + 9, at.1 - 9)).unwrap()
        }

        fn info(&self) -> &menu::Info {
            match &self.panel {
                Some(Panel::Menu(info)) => info,
                _ => panic!("no menu is open"),
            }
        }

        /// Opens the number pad and types.
        fn type_page(&mut self, digits: &[usize]) {
            self.tap_at(OUTSIDE);
            assert_eq!(self.tap_at(GO_TO_PAGE), Answer::Page);
            assert!(matches!(self.panel, Some(Panel::Pad(_))));
            for &digit in digits {
                // The middle of its key.
                let (x, y) = match digit {
                    0 => (536, 1330),
                    _ => ((digit - 1) % 3 * 336 + 200, (digit - 1) / 3 * 108 + 1016),
                };
                assert_eq!(self.tap_at((x as i32, y as i32)), Answer::Page);
            }
        }
    }

    #[test]
    fn a_tap_opens_the_menu_and_one_outside_closes_it() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        session.swipe(NEXT);
        let page = session.page().to_vec();
        // Also at the top of the screen, where a tap used to close the book.
        for at in [OUTSIDE, (500, 20)] {
            assert_eq!(session.tap_at(at), Answer::Page);
            let menu = session.page().to_vec();
            let top = usize::from(menu::top(session.info(), &Settings::default()));
            assert!(menu[..top * 1072] == page[..top * 1072] && menu != page);
            // Between two numbers.
            assert_eq!(session.tap_at((700, 1170)), Answer::Nothing);
            assert!(session.page() == menu);
            assert_eq!(session.tap_at(at), Answer::Flash);
            assert!(session.page() == page);
        }
    }

    /// In the text of the bottom two thirds, away from any link.
    const LOWER: (i32, i32) = (500, 900);

    #[test]
    fn only_a_tap_in_the_top_third_opens_the_menu() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        // The screen is 1448 px high.
        assert_eq!(session.tap_at((500, 482)), Answer::Nothing);
        assert!(session.panel.is_none());
        assert_eq!(session.tap_at((500, 481)), Answer::Page);
        assert!(session.panel.is_some());
        // With the menu open, the page above it closes it also lower down.
        assert_eq!(session.tap_at((500, 800)), Answer::Flash);
        assert!(session.panel.is_none());
        // The corner of the bookmarks is no menu.
        assert_eq!(session.tap_at((1060, 20)), Answer::Page);
        assert!(session.panel.is_none() && session.is_marked());
    }

    #[test]
    fn a_tap_in_the_bottom_two_thirds_does_nothing() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        test.keep_choices(&mut session);
        // A place that a save would write.
        session.swipe(NEXT);
        let page = session.page().to_vec();
        for at in [LOWER, (20, 1447), (1060, 1000)] {
            assert_eq!(session.tap_at(at), Answer::Nothing);
        }
        assert!(session.panel.is_none() && session.page() == page);
        // Neither the place, the choices nor a bookmark.
        let folder = test.choices();
        let files = std::fs::read_dir(folder.parent().unwrap()).unwrap();
        assert_eq!(files.count(), 0);
    }

    #[test]
    fn the_top_third_is_that_of_the_screen_it_has() {
        let test = Test::new(&[&text(9)]);
        let mut settings = Settings::default();
        (settings.screen.width, settings.screen.height) = (400, 300);
        let mut session = test.open_as_is(settings).unwrap();
        assert_eq!(session.tap_at((200, 100)), Answer::Nothing);
        assert_eq!(session.tap_at((200, 99)), Answer::Page);
        assert!(session.panel.is_some());
    }

    #[test]
    fn a_move_too_short_for_a_swipe_is_a_tap() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        let lower = session.swipe((LOWER, (LOWER.0 - 39, LOWER.1)));
        assert_eq!(lower, Answer::Nothing);
        assert!(session.panel.is_none());
        let upper = session.swipe((OUTSIDE, (OUTSIDE.0 - 99, OUTSIDE.1)));
        assert_eq!(upper, Answer::Page);
        assert!(session.panel.is_some());
    }

    #[test]
    fn a_link_in_the_bottom_two_thirds_is_followed_and_a_dead_one_does_nothing() {
        for (target, answer, item) in [("1#x", Answer::Page, 1), ("gone", Answer::Nothing, 0)] {
            let link = linked(target).replace("<html><body>", "");
            let file = text(9).replace("</body></html>", &link);
            let test = Test::new(&[&file, &anchored("x")]);
            let mut session = open(&test);
            let y = (482..1448)
                .step_by(10)
                .find(|&y| session.link_at(100, y).is_some());
            let at = (100, i32::from(y.expect("a link in the bottom two thirds")));
            assert_eq!(session.tap_at(at), answer);
            assert!(session.panel.is_none() && session.item() == item);
        }
    }

    #[test]
    fn a_note_in_the_bottom_two_thirds_is_shown() {
        let mark = linked("1#n").replace(">go<", "><sup>1</sup><");
        let mark = mark.replace("<html><body>", "");
        let file = text(9).replace("</body></html>", &mark);
        let notes = "<html><body><p id='n'>The miller knew it.</p></body></html>";
        let test = Test::new(&[&file, notes]);
        let mut session = open(&test);
        let mut points = (482..1448)
            .step_by(10)
            .flat_map(|y| (40..200).step_by(10).map(move |x| (x, y)));
        let at = points.find(|&(x, y)| session.link_at(x, y).is_some());
        let (x, y) = at.expect("a note mark in the bottom two thirds");
        assert_eq!(session.tap_at((x.into(), y.into())), Answer::Page);
        assert!(matches!(session.panel, Some(Panel::Note(..))));
    }

    #[test]
    fn a_short_move_in_a_panel_is_still_a_tap() {
        let test = Test::new(&[&chapters(&[4; 30])]);
        let mut session = open(&test);
        session.work(&mut || false);
        session.tap_at(OUTSIDE);
        // On the bare page this would turn it. In the menu it hits a button.
        let (x, y) = CONTENTS;
        assert_eq!(session.swipe((CONTENTS, (x + 99, y))), Answer::Page);
        assert!(matches!(session.panel, Some(Panel::Contents(_))));
    }

    #[test]
    fn a_50_degree_move_in_a_list_is_upright() {
        let test = Test::new(&[&chapters(&[4; 30])]);
        let mut session = open(&test);
        session.work(&mut || false);
        session.tap_at(OUTSIDE);
        session.tap_at(CONTENTS);
        let first = session.page().to_vec();
        // Up and to the right: the next screen. Sideways it would be the one
        // before, and there is none.
        assert_eq!(session.swipe(((300, 900), (500, 662))), Answer::Page);
        assert!(session.page() != first);
    }

    #[test]
    fn a_swipe_closes_the_menu_without_turning() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        session.swipe(NEXT);
        let page = session.page().to_vec();
        for swipe in [NEXT, PREVIOUS, ((300, 900), (300, 300))] {
            session.tap_at(OUTSIDE);
            assert_eq!(session.swipe(swipe), Answer::Flash);
            assert!(session.page() == page && session.panel.is_none());
        }
        session.swipe(NEXT);
        assert!(session.page() != page);
    }

    #[test]
    fn a_tap_right_above_a_menu_without_a_title_closes_it() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        let page = session.page().to_vec();
        for above in 1..=9 {
            session.tap_at(OUTSIDE);
            assert!(session.info().chapter.is_empty());
            let top = i32::from(menu::top(session.info(), &Settings::default()));
            // Over the page number.
            assert_eq!(session.tap_at((60, top - above)), Answer::Flash, "{above}");
            assert!(session.panel.is_none() && session.page() == page);
        }
    }

    #[test]
    fn closes_the_book_with_the_button() {
        let test = Test::new(&[&text(1)]);
        let mut session = open(&test);
        session.tap_at(OUTSIDE);
        assert_eq!(session.tap_at(CLOSE_BOOK), Answer::Close);
    }

    #[test]
    fn a_tap_follows_a_link_and_back_is_in_the_menu() {
        let test = Test::new(&[&linked("1#x"), &anchored("x")]);
        let mut session = open(&test);
        session.tap_at(OUTSIDE);
        assert!(!session.info().can_go_back);
        session.tap_at(OUTSIDE);

        // The link is at the top left.
        assert_eq!(session.tap_at((40, 30)), Answer::Page);
        assert!(session.panel.is_none() && session.item() == 1);
        session.tap_at(OUTSIDE);
        assert!(session.info().can_go_back);
        assert_eq!(session.tap_at(BACK), Answer::Flash);
        assert!(session.panel.is_none());
        assert_eq!(session.reader.place(), Place::new(0, 0));
    }

    /// Opens a book with the mark of a note at the top left, and that note.
    fn open_with_note(words: usize) -> (Test, Session) {
        let mark = linked("1#n").replace(">go<", "><sup>1</sup><");
        let note = "The miller knew it. ".repeat(words / 4);
        let notes = format!("<html><body><p id='n'>{note}</p><p id='m'>2</p></body></html>");
        let test = Test::new(&[&mark, &notes]);
        let session = open(&test);
        (test, session)
    }

    #[test]
    fn a_short_note_is_shown_over_its_page() {
        let (_test, mut session) = open_with_note(20);
        let page = session.page().to_vec();
        for close in [(200, 1330), (500, 300)] {
            assert_eq!(session.tap_at((40, 30)), Answer::Page);
            let note = session.page();
            // It is two lines high.
            let top = 1072 * 1250;
            assert!(note[..top] == page[..top] && note[top..] != page[top..]);
            assert_eq!(session.tap_at(close), Answer::Flash);
            assert!(session.page() == page);
        }
        session.tap_at((40, 30));
        assert_eq!(session.swipe(NEXT), Answer::Flash);
        assert!(session.page() == page && !session.can_go_back());
    }

    #[test]
    fn a_long_note_offers_to_go_there() {
        let (_test, mut session) = open_with_note(290);
        let page = session.page().to_vec();
        assert_eq!(session.tap_at((40, 30)), Answer::Page);
        // As high as it may be, except for a part of a line.
        let (highest, line) = (1072 * 608, 1072 * 43);
        let top = page.iter().zip(session.page()).position(|(a, b)| a != b);
        assert!((highest..highest + line).contains(&top.unwrap()));
        assert_eq!(session.tap_at((200, 1330)), Answer::Flash);
        assert!(session.panel.is_none() && session.item() == 1);
        assert!(session.can_go_back());
    }

    /// Turns back and forth. The sixth turn is the first that flashes.
    fn turns_to_a_flash(session: &mut Session) {
        for way in [NEXT, PREVIOUS, NEXT, PREVIOUS, NEXT] {
            assert_eq!(session.swipe(way), Answer::Page);
        }
        assert_eq!(session.swipe(PREVIOUS), Answer::Flash);
    }

    #[test]
    fn the_count_to_a_flash_starts_again_when_the_menu_leaves() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        session.work(&mut || false);
        for _ in 0..3 {
            session.swipe(NEXT);
        }
        assert_eq!(session.tap_at(OUTSIDE), Answer::Page);
        assert_eq!(session.tap_at(OUTSIDE), Answer::Flash);
        turns_to_a_flash(&mut session);
        for _ in 0..3 {
            session.swipe(NEXT);
        }
        // The jump is the flash, and not also a turn that is counted.
        session.type_page(&[2]);
        assert_eq!(session.tap_at(GO), Answer::Flash);
        turns_to_a_flash(&mut session);
    }

    /// A made-up definition of so many lines, as a device hands it over.
    fn definition(lines: usize) -> String {
        let line = "<p><b>weir</b> A low wall across a river, <i>as below a mill</i>.</p>";
        line.repeat(lines)
    }

    /// The row of the screen with the line at the top of the panel.
    fn panel_top(session: &mut Session) -> usize {
        let mut rows = session.page().chunks(1072);
        let top = rows.position(|row| row.iter().all(|&pixel| pixel == 0));
        top.expect("a panel")
    }

    fn parts(session: &Session) -> usize {
        match &session.panel {
            Some(Panel::Definition(definition)) => definition.parts(),
            _ => panic!("no definition is open"),
        }
    }

    #[test]
    fn a_definition_is_shown_over_its_page_and_a_tap_above_the_panel_closes_it() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        session.swipe(NEXT);
        let page = session.page().to_vec();
        // Also in the corner of the bookmarks.
        for close in [(500, 300), (1060, 20)] {
            assert_eq!(session.define(&definition(2)), Answer::Page);
            assert_eq!(parts(&session), 1);
            // As high as its text, and far lower than the highest panel.
            let top = panel_top(&mut session);
            assert!(top > 1100, "{top}");
            let shown = session.page();
            assert!(shown[..top * 1072] == page[..top * 1072] && shown != page);
            assert_eq!(session.tap_at(close), Answer::Flash);
            assert!(session.panel.is_none() && session.page() == page);
        }
    }

    #[test]
    fn a_tap_on_the_panel_of_a_definition_does_nothing() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        session.swipe(NEXT);
        let page = session.page().to_vec();
        // One part, and the second of several, in the highest panel.
        for (lines, turns) in [(2, 0), (60, 1)] {
            session.define(&definition(lines));
            for _ in 0..turns {
                assert_eq!(session.swipe(NEXT), Answer::Page);
            }
            let shown = session.page().to_vec();
            let top = panel_top(&mut session) as i32;
            // Its line, and the corners of the screen.
            for at in [(500, top), (0, 1447), (1071, 1447)] {
                assert_eq!(session.touch(at, at).unwrap(), Answer::Nothing, "{at:?}");
                assert!(session.page() == shown, "{lines} {at:?}");
            }
            assert_eq!(parts(&session) > 1, turns > 0);
            // The row above the panel.
            let above = (500, top - 1);
            assert_eq!(session.touch(above, above).unwrap(), Answer::Flash);
            assert!(session.panel.is_none() && session.page() == page);
        }
    }

    #[test]
    fn swipes_and_page_buttons_turn_the_parts_of_a_long_definition() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        let page = session.page().to_vec();
        assert_eq!(session.define(&definition(60)), Answer::Page);
        let parts = parts(&session);
        assert!(parts > 2, "{parts}");
        let first = session.page().to_vec();
        // Nothing is before the first part.
        assert_eq!(session.swipe(PREVIOUS), Answer::Nothing);
        assert_eq!(session.press(Turn::Previous).unwrap(), Answer::Nothing);
        assert!(session.page() == first);

        assert_eq!(session.swipe(NEXT), Answer::Page);
        let second = session.page().to_vec();
        assert!(second != first);
        assert_eq!(session.press(Turn::Next).unwrap(), Answer::Page);
        assert!(session.page() != second);
        assert_eq!(session.press(Turn::Previous).unwrap(), Answer::Page);
        assert!(session.page() == second);
        // Up, as in a list.
        assert_eq!(session.swipe(((300, 900), (300, 300))), Answer::Page);
        assert_eq!(session.swipe(PREVIOUS), Answer::Page);
        assert_eq!(session.swipe(PREVIOUS), Answer::Page);
        assert!(session.page() == first);

        // Every part is as high as the highest panel, also a last one that is
        // not full.
        for part in 1..parts {
            assert_eq!(panel_top(&mut session), 1448 - 840, "{part}");
            assert_eq!(session.swipe(NEXT), Answer::Page, "{part}");
        }
        assert_eq!(panel_top(&mut session), 1448 - 840);
        let last = session.page().to_vec();
        assert_eq!(session.swipe(NEXT), Answer::Nothing);
        assert_eq!(session.press(Turn::Next).unwrap(), Answer::Nothing);
        assert!(session.page() == last);

        // No page of the book was turned.
        assert_eq!(session.tap_at(OUTSIDE), Answer::Flash);
        assert!(session.page() == page);
    }

    #[test]
    fn a_swipe_keeps_a_definition_of_one_part() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        session.define(&definition(2));
        let shown = session.page().to_vec();
        for swipe in [NEXT, PREVIOUS, ((300, 900), (300, 300))] {
            assert_eq!(session.swipe(swipe), Answer::Nothing);
            assert!(session.page() == shown);
        }
    }

    #[test]
    fn the_count_to_a_flash_starts_again_when_a_definition_leaves() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        for _ in 0..3 {
            session.swipe(NEXT);
        }
        session.define(&definition(300));
        // Its parts are no turns of a page, of which the sixth flashes.
        for _ in 0..7 {
            assert_eq!(session.swipe(NEXT), Answer::Page);
        }
        assert_eq!(session.tap_at(OUTSIDE), Answer::Flash);
        turns_to_a_flash(&mut session);
    }

    #[test]
    fn text_that_cannot_be_read_or_shows_nothing_is_no_definition() {
        let test = Test::new(&[&text(9)]);
        let mut session = open(&test);
        for text in ["<p>The weir", "a < b", "", "<p> </p>"] {
            assert_eq!(session.define(text), Answer::Nothing, "{text}");
            assert!(session.panel.is_none(), "{text}");
        }
    }

    #[test]
    fn the_count_to_a_flash_starts_again_when_a_note_leaves() {
        let (_test, mut session) = open_with_note(290);
        // Four turns, to the file of the note and back.
        for way in [NEXT, PREVIOUS, NEXT, PREVIOUS] {
            assert_eq!(session.swipe(way), Answer::Page);
        }
        assert_eq!(session.tap_at((40, 30)), Answer::Page);
        assert_eq!(session.tap_at((500, 300)), Answer::Flash);
        turns_to_a_flash(&mut session);
        session.swipe(NEXT);
        session.swipe(PREVIOUS);
        assert_eq!(session.tap_at((40, 30)), Answer::Page);
        assert_eq!(session.tap_at((200, 1330)), Answer::Flash);
        // The jump is the flash, and not also a turn that is counted.
        assert_eq!(session.back(), Answer::Page);
        for way in [NEXT, PREVIOUS, NEXT, PREVIOUS] {
            assert_eq!(session.swipe(way), Answer::Page);
        }
        assert_eq!(session.swipe(NEXT), Answer::Flash);
    }

    #[test]
    fn back_to_the_page_that_is_shown_closes_the_menu() {
        let test = Test::new(&[&linked("1#x"), &anchored("x")]);
        let mut session = open(&test);
        session.tap_at((40, 30));
        // The page before, which the jump left, but without a jump.
        while session.item() > 0 {
            session.swipe(PREVIOUS);
        }
        let page = session.page().to_vec();
        session.tap_at(OUTSIDE);
        assert!(session.page() != page);
        assert_eq!(session.tap_at(BACK), Answer::Flash);
        assert!(session.page() == page && !session.can_go_back());
    }

    #[test]
    fn a_note_without_ink_shows_an_empty_panel() {
        // A soft hyphen is text, but nothing is drawn for it.
        let mark = linked("1#n").replace(">go<", "><sup>1</sup><");
        let test = Test::new(&[&mark, "<html><body><p id='n'>&#173;</p></body></html>"]);
        let mut session = open(&test);
        let page = session.page().to_vec();
        assert_eq!(session.tap_at((40, 30)), Answer::Page);
        assert!(session.page() != page);
        assert!(matches!(session.panel, Some(Panel::Note(..))));
        assert_eq!(session.tap_at((500, 300)), Answer::Flash);
        assert!(session.page() == page);
    }

    #[test]
    fn a_link_that_leads_nowhere_opens_the_menu() {
        let test = Test::new(&[&linked("gone")]);
        let mut session = open(&test);
        assert_eq!(session.tap_at((40, 30)), Answer::Page);
        assert!(session.panel.is_some());
    }

    #[test]
    fn the_menu_says_where_the_page_is() {
        let chapter = |title: &str| text(30).replace("<body>", &format!("<body><h1>{title}</h1>"));
        let test = Test::new(&[&chapter("One"), &chapter("Two")]);
        let mut session = open(&test);
        session.tap_at(OUTSIDE);
        assert_eq!(session.info().pages, Pages::Counting);
        assert_eq!(session.info().chapter, "");
        session.work(&mut || false);
        // It stays as it is until it is opened again.
        assert_eq!(session.info().pages, Pages::Counting);
        session.tap_at(OUTSIDE);

        while session.item() == 0 {
            session.swipe(NEXT);
        }
        session.tap_at(OUTSIDE);
        let (info, status) = (session.info(), session.status());
        assert_eq!(info.pages, Pages::Counted(status.page, status.pages));
        assert_eq!(info.chapter, "Two");
        assert_eq!(info.percent, status.page * 100 / status.pages);
        assert!(status.page > 1 && status.page < status.pages);
    }

    /// The chapter in the menu of the page, and the pages left in it.
    fn chapter_in_menu(session: &mut Session) -> (String, Option<usize>) {
        session.tap_at(OUTSIDE);
        let info = session.info();
        let shown = (info.chapter.clone(), info.pages_left);
        session.tap_at(OUTSIDE);
        shown
    }

    #[test]
    fn the_menu_has_the_pages_left_in_the_chapter() {
        // Text before the first chapter, and two chapters.
        let test = Test::new(&[&text(20), &chapters(&[40, 40])]);
        let mut session = open(&test);
        session.work(&mut || false);
        let mut pages = vec![chapter_in_menu(&mut session)];
        while session.swipe(NEXT) != Answer::Nothing {
            pages.push(chapter_in_menu(&mut session));
        }
        for (number, (chapter, left)) in pages.iter().enumerate() {
            let later = pages[number + 1..].iter();
            let same = later.filter(|(title, _)| title == chapter).count();
            let expected = (!chapter.is_empty()).then_some(same);
            assert_eq!(*left, expected, "page {}", number + 1);
        }
        // All three parts have pages before their last one.
        for chapter in ["", "Chapter 0", "Chapter 1"] {
            assert!(pages.iter().filter(|(title, _)| title == chapter).count() > 1);
        }
    }

    #[test]
    fn a_chapter_chosen_on_the_first_page_of_the_next_has_no_pages_left() {
        let test = Test::new(&[&chapters(&[1, 1, 60])]);
        let mut session = open(&test);
        session.work(&mut || false);
        let (chapter, left) = chapter_in_menu(&mut session);
        assert!(chapter == "Chapter 2" && left > Some(0));
        session.tap_at(OUTSIDE);
        session.tap_at(CONTENTS);
        session.tap_at((500, 150));
        let chosen = chapter_in_menu(&mut session);
        assert_eq!(chosen, ("Chapter 0".into(), Some(0)));
    }

    #[test]
    fn a_chosen_chapter_that_moved_to_the_next_page_is_not_on_this_one() {
        let test = Test::new(&[&chapters(&[1, 2, 40])]);
        let mut session = open(&test);
        session.work(&mut || false);
        session.tap_at(OUTSIDE);
        session.tap_at(CONTENTS);
        session.tap_at((500, 150 + 2 * 88));
        assert_eq!(chapter_in_menu(&mut session).0, "Chapter 2");
        let third = session.chapters()[2].place;
        let mut settings = session.reader.settings();
        while session.reader.page_of(third) == Some(1) {
            settings.size += 2;
            session.change(settings, None);
            session.work(&mut || false);
        }
        while session.swipe(PREVIOUS) != Answer::Nothing {}
        assert_eq!(session.status().page, 1);
        assert_eq!(chapter_in_menu(&mut session).0, "Chapter 1");
    }

    #[test]
    fn a_chapter_in_a_last_file_that_shows_nothing_has_the_last_page() {
        let nav = "<html xmlns:epub='http://www.idpf.org/2007/ops'><nav epub:type='toc'><ol>
            <li><a href='0'>One</a></li><li><a href='1'>End</a></li></ol></nav></html>";
        let test = Test::of(TestEpub::guided(&[&text(40), "<html/>"], "", nav));
        let mut session = open(&test);
        session.work(&mut || false);
        let pages = session.status().pages;
        assert!(pages > 2);
        let listed = session.chapters().iter().map(|c| session.listed_page(c));
        assert_eq!(listed.collect::<Vec<_>>(), [Some(1), Some(pages)]);
        // The last page still belongs to the chapter before it.
        let left = Some(pages - 1);
        assert_eq!(chapter_in_menu(&mut session), ("One".into(), left));
    }

    #[test]
    fn the_pages_left_wait_for_the_count() {
        let test = Test::new(&[&chapters(&[40, 40])]);
        let mut session = open(&test);
        session.work(&mut || false);
        session.save().unwrap();
        // With another size the chapters are known, but not the pages.
        let settings = Settings {
            size: 48,
            ..Settings::default()
        };
        let mut session = test.open_as_is(settings).unwrap();
        assert_eq!(chapter_in_menu(&mut session), ("Chapter 0".into(), None));
        session.work(&mut || false);
        assert!(chapter_in_menu(&mut session).1.is_some());
    }

    #[test]
    fn a_book_that_must_not_be_counted_has_a_menu() {
        let test = Test::new(&[&text(30)]);
        let mut session = open(&test);
        session.skip_counting();
        assert!(session.work(&mut || false) && !session.is_counted());
        session.tap_at(OUTSIDE);
        assert_eq!(session.info().pages, Pages::Unknown);
        assert_eq!(session.tap_at(GO_TO_PAGE), Answer::Page);
        assert!(session.info().is_refused);
        // Its chapters are never known, so the bookmarks are there.
        assert!(!session.info().has_contents);
        assert_eq!(session.tap_at(CONTENTS), Answer::Page);
        assert!(matches!(session.panel, Some(Panel::Bookmarks(_))));
    }

    const SETTINGS: (i32, i32) = (750, 1340);
    /// The top of the Text tab without a message, and what is on it.
    const PANEL: usize = 959;
    const LAYOUT_TAB: (i32, i32) = (250, 1020);
    const SMALLER: (i32, i32) = (504, 1124);
    const LARGER: (i32, i32) = (944, 1124);
    const THINNER: (i32, i32) = (504, 1232);
    const THICKER: (i32, i32) = (944, 1232);
    const FONT: (i32, i32) = (724, 1340);
    /// The same of the Layout tab, and a point above it.
    const LAYOUT_PANEL: usize = 807;
    const TEXT_TAB: (i32, i32) = (90, 868);
    const LESS_SPACE: (i32, i32) = (504, 972);
    const MORE_SPACE: (i32, i32) = (944, 972);
    const NARROWER: (i32, i32) = (504, 1080);
    const WIDER: (i32, i32) = (944, 1080);
    const MORE_OFTEN: (i32, i32) = (504, 1188);
    const LESS_OFTEN: (i32, i32) = (944, 1188);
    /// A check box and two words.
    const JUSTIFIED: (i32, i32) = (70, 1296);
    const HYPHENATION: (i32, i32) = (500, 1296);
    const PROGRESS_BAR: (i32, i32) = (900, 1296);
    const ABOVE_LAYOUT: (i32, i32) = (500, 500);

    /// The two squares that turn a list.
    const BEFORE: (i32, i32) = (92, 1340);
    const AFTER: (i32, i32) = (321, 1340);

    /// A row of the font list.
    fn font_row(number: i32) -> (i32, i32) {
        (500, 150 + number * 88)
    }

    /// The pixels of the page above the Text panel.
    fn above_panel(session: &mut Session) -> Vec<u8> {
        session.page()[..PANEL * 1072].to_vec()
    }

    fn open_text(session: &mut Session) {
        session.tap_at(OUTSIDE);
        assert_eq!(session.tap_at(SETTINGS), Answer::Page);
        assert!(is_text(session));
    }

    fn is_text(session: &Session) -> bool {
        matches!(session.panel, Some(Panel::Look(look::Info::Text { .. })))
    }

    fn is_layout(session: &Session) -> bool {
        matches!(session.panel, Some(Panel::Look(look::Info::Layout)))
    }

    fn open_layout(session: &mut Session) {
        open_text(session);
        assert_eq!(session.tap_at(LAYOUT_TAB), Answer::Page);
        assert!(is_layout(session));
    }

    #[test]
    fn the_tabs_of_the_settings_lead_to_each_other_and_done_closes_them() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        session.swipe(NEXT);
        let page = session.page().to_vec();
        open_text(&mut session);
        let text = session.page().to_vec();
        // The chosen tab.
        assert_eq!(session.tap_at((90, 1020)), Answer::Nothing);
        session.tap_at(LAYOUT_TAB);
        let layout = session.page().to_vec();
        assert_eq!(session.tap_at((250, 868)), Answer::Nothing);
        assert_eq!(session.tap_at(TEXT_TAB), Answer::Page);
        assert!(is_text(&session) && session.page() == text);
        session.tap_at(LAYOUT_TAB);
        assert!(is_layout(&session) && session.page() == layout);

        // "Done" of the Layout tab, and that of the Text tab.
        assert_eq!(session.tap_at((924, 858)), Answer::Flash);
        assert!(session.panel.is_none() && session.page() == page);
        open_text(&mut session);
        assert_eq!(session.tap_at((924, 1010)), Answer::Flash);
        assert!(session.panel.is_none() && session.page() == page);
    }

    #[test]
    fn the_text_panel_changes_the_look_and_shows_it_above() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        session.swipe(NEXT);
        let page = session.page().to_vec();
        open_text(&mut session);
        assert!(above_panel(&mut session) == page[..PANEL * 1072]);
        for (button, size, thickness) in [
            (LARGER, 40, 1),
            (THICKER, 40, 2),
            (SMALLER, 38, 2),
            (THINNER, 38, 1),
        ] {
            let before = above_panel(&mut session);
            assert_eq!(session.tap_at(button), Answer::Page);
            let settings = session.reader.settings();
            assert_eq!((settings.size, settings.thickness), (size, thickness));
            assert!(above_panel(&mut session) != before);
        }
        // On the value between two buttons nothing happens.
        assert_eq!(session.tap_at((724, 1124)), Answer::Nothing);
        assert_eq!(session.tap_at(OUTSIDE), Answer::Flash);
        assert!(session.panel.is_none() && session.page() == page);

        open_text(&mut session);
        assert_eq!(session.swipe(NEXT), Answer::Flash);
        assert!(session.panel.is_none() && session.page() == page);
    }

    #[test]
    fn a_button_at_an_end_does_nothing() {
        let test = Test::new(&[&text(9)]);
        let lowest = Settings {
            size: 25,
            thickness: 0,
            line_spacing: 90,
            margins: Margins::around(16),
            turns_per_flash: 1,
            ..Settings::default()
        };
        let highest = Settings {
            size: 71,
            thickness: 6,
            line_spacing: 170,
            margins: Margins::around(80),
            turns_per_flash: 20,
            ..Settings::default()
        };
        let down = [LESS_SPACE, NARROWER, MORE_OFTEN];
        let up = [MORE_SPACE, WIDER, LESS_OFTEN];
        for (settings, still_text, still, moving_text, moving) in [
            (lowest, [SMALLER, THINNER], down, [LARGER, THICKER], up),
            (highest, [LARGER, THICKER], up, [SMALLER, THINNER], down),
        ] {
            for (is_text, still, moving) in [
                (true, &still_text[..], &moving_text[..]),
                (false, &still[..], &moving[..]),
            ] {
                let mut session = test.open_as_is(settings).unwrap();
                match is_text {
                    true => open_text(&mut session),
                    false => open_layout(&mut session),
                }
                for &button in still {
                    assert_eq!(session.tap_at(button), Answer::Nothing);
                }
                assert_eq!(session.reader.settings(), settings);
                for &button in moving {
                    assert_eq!(session.tap_at(button), Answer::Page);
                }
            }
        }
    }

    #[test]
    fn the_layout_panel_changes_the_look_and_shows_it_above() {
        // Long words that are hyphenated, in lines of several lengths.
        let words = "Extraordinarily uncharacteristic misunderstandings, notwithstanding \
                     their incomprehensibility, straightforwardly disappear. ";
        let body = format!("<p>{}</p>", words.repeat(3)).repeat(20);
        let test = Test::new(&[&format!("<html><body>{body}</body></html>")]);
        let mut session = open(&test);
        session.swipe(NEXT);
        let page = session.page().to_vec();
        open_layout(&mut session);
        let above = |session: &mut Session| session.page()[..LAYOUT_PANEL * 1072].to_vec();
        assert!(above(&mut session) == page[..LAYOUT_PANEL * 1072]);
        let taps = [
            (MORE_SPACE, LESS_SPACE),
            (WIDER, NARROWER),
            (JUSTIFIED, JUSTIFIED),
            (HYPHENATION, HYPHENATION),
        ];
        for (there, back) in taps {
            let before = (above(&mut session), session.reader.settings());
            assert_eq!(session.tap_at(there), Answer::Page);
            assert!(session.reader.settings() != before.1);
            assert!(above(&mut session) != before.0);
            assert_eq!(session.tap_at(back), Answer::Page);
            assert_eq!(session.reader.settings(), before.1);
            assert!(above(&mut session) == before.0);
        }
        // On the value between two buttons nothing happens.
        assert_eq!(session.tap_at((724, 972)), Answer::Nothing);
        assert_eq!(session.tap_at(ABOVE_LAYOUT), Answer::Flash);
        assert!(session.panel.is_none() && session.page() == page);

        open_layout(&mut session);
        assert_eq!(session.swipe(NEXT), Answer::Flash);
        assert!(session.panel.is_none() && session.page() == page);
    }

    #[test]
    fn the_progress_box_goes_and_comes_back_with_the_panel_open() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        session.swipe(NEXT);
        let page = session.page().to_vec();
        open_layout(&mut session);
        let with_box = session.page().to_vec();
        // The panel ends where the box starts.
        let below = 1422 * 1072;
        assert!(with_box[below..] == page[below..]);

        assert_eq!(session.tap_at(PROGRESS_BAR), Answer::Page);
        assert_eq!(session.reader.settings().strip, 0);
        // Without the box, nothing of the page is left below the panel.
        assert!(session.page()[below..].iter().all(|&pixel| pixel == 255));
        // The menu too.
        assert_eq!(session.tap_at(ABOVE_LAYOUT), Answer::Flash);
        session.tap_at(OUTSIDE);
        assert!(session.page()[below..].iter().all(|&pixel| pixel == 255));
        session.tap_at(OUTSIDE);

        // The button has not moved.
        open_layout(&mut session);
        assert_eq!(session.tap_at(PROGRESS_BAR), Answer::Page);
        assert!(session.page() == with_box);
        session.tap_at(ABOVE_LAYOUT);
        assert!(session.page() == page);
    }

    #[test]
    fn the_text_gets_the_room_of_the_progress_box() {
        // One paragraph, so that a page is full to its last line.
        let body = format!("<p>{}</p>", "word ".repeat(20000));
        let test = Test::new(&[&format!("<html><body>{body}</body></html>")]);
        // At the default spacing the box and its space are less than a line.
        // At this one a page gets a line more.
        let settings = Settings {
            line_spacing: 115,
            ..Settings::default()
        };
        let mut session = test.open_as_is(settings).unwrap();
        session.work(&mut || false);
        let pages = session.status().pages;
        open_layout(&mut session);
        session.tap_at(PROGRESS_BAR);
        session.tap_at(ABOVE_LAYOUT);
        session.work(&mut || false);
        assert!(session.status().pages < pages);
    }

    #[test]
    fn thickness_and_the_count_to_a_flash_need_no_new_page_count() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        session.work(&mut || false);
        let status = session.status();
        open_text(&mut session);
        assert_eq!(session.tap_at(THICKER), Answer::Page);
        assert!(session.is_counted());
        session.tap_at(OUTSIDE);
        open_layout(&mut session);
        assert_eq!(session.tap_at(MORE_OFTEN), Answer::Page);
        assert!(session.is_counted());
        assert_eq!(session.status(), status);
    }

    #[test]
    fn the_flash_comes_as_often_as_the_user_chose() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        for (button, taps, turns) in [(MORE_OFTEN, 3, 3), (MORE_OFTEN, 2, 1), (LESS_OFTEN, 7, 8)] {
            open_layout(&mut session);
            for _ in 0..taps {
                assert_eq!(session.tap_at(button), Answer::Page);
            }
            assert_eq!(session.tap_at(ABOVE_LAYOUT), Answer::Flash);
            for way in [NEXT, PREVIOUS] {
                for turn in 1..turns {
                    assert_eq!(session.swipe(way), Answer::Page, "{turns}: {turn}");
                }
                assert_eq!(session.swipe(way), Answer::Flash, "{turns}");
            }
        }
    }

    #[test]
    fn the_pages_are_counted_again_after_a_change() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        session.work(&mut || false);
        let pages = session.status().pages;
        open_text(&mut session);
        for _ in 0..6 {
            session.tap_at(LARGER);
        }
        assert!(!session.is_counted() && !session.status().is_exact);
        session.tap_at(OUTSIDE);
        session.tap_at(OUTSIDE);
        assert_eq!(session.info().pages, Pages::Counting);
        session.tap_at(OUTSIDE);
        assert!(session.work(&mut || false) && session.is_counted());
        assert!(session.status().pages > pages);
        // The earlier look is still known.
        open_text(&mut session);
        for _ in 0..6 {
            session.tap_at(SMALLER);
        }
        assert!(session.is_counted());
        assert_eq!(session.status().pages, pages);
    }

    #[test]
    fn a_font_is_chosen_in_the_list_and_kept() {
        let test = Test::new(&[&text(90)]);
        let [upright, italic] = LITERATA.map(|font| renamed(font, "Literata", "Otherata"));
        test.add_font("upright.ttf", &upright);
        test.add_font("italic.ttf", &italic);
        let mut session = open(&test);
        test.keep_choices(&mut session);
        session.swipe(NEXT);
        let (place, page) = (session.reader.place(), session.page().to_vec());

        open_text(&mut session);
        assert_eq!(session.tap_at(FONT), Answer::Page);
        let Some(Panel::Fonts(_, names, _)) = &session.panel else {
            panic!("no list of fonts");
        };
        assert_eq!(names, &["Amaron", "Literata", "Source Serif 4", "Otherata"]);
        // Below the last row.
        assert_eq!(session.tap_at(font_row(8)), Answer::Nothing);
        assert_eq!(session.tap_at(font_row(3)), Answer::Flash);
        assert!(matches!(
            &session.panel,
            Some(Panel::Look(look::Info::Text { font, .. })) if font == "Otherata"
        ));
        assert!(above_panel(&mut session) != page[..PANEL * 1072]);
        let written = std::fs::read_to_string(test.choices()).unwrap();
        assert!(written.starts_with("font = Otherata\nsize pt = 9\n"));
        assert!(session.take_problem().is_none());

        // And back, to the same page.
        session.tap_at(FONT);
        session.tap_at(font_row(0));
        assert_eq!(session.tap_at(OUTSIDE), Answer::Flash);
        assert_eq!(session.reader.place(), place);
        assert!(session.page() == page);
    }

    #[test]
    fn the_list_of_fonts_reads_the_own_fonts_folder() {
        let test = Test::new(&[&text(90)]);
        let [upright, italic] = LITERATA.map(|font| renamed(font, "Literata", "Otherata"));
        test.add_font("upright.ttf", &upright);
        test.add_font("italic.ttf", &italic);
        let mut session = open(&test);
        test.keep_choices(&mut session);
        open_text(&mut session);
        session.tap_at(FONT);
        let own = session.page().to_vec();
        session.tap_at(CLOSE);

        // Damaged, so that its name is in Amaron.
        test.add_font("upright.ttf", &with_glyphs(&upright, None));
        session.tap_at(FONT);
        assert!(session.page() != own);
    }

    #[test]
    fn the_own_fonts_folder_is_searched_once_for_an_open_list() {
        let test = Test::new(&[&text(90)]);
        // With the built-in ones, one more family than a screen has rows. The
        // first own one does not look like Amaron.
        let [upright, italic] = LITERATA.map(|font| renamed(font, "Literata", "Aiterata"));
        test.add_font("upright.ttf", &upright);
        test.add_font("italic.ttf", &italic);
        for number in 0..10 {
            for (style, font) in AMARON.iter().enumerate() {
                let font = renamed(font, "Amaron", &format!("Ownf{number:02}"));
                test.add_font(&format!("{number}-{style}.ttf"), &font);
            }
        }
        let mut session = open(&test);
        test.keep_choices(&mut session);
        open_text(&mut session);
        session.tap_at(FONT);
        let first = session.page().to_vec();
        assert_eq!(session.tap_at(AFTER), Answer::Page);
        assert!(session.page() != first);

        std::fs::remove_dir_all(test.choices().with_file_name("fonts")).unwrap();
        assert_eq!(session.tap_at(BEFORE), Answer::Page);
        assert!(session.page() == first);
    }

    /// A book with text in a family that it carries, which is this file.
    fn book_with_fonts(font: &[u8]) -> Test {
        let css = "@font-face { font-family: one; src: url(r.ttf) } p { font-family: one }";
        let link = "<link rel='stylesheet' href='css/a.css'/>";
        let paragraph = "<p>The river ran slowly past the old mill.</p>";
        let body = format!("{link}{}", paragraph.repeat(90));
        let files: [(&str, &[u8]); 2] = [
            ("OEBPS/css/a.css", css.as_bytes()),
            ("OEBPS/css/r.ttf", font),
        ];
        Test::of(TestEpub::identified("", &body, &files))
    }

    /// The Text panel names this font, and says that another one is unreadable.
    fn names_font(session: &Session, shown: &str, unreadable: Option<&str>) -> bool {
        matches!(
            &session.panel,
            Some(Panel::Look(look::Info::Text { font, unreadable: other }))
                if font == shown && other.as_deref() == unreadable
        )
    }

    #[test]
    fn the_fonts_of_a_book_are_chosen_for_that_book_and_kept() {
        let test = book_with_fonts(LITERATA[0]);
        let file = test.choices().with_file_name("book-fonts");
        let mut session = open(&test);
        test.keep_choices(&mut session);
        session.swipe(NEXT);
        let (place, page) = (session.place(), session.page().to_vec());

        open_text(&mut session);
        session.tap_at(FONT);
        let Some(Panel::Fonts(_, names, _)) = &session.panel else {
            panic!("no list of fonts");
        };
        let entry = "Book\u{2019}s fonts";
        assert_eq!(names, &[entry, "Amaron", "Literata", "Source Serif 4"]);
        assert_eq!(session.tap_at(font_row(0)), Answer::Flash);
        assert!(names_font(&session, BOOK_FONTS, None));
        assert!(!file.exists(), "the page is not drawn");
        let of_book = above_panel(&mut session);
        assert!(of_book != page[..PANEL * 1072]);
        let kept = format!("{}\n", session.book);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), kept);
        let written = std::fs::read_to_string(test.choices()).unwrap();
        assert!(written.starts_with("font = Amaron\n"));
        session.save().unwrap();

        let mut session = open(&test);
        test.keep_choices(&mut session);
        assert_eq!((session.font(), session.place()), (BOOK_FONTS, place));
        assert!(above_panel(&mut session) == of_book);
        // Another font for this book is the user's font for all.
        open_text(&mut session);
        session.tap_at(FONT);
        session.tap_at(font_row(1));
        assert!(names_font(&session, "Amaron", None));
        session.tap_at(OUTSIDE);
        assert!(session.page() == page);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "");
    }

    #[test]
    fn unreadable_fonts_of_a_book_leave_the_page_and_are_named() {
        let test = book_with_fonts(b"no font at all");
        let file = test.choices().with_file_name("book-fonts");
        let why = "OEBPS/css/r.ttf is broken";
        let mut session = open(&test);
        test.keep_choices(&mut session);
        let page = session.page().to_vec();
        open_text(&mut session);
        session.tap_at(FONT);
        assert_eq!(session.tap_at(font_row(0)), Answer::Flash);
        assert!(names_font(&session, "Amaron", Some(BOOK_FONTS)));
        assert_eq!(session.take_problem().as_deref(), Some(why));
        session.tap_at(OUTSIDE);
        assert!(session.page() == page);
        assert!(!file.exists());
    }

    #[test]
    fn a_family_that_cannot_be_read_leaves_the_page_and_is_named() {
        let test = Test::new(&[&text(90)]);
        for (style, font) in AMARON.iter().enumerate() {
            let font = renamed(font, "Amaron", "Broken");
            // A copy that was broken off.
            let end = font.len() - if style == 2 { 100 } else { 0 };
            test.add_font(&format!("{style}.ttf"), &font[..end]);
        }
        let mut session = open(&test);
        test.keep_choices(&mut session);
        let page = session.page().to_vec();
        open_text(&mut session);
        session.tap_at(FONT);
        assert_eq!(session.tap_at(font_row(3)), Answer::Flash);
        assert!(matches!(
            &session.panel,
            Some(Panel::Look(look::Info::Text { font, unreadable }))
                if font == "Amaron" && unreadable.as_deref() == Some("Broken")
        ));
        // The panel is higher by the line that says so.
        let top = 895 * 1072;
        assert!(session.page()[..top] == page[..top]);
        assert!(
            session
                .take_problem()
                .unwrap()
                .ends_with("2.ttf is cut off")
        );
        assert!(session.take_problem().is_none());
        assert!(!test.choices().exists());
        // The line is gone after the next button.
        session.tap_at(LARGER);
        assert!(matches!(
            session.panel,
            Some(Panel::Look(look::Info::Text {
                unreadable: None,
                ..
            }))
        ));
    }

    #[test]
    fn the_font_list_has_several_screens_and_can_be_left() {
        let test = Test::new(&[&text(90)]);
        for family in 10..21 {
            for (style, font) in AMARON.iter().enumerate() {
                let font = renamed(font, "Amaron", &format!("Own_{family}"));
                test.add_font(&format!("{family}-{style}.ttf"), &font);
            }
        }
        let mut session = open(&test);
        test.keep_choices(&mut session);
        let page = session.page().to_vec();
        open_text(&mut session);
        session.tap_at(FONT);
        let first = session.page().to_vec();
        assert_eq!(session.swipe(PREVIOUS), Answer::Nothing);
        assert_eq!(session.swipe(NEXT), Answer::Page);
        assert!(session.page() != first);
        assert_eq!(session.swipe(NEXT), Answer::Nothing);
        assert_eq!(session.tap_at(BEFORE), Answer::Page);
        assert!(session.page() == first);
        assert_eq!(session.tap_at(CLOSE), Answer::Flash);
        assert!(matches!(session.panel, Some(Panel::Look(_))));
        assert!(above_panel(&mut session) == page[..PANEL * 1072]);
        assert!(!test.choices().exists());
    }

    #[test]
    fn the_contents_and_their_page_numbers_work_after_a_change() {
        let test = Test::new(&[&chapters(&[30, 30, 30])]);
        let mut session = open(&test);
        session.work(&mut || false);
        session.go_to(session.chapters()[2].place);
        open_text(&mut session);
        session.tap_at(LARGER);
        session.tap_at(OUTSIDE);
        session.work(&mut || false);
        let number = session.page_of(session.chapters()[1].place).unwrap();
        session.tap_at(OUTSIDE);
        session.tap_at(CONTENTS);
        assert_eq!(session.tap_at(font_row(1)), Answer::Flash);
        assert_eq!(session.status().page, number);
    }

    #[test]
    fn a_chosen_chapter_stays_on_the_page_when_the_size_changes() {
        let test = Test::new(&[&chapters(&[20, 40, 40])]);
        let mut in_the_middle = 0;
        for button in [LARGER, SMALLER] {
            for size in [35, 38, 40, 42, 46] {
                let settings = Settings {
                    size,
                    ..Settings::default()
                };
                let mut session = test.open_as_is(settings).unwrap();
                session.work(&mut || false);
                let heading = session.chapters()[1].place;
                session.tap_at(OUTSIDE);
                session.tap_at(CONTENTS);
                assert_eq!(session.tap_at(font_row(1)), Answer::Flash);
                in_the_middle += usize::from(session.reader.place() < heading);
                open_text(&mut session);
                for step in 1..=4 {
                    assert_eq!(session.tap_at(button), Answer::Page);
                    assert!(session.reader.shows(heading), "{size}, step {step}");
                    assert_eq!(session.current_chapter(), Some(1));
                }
            }
        }
        assert!(in_the_middle >= 8, "{in_the_middle}");
    }

    /// Chooses the second of two chapters on the shown page, after a jump to the
    /// first one or a turn to the page, and changes the size.
    fn choose_on_the_shown_page(is_after_jump: bool) {
        let test = Test::new(&[&chapters(&[20, 1, 40])]);
        let mut on_one_page = 0;
        for size in 30..=46 {
            let settings = Settings {
                size,
                ..Settings::default()
            };
            let mut session = test.open_as_is(settings).unwrap();
            session.work(&mut || false);
            let [first, second] = [1, 2].map(|number| session.chapters()[number].place);
            let page = session.page_of(first).unwrap();
            if session.page_of(second) != Some(page) {
                continue;
            }
            on_one_page += 1;
            if is_after_jump {
                session.go_to(first);
            } else {
                session.go_to_page(page - 1);
                session.swipe(NEXT);
            }
            assert_eq!(session.status().page, page);
            let jumps = session.jumps.len();
            session.tap_at(OUTSIDE);
            session.tap_at(CONTENTS);
            assert_eq!(session.tap_at(font_row(2)), Answer::Flash);
            assert_eq!((session.status().page, session.jumps.len()), (page, jumps));
            open_text(&mut session);
            for step in 1..=8 {
                assert_eq!(session.tap_at(LARGER), Answer::Page);
                assert!(session.reader.shows(second), "{size}, step {step}");
            }
            session.save().unwrap();
            let file = test.choices().with_file_name("places");
            let saved = crate::places::read(&file, &session.book);
            assert_eq!(saved, Some(second));
            // The next session opens the book at its start again.
            std::fs::remove_file(file).unwrap();
        }
        assert!(on_one_page >= 8, "{on_one_page}");
    }

    #[test]
    fn a_second_chapter_chosen_on_the_page_of_a_jump_stays_in_other_sizes() {
        choose_on_the_shown_page(true);
    }

    #[test]
    fn a_chapter_chosen_on_the_page_of_a_turn_stays_in_other_sizes() {
        choose_on_the_shown_page(false);
    }

    /// A file with chapters that have so many paragraphs each.
    fn chapters(paragraphs: &[usize]) -> String {
        let chapter = |(number, &count): (usize, &usize)| {
            let text = text(count).replace("<html><body>", "");
            let text = text.replace("</body></html>", "");
            format!("<h1>Chapter {number}</h1>{text}")
        };
        let all: String = paragraphs.iter().enumerate().map(chapter).collect();
        format!("<html><body>{all}</body></html>")
    }

    #[test]
    fn a_tap_in_the_contents_goes_to_the_chapter() {
        // The first three chapters are on one page.
        let test = Test::new(&[&chapters(&[1, 1, 60, 60])]);
        let mut session = open(&test);
        session.work(&mut || false);
        let title = |session: &mut Session| {
            session.tap_at(OUTSIDE);
            let title = session.info().chapter.clone();
            session.tap_at(OUTSIDE);
            title
        };
        assert_eq!(title(&mut session), "Chapter 2");
        for row in [3, 1, 0] {
            session.tap_at(OUTSIDE);
            assert_eq!(session.tap_at(CONTENTS), Answer::Page);
            assert_eq!(session.tap_at((500, 150 + row * 88)), Answer::Flash);
            assert!(session.panel.is_none());
            // The one that was chosen, although others start on the page.
            assert_eq!(title(&mut session), format!("Chapter {row}"));
        }
        // The last choice was on the same page, and is no jump.
        assert_eq!(session.status().page, 1);
        session.back();
        assert!(session.status().page > 1);
        session.back();
        assert!(!session.can_go_back());
        session.swipe(NEXT);
        assert_eq!(title(&mut session), "Chapter 2");
    }

    #[test]
    fn swipes_and_buttons_turn_the_contents() {
        let test = Test::new(&[&chapters(&[4; 30])]);
        let mut session = open(&test);
        session.work(&mut || false);
        session.go_to(session.chapters()[14].place);
        let page = session.page().to_vec();
        session.tap_at(OUTSIDE);
        // Opened at the second of three screens, with the current chapter.
        session.tap_at(CONTENTS);
        let second = session.page().to_vec();
        let (up, down) = (((300, 900), (300, 300)), ((300, 300), (300, 900)));
        for (back, forth) in [(PREVIOUS, NEXT), (down, up)] {
            assert_eq!(session.swipe(back), Answer::Page);
            assert!(session.page() != second);
            assert_eq!(session.swipe(back), Answer::Nothing);
            assert_eq!(session.swipe(forth), Answer::Page);
            assert!(session.page() == second);
        }
        assert_eq!(session.tap_at(AFTER), Answer::Page);
        assert_eq!(session.swipe(NEXT), Answer::Nothing);
        assert_eq!(session.tap_at(BEFORE), Answer::Page);
        assert!(session.page() == second);
        assert_eq!(session.tap_at(CLOSE), Answer::Flash);
        assert!(session.panel.is_none() && session.page() == page);
    }

    #[test]
    fn a_narrow_screen_turns_the_contents_by_swipes_and_buttons() {
        let test = Test::new(&[&chapters(&[4; 30])]);
        let mut settings = Settings::default();
        (settings.screen.width, settings.screen.height) = (788, 1576);
        let mut session = test.open_as_is(settings).unwrap();
        session.work(&mut || false);
        session.tap_at((400, 300));
        session.tap_at((70, 1460));
        assert!(matches!(session.panel, Some(Panel::Contents(_))));
        let first = session.page().to_vec();
        assert_eq!(session.swipe(NEXT), Answer::Page);
        let second = session.page().to_vec();
        assert!(second != first);
        assert_eq!(session.tap_at((68, 1468)), Answer::Page);
        assert!(session.page() == first);
        assert_eq!(session.tap_at((297, 1468)), Answer::Page);
        assert!(session.page() == second);
    }

    #[test]
    fn a_book_without_chapters_has_no_contents_once_that_is_known() {
        let test = Test::new(&[&text(30)]);
        let mut session = open(&test);
        session.tap_at(OUTSIDE);
        assert!(session.info().has_contents);
        session.work(&mut || false);
        assert_eq!(session.tap_at(CONTENTS), Answer::Page);
        assert!(!session.info().has_contents && session.info().is_refused);
    }

    #[test]
    fn goes_to_a_typed_page_and_back() {
        let test = Test::new(&[&text(130), &text(130)]);
        let mut session = open(&test);
        session.work(&mut || false);
        assert_eq!(session.status().pages, 30);
        session.swipe(NEXT);
        session.type_page(&[2, 0]);
        let start = session.page().to_vec();
        assert_eq!(session.tap_at(GO), Answer::Flash);
        assert!(session.panel.is_none() && session.page() != start);
        assert_eq!(session.status().page, 20);
        session.tap_at(OUTSIDE);
        session.tap_at(BACK);
        assert_eq!(session.status().page, 2);

        // The page that is shown already.
        session.type_page(&[2]);
        assert_eq!(session.tap_at(GO), Answer::Flash);
        assert!(session.panel.is_none() && !session.can_go_back());
    }

    #[test]
    fn the_pad_refuses_other_numbers_and_goes_away() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        session.work(&mut || false);
        let page = session.page().to_vec();
        for digits in [&[][..], &[9, 9]] {
            session.type_page(digits);
            assert_eq!(session.tap_at(GO), Answer::Page);
            assert!(matches!(session.panel, Some(Panel::Pad(_))));
            // Between two keys, and on a key that changes nothing.
            assert_eq!(session.tap_at((368, 1330)), Answer::Nothing);
            if digits.is_empty() {
                assert_eq!(session.tap_at((200, 1330)), Answer::Nothing);
            }
            assert_eq!(session.tap_at(CANCEL), Answer::Flash);
            assert!(session.panel.is_none() && session.page() == page);
        }
        session.type_page(&[]);
        assert_eq!(session.tap_at((500, 300)), Answer::Flash);
        assert!(session.panel.is_none());
        session.type_page(&[]);
        assert_eq!(session.swipe(NEXT), Answer::Flash);
        assert!(session.panel.is_none() && session.page() == page);
    }

    #[test]
    fn going_to_a_page_waits_for_the_count() {
        let test = Test::new(&[&text(200)]);
        let mut session = open(&test);
        session.tap_at(OUTSIDE);
        for _ in 0..2 {
            assert_eq!(session.tap_at(GO_TO_PAGE), Answer::Page);
            assert!(session.info().is_refused);
        }
        session.work(&mut || false);
        assert_eq!(session.tap_at(GO_TO_PAGE), Answer::Page);
        assert!(matches!(session.panel, Some(Panel::Pad(_))));
    }

    #[test]
    fn the_place_is_saved_with_a_panel_open() {
        let test = Test::new(&[&text(90)]);
        let mut session = open(&test);
        session.swipe(NEXT);
        let page = session.page().to_vec();
        session.tap_at(OUTSIDE);
        session.save().unwrap();
        // After sleep the menu is still there.
        assert_eq!(session.tap_at(OUTSIDE), Answer::Flash);
        assert!(session.page() == page);
        assert!(open(&test).page() == page);
    }
}
