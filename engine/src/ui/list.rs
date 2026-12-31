//! A list over all of the page: the contents of the book, its bookmarks, the
//! matches of a search, or the font families. It is as many screens long as it
//! needs, and only one of them is prepared at a time.

use crate::chapters::Chapter;
use crate::layout::Area;
use crate::places::Bookmark;
use crate::reader::{Place, Turn};
use crate::search::Found;
use crate::settings::Settings;
use crate::ui::head::{self, Tabs};
use crate::ui::{
    self, AFTER, Align, BEFORE, BOLD, BUTTON_BASELINE, BUTTON_HEIGHT, Button, Canvas, Label, Style,
    WORDS, words,
};

/// The rows on one screen.
const ROWS: usize = 13;
/// The look, in pixels. The rows start below the head.
const ROW: u16 = 88;
/// From the top of a row to its baseline.
const ROW_BASELINE: u16 = 56;
/// The current chapter, match or family is bold, with a black bar of this width
/// at the edge of the screen.
const CURRENT_BAR: u16 = 10;
/// At the end of each row.
const LINE: u16 = 1;
/// The button for a new search.
const NEW_SEARCH_WIDTH: u16 = 220;
/// The count, such as "1 of 5", has this space from the two buttons that turn
/// the list, and so much room with one digit on each side and for each further
/// one.
const COUNT_GAP: u16 = 28;
const COUNT_WIDTH: u16 = 85;
const DIGIT_WIDTH: u16 = 20;
/// Each level starts this much farther right, up to the deepest one that is
/// told from the others.
const INDENT: u16 = 40;
const DEEPEST: u8 = 4;
/// What the page number takes from the title.
const NUMBER_WIDTH: u16 = 130;
/// The baselines of a row with a second line, which says more about it.
const UPPER_BASELINE: u16 = 40;
const LOWER_BASELINE: u16 = 74;
const BELOW: Style = Style {
    size: 28,
    weight: 400,
};

const TABS: [Label; 2] = [head::CONTENTS, head::BOOKMARKS];
const BOOKMARKS_ALONE: [Label; 1] = [head::BOOKMARKS];

/// One screen of a list.
pub struct List {
    head: Head,
    /// The words of the button that leaves the list.
    close: &'static str,
    screen: usize,
    screens: usize,
    rows: Vec<Row>,
}

