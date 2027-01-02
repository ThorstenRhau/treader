//! A list over all of the page: the contents of the book, its bookmarks, the
//! matches of a search, or the font families. It is as many screens long as it
//! needs, and only one of them is prepared at a time. The list of fonts draws
//! each name in its own font, and keeps those images while it is open.

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use crate::chapters::Chapter;
use crate::draw::{GrayImage, Painter};
use crate::layout::Area;
use crate::places::Bookmark;
use crate::reader::{Place, Turn};
use crate::search::Found;
use crate::settings::{Screen, Settings};
use crate::text::{Family, OwnFonts, Shaper, amaron};
#[cfg(test)]
use crate::ui::fits;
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
    /// The title as drawn in its own font, for the name of a family other than
    /// Amaron. It covers the row right of the bar and above the line.
    name: Option<Rc<GrayImage>>,
}

/// What the list of fonts keeps while it is open: what is in the folder of own
/// fonts, and the names as they were drawn, so that a screen seen before reads
/// nothing.
pub(crate) struct Previews {
    own: OwnFonts,
    /// By name. None for a name in Amaron.
    drawn: HashMap<String, Option<Rc<GrayImage>>>,
}

impl Previews {
    pub(crate) fn new(folder: &Path) -> Self {
        Previews {
            own: OwnFonts::find(folder),
            drawn: HashMap::new(),
        }
    }

    /// The names of the families that can be used.
    pub(crate) fn families(&self) -> Vec<String> {
        self.own.families()
    }