enum Head {
    /// The contents and the bookmarks.
    Tabs(Tabs),
    Title(&'static str),
    /// The title of the matches, with the button for a new search.
    Matches(&'static str),
}

struct Row {
    title: String,
    /// The depth below the outermost chapters of the book.
    level: u8,
    /// None if the pages are not counted, and in a list without page numbers.
    page: Option<usize>,
    /// The chapter of a bookmark or a match.
    below: Option<String>,
    is_current: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// The number of a row in the whole list, counted from 0.
    Row(usize),
    /// The number of a screen of the list.
    Screen(usize),
    /// To the other list, or to a new search.
    Other,
    Close,
}

impl List {
    /// The screen of the contents with this number, counted from 0.
    pub fn contents(
        chapters: &[Chapter],
        screen: usize,
        current: Option<usize>,
        page_of: impl Fn(&Chapter) -> Option<usize>,
    ) -> Self {
        let outermost = chapters.iter().map(|chapter| chapter.level).min();
        let numbered = chapters.iter().enumerate();
        let rows = numbered.skip(screen * ROWS).take(ROWS);
        let rows = rows.map(|(number, chapter)| Row {
            title: chapter.title.clone(),
            level: chapter.level - outermost.unwrap_or(0),
            page: page_of(chapter),
            below: None,
            is_current: current == Some(number),
        });
        List {
            head: Head::Tabs(Tabs {
                labels: &TABS,
                chosen: 0,
            }),
            close: "Close",
            screen,
            screens: chapters.len().div_ceil(ROWS),
            rows: rows.collect(),
        }
    }

    /// The screen of the font families with this number, with the one that
    /// is shown marked.
    pub fn fonts(names: &[String], screen: usize, shown: &str) -> Self {
        let rows = names.iter().skip(screen * ROWS).take(ROWS);
        let rows = rows.map(|name| Row {
            title: name.clone(),
            level: 0,
            page: None,
            below: None,
            is_current: name == shown,
        });
        List {
            head: Head::Title("Fonts"),
            close: "Cancel",
            screen,
            screens: names.len().div_ceil(ROWS),
            rows: rows.collect(),
        }
    }

    /// The screen of the bookmarks with this number. `about` gives the page
    /// number and the chapter of a place. A book with contents has a tab for
    /// them.
    pub fn bookmarks(
        bookmarks: &[Bookmark],
        screen: usize,
        has_contents: bool,
        about: impl Fn(Place) -> (Option<usize>, Option<String>),
    ) -> Self {
        let rows = bookmarks.iter().skip(screen * ROWS).take(ROWS);
        let rows = rows.map(|bookmark| {
            let (page, chapter) = about(bookmark.place);
            Row {
                title: bookmark.words.clone(),
                level: 0,
                page,
                below: chapter,
                is_current: false,
            }
        });
        List {
            head: Head::Tabs(match has_contents {
                true => Tabs {
                    labels: &TABS,
                    chosen: 1,
                },
                false => Tabs {
                    labels: &BOOKMARKS_ALONE,
                    chosen: 0,
                },
            }),
            close: "Close",
            screen,
            screens: bookmarks.len().div_ceil(ROWS),
            rows: rows.collect(),
        }
    }

    /// The screen of the matches with this number, with the one that was last
    /// gone to marked. `about` is as for the bookmarks.
    pub fn matches(
        found: &Found,
        screen: usize,
        current: Option<usize>,
        about: impl Fn(Place) -> (Option<usize>, Option<String>),
    ) -> Self {
        let numbered = found.matches.iter().enumerate();
        let rows = numbered.skip(screen * ROWS).take(ROWS);
        let rows = rows.map(|(number, found)| {
            let (page, chapter) = about(found.place);
            Row {
                title: found.words.clone(),
                level: 0,
                page,
                below: chapter,
                is_current: current == Some(number),
            }
        });
        List {
            head: Head::Matches(match (found.is_similar, found.is_cut) {
                (false, false) => "Matches",
                (false, true) => "First 100 matches",
                (true, false) => "No exact match. Similar:",
                (true, true) => "First 100 similar matches",
            }),
            close: "Close",
            screen,
            screens: found.matches.len().div_ceil(ROWS),
            rows: rows.collect(),
        }
    }

    /// The screen that has a row.
    pub fn screen_of(row: usize) -> usize {
        row / ROWS
    }

    /// The screen after or before this one, if there is one.
    pub fn beside(&self, turn: Turn) -> Option<usize> {
        match turn {
            Turn::Next => self.next(),
            Turn::Previous => self.previous(),
        }
    }

    fn next(&self) -> Option<usize> {
        Some(self.screen + 1).filter(|&next| next < self.screens)
    }

    fn previous(&self) -> Option<usize> {
        self.screen.checked_sub(1)
    }
}

pub fn draw(list: &List, canvas: &mut Canvas) {
    let settings = canvas.settings;
    let side = ui::side(&settings);
    let right = settings.screen.width - side;
    canvas.clear(0);
    match &list.head {
        Head::Tabs(tabs) => tabs.draw(0, canvas),
        Head::Title(title) | Head::Matches(title) => head::draw_title(title, canvas),
    }
    if list.screens > 1 {
        let count = format!("{} of {}", list.screen + 1, list.screens);
        let place = count_area(list, &settings);
        let (middle, baseline) = (place.x + place.width / 2, place.y + BUTTON_BASELINE);
        canvas.text(&count, WORDS, middle, baseline, Align::Middle);
    }
    for (row, area) in list.rows.iter().zip(areas(&settings)) {
        if row.is_current {
            let bar = Area {
                width: CURRENT_BAR,
                ..area
            };
            canvas.image.fill(bar, 0);
        }
        let line = Area {
            y: area.y + ROW - LINE,
            height: LINE,
            ..area
        };
        canvas.image.fill(line, 0);
        let style = if row.is_current { BOLD } else { WORDS };
        let first_line = match row.below {
            Some(_) => UPPER_BASELINE,
            None => ROW_BASELINE,
        };
        let baseline = area.y + first_line;
        let left = side + u16::from(row.level.min(DEEPEST)) * INDENT;
        let mut end = right;
        if let Some(page) = row.page {
            canvas.text(&page.to_string(), style, right, baseline, Align::Right);
            end -= NUMBER_WIDTH;
        }
        let title = ui::cut(canvas.shaper, &row.title, style, end - left);
        canvas.text(&title, style, left, baseline, Align::Left);
        if let Some(below) = &row.below {
            let below = ui::cut(canvas.shaper, below, BELOW, right - left);
            let baseline = area.y + LOWER_BASELINE;
            canvas.text(&below, BELOW, left, baseline, Align::Left);
        }
    }
    // Only the bookmarks can be none.
    if list.rows.is_empty() {
        for (words, area) in words::no_bookmarks(&settings).iter().zip(areas(&settings)) {
            canvas.text(words, WORDS, side, area.y + ROW_BASELINE, Align::Left);
        }
    }
    canvas.buttons(&buttons(list, &settings));
}

pub fn hit(list: &List, settings: &Settings, at: (i32, i32)) -> Option<Choice> {
    let mut rows = areas(settings).take(list.rows.len());
    let row = rows.position(|area| ui::contains(area, at));
    let mut buttons = buttons(list, settings);
    if let Head::Tabs(tabs) = &list.head {
        buttons.extend(tabs.other(settings, 0, Choice::Other));
    }
    ui::hit(&buttons, at).or(row.map(|row| Choice::Row(list.screen * ROWS + row)))
}

/// The places of the rows.
fn areas(settings: &Settings) -> impl Iterator<Item = Area> {
    let width = settings.screen.width;
    (0..ROWS as u16).map(move |row| Area {
        x: 0,
        y: head::HEIGHT + row * ROW,
        width,
        height: ROW,
    })
}

/// The place of the count between the two buttons that turn the list. It does
/// not depend on the shown screen, so that the buttons stay where they are.
fn count_area(list: &List, settings: &Settings) -> Area {
    let more_digits = list.screens.ilog10() as u16;
    Area {
        x: ui::side(settings) + BUTTON_HEIGHT + COUNT_GAP,
        y: ui::row(ui::bottom(settings), 0),
        width: COUNT_WIDTH + 2 * more_digits * DIGIT_WIDTH,
        height: BUTTON_HEIGHT,
    }
}

/// The buttons at the foot, and the one of the matches in the head.
fn buttons(list: &List, settings: &Settings) -> Vec<Button<Choice>> {
    let top = ui::row(ui::bottom(settings), 0);
    let mut buttons = vec![Button::new(settings, 2, top, list.close, Choice::Close)];
    if let Head::Matches(_) = list.head {
        let words = "New search";
        let new_search = head::button(settings, 0, NEW_SEARCH_WIDTH, words, Choice::Other);
        buttons.push(new_search);
    }
    // Squares on both sides of the count.
    let mut turn = |x, words, screen: Option<usize>| {
        buttons.extend(screen.map(|screen| Button {
            means: Choice::Screen(screen),
            words,
            area: Area {
                x,
                y: top,
                width: BUTTON_HEIGHT,
                height: BUTTON_HEIGHT,
            },
            is_main: false,
        }));
    };
    if list.screens > 1 {
        let count = count_area(list, settings);
        turn(ui::side(settings), BEFORE, list.previous());
        turn(count.x + count.width + COUNT_GAP, AFTER, list.next());
    }
    buttons
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{GrayImage, Painter};
    use crate::reader::Place;
    use crate::search::{MOST, Match};
    use crate::text::{Shaper, amaron};

    fn chapters(levels: &[u8]) -> Vec<Chapter> {
        let chapter = |(item, &level): (usize, &u8)| Chapter {
            title: format!("Chapter {item}"),
            level,
            place: Place::new(item, 0),
        };
        levels.iter().enumerate().map(chapter).collect()
    }

    fn screen(chapters: &[Chapter], screen: usize) -> List {
        List::contents(chapters, screen, Some(14), |chapter| {
            Some(chapter.place.item * 10 + 1)
        })
    }

    #[test]
    fn has_as_many_screens_as_it_needs() {
        for (count, screens) in [(1, 1), (13, 1), (14, 2), (3225, 249)] {
            let chapters = chapters(&vec![0; count]);
            let last = screen(&chapters, screens - 1);
            assert_eq!((last.screens, last.next()), (screens, None));
            let title = &last.rows.last().unwrap().title;
            assert_eq!(*title, chapters[count - 1].title);
            assert_eq!(screen(&chapters, 0).previous(), None);
        }
    }

    #[test]
    fn marks_the_current_chapter_and_knows_the_pages() {
        let second = screen(&chapters(&[0; 30]), List::screen_of(14));
        let current = second.rows.iter().position(|row| row.is_current);
        assert_eq!((second.screen, current), (1, Some(1)));
        assert_eq!(second.rows[1].page, Some(141));
    }

    #[test]
    fn the_outermost_chapters_are_not_indented() {
        let levels = |list: &[u8]| -> Vec<u8> {
            let rows = screen(&chapters(list), 0).rows;
            rows.iter().map(|row| row.level).collect()
        };
        assert_eq!(levels(&[1, 2, 7, 1]), [0, 1, 6, 0]);
        assert_eq!(levels(&[2, 0]), [2, 0]);
    }

    #[test]
    fn very_deep_contents_are_indented_no_farther_than_the_fourth_level() {
        let drawn = |level| {
            let settings = narrow();
            let mut image = GrayImage::new(settings.screen);
            draw(
                &screen(&chapters(&[0, level]), 0),
                &mut Canvas {
                    image: &mut image,
                    painter: &mut Painter::default(),
                    shaper: &mut Shaper::new(vec![amaron()], "en"),
                    settings,
                },
            );
            image.pixels
        };
        let fourth = drawn(DEEPEST);
        assert_ne!(drawn(DEEPEST - 1), fourth);
        // Indented by its level, the title would start right of the screen.
        assert_eq!(drawn(u8::MAX), fourth);
    }

    #[test]
    fn lists_the_families_over_several_screens_and_marks_the_shown_one() {
        let names: Vec<String> = (0..15).map(|number| format!("Family {number}")).collect();
        let second = List::fonts(&names, List::screen_of(13), "Family 13");
        assert_eq!((second.screens, second.screen), (2, 1));
        let rows: Vec<_> = second
            .rows
            .iter()
            .map(|row| (row.title.as_str(), row.is_current, row.page))
            .collect();
        assert_eq!(
            rows,
            [("Family 13", true, None), ("Family 14", false, None)]
        );
        assert_eq!(second.beside(Turn::Previous), Some(0));
        assert_eq!(second.beside(Turn::Next), None);
        let tap = |at| hit(&second, &Settings::default(), at);
        assert_eq!(tap((500, 200)), Some(Choice::Row(14)));
        assert_eq!(tap((870, 1330)), Some(Choice::Close));
    }

    #[test]
    fn lists_the_matches_and_marks_the_last_one_gone_to() {
        let found = |is_similar, is_cut| Found {
            matches: (0..15)
                .map(|number| Match {
                    place: Place::new(number, 0),
                    block: 0,
                    range: 0..4,
                    words: format!("Mill {number}"),
                })
                .collect(),
            is_similar,
            is_cut,
        };
        let about = |place: Place| (Some(place.item + 1), Some("The River".to_owned()));
        let list = |found| List::matches(&found, 1, Some(14), about);
        let second = list(found(false, false));
        let title = |list: List| match list.head {
            Head::Matches(title) => title,
            _ => panic!("no title"),
        };
        assert_eq!(second.screens, 2);
        let rows = second.rows.iter().map(|row| {
            let below = row.below.as_deref();
            (row.title.as_str(), row.page, below, row.is_current)
        });
        let river = Some("The River");
        assert_eq!(
            rows.collect::<Vec<_>>(),
            [
                ("Mill 13", Some(14), river, false),
                ("Mill 14", Some(15), river, true)
            ]
        );
        // The title names the limit, and has the button for a new search.
        let first = format!("First {MOST} ");
        assert_eq!(title(list(found(false, false))), "Matches");
        assert!(title(list(found(false, true))).starts_with(&first));
        assert!(title(list(found(true, true))).starts_with(&first));
        assert!(title(list(found(true, false))).contains("Similar"));
        for (settings, x) in [(Settings::default(), 914), (narrow(), 654)] {
            let tap = |x, y| hit(&second, &settings, (x, y));
            assert_eq!(tap(x, 50), Some(Choice::Other));
            assert_eq!(tap(100, 50), None);
        }
    }

    fn narrow() -> Settings {
        let mut settings = Settings::default();
        (settings.screen.width, settings.screen.height) = (788, 1576);
        settings
    }

    #[test]
    fn a_tap_finds_chapters_and_buttons() {
        let chapters = chapters(&[0; 30]);
        // The first square, the one after the count, and "Close".
        for (settings, before, after, close) in [
            (Settings::default(), (92, 1340), (321, 1340), (870, 1340)),
            (narrow(), (68, 1468), (297, 1468), (646, 1468)),
        ] {
            let tap = |number, at| hit(&screen(&chapters, number), &settings, at);
            assert_eq!(tap(0, (500, 99)), Some(Choice::Row(0)));
            assert_eq!(tap(0, (5, 1235)), Some(Choice::Row(12)));
            assert_eq!(tap(1, (500, 200)), Some(Choice::Row(14)));
            // The head right of the tabs, and below the last row.
            assert_eq!(tap(0, (600, 60)), None);
            assert_eq!(tap(2, (500, 500)), None);
            assert_eq!(
                [before, after].map(|at| tap(0, at)),
                [None, Some(Choice::Screen(1))]
            );
            assert_eq!(
                [before, after].map(|at| tap(1, at)),
                [Some(Choice::Screen(0)), Some(Choice::Screen(2))]
            );
            assert_eq!(
                [before, after].map(|at| tap(2, at)),
                [Some(Choice::Screen(1)), None]
            );
            // The count between them.
            assert_eq!(tap(1, ((before.0 + after.0) / 2, before.1)), None);
            assert_eq!(tap(2, close), Some(Choice::Close));
            // The rows end above the buttons.
            let last = areas(&settings).last().unwrap();
            assert!(last.y + last.height < ui::row(ui::bottom(&settings), 0));
        }
    }

    #[test]
    fn the_contents_and_the_bookmarks_are_tabs_that_lead_to_each_other() {
        let settings = Settings::default();
        let bookmarks = |has_contents| List::bookmarks(&[], 0, has_contents, |_| (None, None));
        let other = Some(Choice::Other);
        // The first tab, and the second one.
        for (list, expected) in [
            (screen(&chapters(&[0; 3]), 0), [None, other]),
            (bookmarks(true), [other, None]),
            (bookmarks(false), [None, None]),
        ] {
            let hits = [100, 360].map(|x| hit(&list, &settings, (x, 60)));
            assert_eq!(hits, expected);
            // One screen has no buttons that turn it.
            assert_eq!(hit(&list, &settings, (321, 1340)), None);
        }
    }

    #[test]
    fn the_buttons_that_turn_a_list_stay_where_they_are() {
        let chapters = chapters(&vec![0; 120 * ROWS]);
        let places = |number| {
            let buttons = buttons(&screen(&chapters, number), &Settings::default());
            let turns = buttons.into_iter().filter(|button| button.words != "Close");
            turns.map(|button| button.area.x).collect::<Vec<_>>()
        };
        for number in [1, 8, 9, 98, 99, 118] {
            assert_eq!(places(number), places(50), "{number}");
        }
        assert_eq!(places(0), places(50)[1..]);
        assert_eq!(places(119), places(50)[..1]);
    }
}