    fn name(&mut self, name: &str, is_current: bool, settings: Settings) -> Option<Rc<GrayImage>> {
        let drawn = self.drawn.entry(name.to_owned()).or_insert_with(|| {
            let family = self.own.preview(name, is_current)?;
            let style = style(is_current);
            Some(Rc::new(drawn_name(name, family, style, settings)))
        });
        drawn.clone()
    }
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
            name: None,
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
    /// is shown marked. Each name is drawn here in its own font, unless
    /// `previews` has it from before. The shown name and the settings do not
    /// change while the list is open.
    pub(crate) fn fonts(
        names: &[String],
        screen: usize,
        shown: &str,
        previews: &mut Previews,
        settings: Settings,
    ) -> Self {
        let rows = names.iter().skip(screen * ROWS).take(ROWS);
        let rows = rows.map(|name| {
            let is_current = name == shown;
            Row {
                title: name.clone(),
                level: 0,
                page: None,
                below: None,
                is_current,
                name: previews.name(name, is_current, settings),
            }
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
                name: None,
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
                name: None,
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

/// The style of the title of a row.
fn style(is_current: bool) -> Style {
    if is_current { BOLD } else { WORDS }
}

/// A name in the font of its family, as an image of its row. What reaches out
/// of the image is left out, so that tall letters stay in their row. A name
/// with a letter that the family lacks is in Amaron, if that lacks fewer.
fn drawn_name(name: &str, family: Family, style: Style, settings: Settings) -> GrayImage {
    let mut image = GrayImage::new(Screen {
        width: settings.screen.width - CURRENT_BAR,
        height: ROW - LINE,
        ..settings.screen
    });
    // Its own, because both know a font only by the place of its family.
    let mut canvas = Canvas {
        image: &mut image,
        painter: &mut Painter::for_few_words(),
        shaper: &mut Shaper::new(vec![family, amaron()], "en").for_few_words(),
        settings,
    };
    let side = ui::side(&settings);
    let name = ui::cut(canvas.shaper, name, style, settings.screen.width - 2 * side);
    canvas.put(&name, style, side - CURRENT_BAR, ROW_BASELINE, Align::Left);
    image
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
        if let Some(name) = &row.name {
            #[cfg(test)]
            fits::record(fits::Drawn::Words(fits::Words::of_image(
                &row.title,
                name,
                CURRENT_BAR,
                area.y,
            )));
            let width = canvas.image.width;
            let lines = canvas.image.pixels.chunks_exact_mut(width);
            let lines = lines.skip(area.y.into());
            for (to, from) in lines.zip(name.pixels.chunks_exact(name.width)) {
                to[CURRENT_BAR.into()..].copy_from_slice(from);
            }
            continue;
        }
        let style = style(row.is_current);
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
pub(super) mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    use crate::draw::{GrayImage, Painter};
    use crate::reader::Place;
    use crate::search::{MOST, Match};
    use crate::test_fonts::{
        AMARON, LITERATA, renamed, with_glyphs, with_units_per_em, without_letters,
    };
    use crate::text::{Shaper, amaron};

    /// A folder with own fonts, deleted when dropped.
    pub(in crate::ui) struct Folder(pub(in crate::ui) PathBuf);

    impl Folder {
        fn new(test: &str, files: &[(&str, &[u8])]) -> Self {
            let name = format!("treader-list-{test}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            for (name, bytes) in files {
                fs::write(folder.join(name), bytes).unwrap();
            }
            Folder(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Literata as an own family with another name, changed by `change`.
    pub(in crate::ui) fn otherata(test: &str, change: impl Fn(Vec<u8>) -> Vec<u8>) -> Folder {
        let [upright, italic] = LITERATA.map(|font| change(renamed(font, "Literata", "Otherata")));
        Folder::new(test, &[("u.ttf", &upright), ("i.ttf", &italic)])
    }

    fn fonts(names: &[String], screen: usize, shown: &str, folder: &Path) -> List {
        let mut previews = Previews::new(folder);
        List::fonts(names, screen, shown, &mut previews, Settings::default())
    }

    fn drawn(list: &List) -> GrayImage {
        let settings = Settings::default();
        let mut image = GrayImage::new(settings.screen);
        draw(
            list,
            &mut Canvas {
                image: &mut image,
                painter: &mut Painter::default(),
                shaper: &mut Shaper::new(vec![amaron()], "en"),
                settings,
            },
        );
        image
    }

    /// The list of these names, and the same with all of them in Amaron.
    fn with_plain(names: &[&str], shown: &str, folder: &Path) -> [GrayImage; 2] {
        let names: Vec<String> = names.iter().map(|&name| name.to_owned()).collect();
        let mut list = fonts(&names, 0, shown, folder);
        let own = drawn(&list);
        list.rows.iter_mut().for_each(|row| row.name = None);
        [own, drawn(&list)]
    }

    /// The rows in which two lists differ, counted from 0.
    fn differing_rows([a, b]: &[GrayImage; 2]) -> Vec<usize> {
        let settings = Settings::default();
        let areas = areas(&settings).enumerate();
        let differs = |area: &Area| {
            let start = usize::from(area.y) * a.width;
            let end = start + usize::from(area.height) * a.width;
            a.pixels[start..end] != b.pixels[start..end]
        };
        let differing = areas.filter(|(_, area)| differs(area));
        differing.map(|(row, _)| row).collect()
    }

    #[test]
    fn each_built_in_family_is_listed_in_its_own_font() {
        let names = ["Amaron", "Literata", "Source Serif 4"];
        for shown in names {
            let both = with_plain(&names, shown, Path::new(""));
            assert_eq!(differing_rows(&both), [1, 2], "{shown}");
        }
    }

    #[test]
    fn an_own_family_is_listed_in_its_own_font() {
        let folder = otherata("variable", |font| font);
        for shown in ["Amaron", "Otherata"] {
            let both = with_plain(&["Amaron", "Otherata"], shown, &folder.0);
            assert_eq!(differing_rows(&both), [1], "{shown}");
        }
    }

    /// The bold font of this static family has smaller letters than Amaron,
    /// and the others are as Amaron.
    #[test]
    fn the_current_row_of_a_static_family_is_in_its_bold_font() {
        let mut files = AMARON.map(|font| renamed(font, "Amaron", "Ownfnt"));
        files[2] = with_units_per_em(&files[2], 2000);
        let bold = Family::variable(files[2].clone(), files[2].clone()).unwrap();
        let expected = drawn_name("Ownfnt", bold, BOLD, Settings::default());
        let names = ["1.ttf", "2.ttf", "3.ttf", "4.ttf"];
        let files: Vec<(&str, &[u8])> = names
            .into_iter()
            .zip(files.each_ref().map(|f| &f[..]))
            .collect();
        let folder = Folder::new("static", &files);
        let not_shown = with_plain(&["Ownfnt"], "Amaron", &folder.0);
        assert_eq!(differing_rows(&not_shown), [0; 0]);
        let names = ["Ownfnt".to_owned()];
        let list = fonts(&names, 0, "Ownfnt", &folder.0);
        assert!(list.rows[0].name.as_deref() == Some(&expected));
    }

    #[test]
    fn what_cannot_be_drawn_in_its_own_font_is_in_amaron() {
        let book = crate::session::BOOK_FONTS;
        let cut = |font: Vec<u8>| font[..font.len() - 100].to_vec();
        for (why, folder) in [
            ("cut", otherata("cut", cut)),
            (
                "broken",
                otherata("broken", |font| with_glyphs(&font, None)),
            ),
            (
                "no letters",
                otherata("letters", |font| without_letters(&font)),
            ),
            ("no folder", Folder::new("none", &[])),
        ] {
            let both = with_plain(&[book, "Otherata"], "Amaron", &folder.0);
            assert_eq!(differing_rows(&both), [], "{why}");
        }
    }

    #[test]
    fn the_names_are_not_read_again_for_a_redraw() {
        let folder = otherata("redraw", |font| font);
        let names = ["Otherata".to_owned()];
        let list = fonts(&names, 0, "Otherata", &folder.0);
        let first = drawn(&list);
        fs::remove_dir_all(&folder.0).unwrap();
        assert!(drawn(&list) == first);
    }

    /// As when the user turns the list and turns it back.
    #[test]
    fn a_screen_seen_before_is_not_read_again() {
        let folder = otherata("seen", |font| font);
        let mut names = vec!["Otherata".to_owned()];
        names.resize(ROWS, "Amaron".to_owned());
        // Alone on the second screen, in the row that Otherata has on the first.
        names.push("Literata".to_owned());
        let mut previews = Previews::new(&folder.0);
        let mut screen = |number| {
            let settings = Settings::default();
            drawn(&List::fonts(
                &names,
                number,
                "Amaron",
                &mut previews,
                settings,
            ))
        };
        let first = screen(0);
        let second = screen(1);
        let alone = drawn(&fonts(&names[ROWS..], 0, "Amaron", Path::new("")));
        assert_eq!(differing_rows(&[second, alone]), [0; 0]);
        fs::remove_dir_all(&folder.0).unwrap();
        assert!(screen(0) == first);
    }

    /// Fonts with letters that are much taller than a row, and so wide that the
    /// name is cut.
    #[test]
    fn a_name_stays_inside_its_row() {
        let settings = Settings::default();
        for units in [250, 100] {
            let folder = otherata(&format!("tall-{units}"), |font| {
                with_units_per_em(&font, units)
            });
            let names = ["Amaron", "Otherata", "Amaron"];
            let [own, plain] = with_plain(&names, "Otherata", &folder.0);
            let row = areas(&settings).nth(1).unwrap();
            let right = settings.screen.width - ui::side(&settings);
            let mut differing = 0;
            for (at, (a, b)) in own.pixels.iter().zip(&plain.pixels).enumerate() {
                if a != b {
                    let (x, y) = ((at % own.width) as u16, (at / own.width) as u16);
                    assert!(x >= CURRENT_BAR && x < right + ROW / 2, "{units}: {x}");
                    assert!(y >= row.y && y < row.y + ROW - LINE, "{units}: {y}");
                    differing += 1;
                }
            }
            assert!(differing > 0);
        }
    }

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
        let second = fonts(&names, List::screen_of(13), "Family 13", Path::new(""));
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
