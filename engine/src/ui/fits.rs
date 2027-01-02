//! The test that all that tReader draws around a book has room on the screens of
//! the three devices. The places are those that the parts draw at: the canvas
//! records each button and each line of words, and the ink of words that were
//! drawn ahead as an image.

use std::cell::RefCell;
use std::path::Path;

use super::found::{self, Bar};
use super::keyboard::{self, Keyboard};
use super::list::{List, Previews};
use super::menu::{self, Pages};
use super::note::{self, Note};
use super::pad::{self, Key, Pad};
use super::{Align, Canvas, Style, definition, list, look, notice};
use crate::blocks::Section;
use crate::chapters::Chapter;
use crate::choices::{Setting, Switch};
use crate::draw::{GrayImage, Painter};
use crate::layout::Area;
use crate::light::Light;
use crate::places::Bookmark;
use crate::reader::Place;
use crate::search::{Found, Match};
use crate::settings::Settings;
use crate::test_fonts::with_units_per_em;
use crate::text::{Shaper, amaron};

/// The least room between words and the edge of their button, and between words
/// and what is beside them.
const ROOM: i32 = 8;

thread_local! {
    static DRAWN: RefCell<Vec<Drawn>> = const { RefCell::new(Vec::new()) };
}

#[derive(Debug, Clone, Copy)]
struct Bounds {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

impl Bounds {
    fn of(area: Area) -> Self {
        Bounds {
            left: area.x.into(),
            right: (area.x + area.width).into(),
            top: area.y.into(),
            bottom: (area.y + area.height).into(),
        }
    }

    /// Whether the two share rows, and are less than a gap apart from side to
    /// side.
    fn is_near(self, other: Bounds, gap: i32) -> bool {
        self.top < other.bottom
            && other.top < self.bottom
            && self.left < other.right + gap
            && other.left < self.right + gap
    }
}

/// A line of words as it is drawn.
pub(super) struct Words {
    words: String,
    bounds: Bounds,
}

impl Words {
    pub(super) fn new(
        shaper: &mut Shaper,
        words: &str,
        style: Style,
        x: u16,
        baseline: u16,
        align: Align,
    ) -> Self {
        let width = i32::from(super::width(shaper, words, style));
        let left = i32::from(x)
            - match align {
                Align::Left => 0,
                Align::Middle => width / 2,
                Align::Right => width,
            };
        let (baseline, size) = (i32::from(baseline), i32::from(style.size));
        let bounds = Bounds {
            left,
            right: left + width,
            top: baseline - size * 3 / 4,
            bottom: baseline + size / 4,
        };
        let words = words.to_owned();
        Words { words, bounds }
    }

    /// Words that were drawn ahead into an image, which is put with its corner
    /// at `x` and `y`. Their bounds are those of their ink.
    pub(super) fn of_image(words: &str, image: &GrayImage, x: u16, y: u16) -> Self {
        let mut bounds = Bounds {
            left: i32::MAX,
            right: i32::MIN,
            top: i32::MAX,
            bottom: i32::MIN,
        };
        let ink = image.pixels.iter().enumerate();
        for (at, _) in ink.filter(|&(_, &pixel)| pixel < 255) {
            let column = i32::from(x) + (at % image.width) as i32;
            let row = i32::from(y) + (at / image.width) as i32;
            bounds.left = bounds.left.min(column);
            bounds.right = bounds.right.max(column + 1);
            bounds.top = bounds.top.min(row);
            bounds.bottom = bounds.bottom.max(row + 1);
        }
        assert!(bounds.left < bounds.right, "{words:?} has no ink");
        let words = words.to_owned();
        Words { words, bounds }
    }
}

pub(super) enum Drawn {
    Words(Words),
    /// An area with words that must not leave it: a button, a cell of the menu
    /// or the notice of a light.
    Button(Area, Words),
}

pub(super) fn record(drawn: Drawn) {
    DRAWN.with_borrow_mut(|all| all.push(drawn));
}

/// What has no room on a screen.
fn faults(settings: &Settings, drawn: &[Drawn]) -> Vec<String> {
    let screen = Bounds {
        left: 0,
        right: settings.screen.width.into(),
        top: 0,
        bottom: settings.screen.height.into(),
    };
    let side = i32::from(super::side(settings));
    let mut faults = Vec::new();
    let mut lines = Vec::new();
    let mut buttons = Vec::new();
    for drawn in drawn {
        match drawn {
            Drawn::Words(words) => lines.push(words),
            Drawn::Button(area, words) => buttons.push((Bounds::of(*area), words)),
        }
    }
    for (index, &(button, Words { words, bounds })) in buttons.iter().enumerate() {
        let inside = bounds.left - button.left >= ROOM
            && button.right - bounds.right >= ROOM
            && bounds.top >= button.top
            && bounds.bottom <= button.bottom;
        if !inside {
            let (width, room) = (
                bounds.right - bounds.left,
                button.right - button.left - 2 * ROOM,
            );
            faults.push(format!("{words:?} is {width} px in a room of {room} px"));
        }
        if button.left < screen.left || button.right > screen.right || button.bottom > screen.bottom
        {
            faults.push(format!("the button {words:?} leaves the screen"));
        }
        for &(other, beside) in &buttons[index + 1..] {
            if button.is_near(other, 0) {
                faults.push(format!(
                    "the buttons {words:?} and {:?} overlap",
                    beside.words
                ));
            }
        }
    }
    for (index, Words { words, bounds }) in lines.iter().enumerate() {
        let width = bounds.right - bounds.left;
        if bounds.left < screen.left + side
            || bounds.right > screen.right - side
            || bounds.top < screen.top
            || bounds.bottom > screen.bottom
        {
            let room = screen.right - 2 * side;
            faults.push(format!(
                "{words:?} of {width} px from {} passes a side, with {room} px between them",
                bounds.left
            ));
        }
        for beside in &lines[index + 1..] {
            if bounds.is_near(beside.bounds, ROOM) {
                faults.push(format!("{words:?} runs into {:?}", beside.words));
            }
        }
        for &(button, Words { words: other, .. }) in &buttons {
            if bounds.is_near(button, ROOM) {
                faults.push(format!(
                    "{words:?} of {width} px runs into the button {other:?}"
                ));
            }
        }
    }
    faults
}

/// A note of so many sentences, laid out and drawn by a reader.
fn footnote(settings: &Settings, sentences: usize) -> Note {
    let text = "The miller said nothing of it to anyone. ".repeat(sentences);
    let (_epub, mut reader) = definition::tests::reader(*settings);
    reader.draw_note(Section::from_html("", &format!("<p>{text}</p>")))
}

/// A part with the settings that it is drawn with.
type Part = (&'static str, Settings, Box<dyn Fn(&mut Canvas)>);

fn part(name: &'static str, settings: Settings, draw: impl Fn(&mut Canvas) + 'static) -> Part {
    (name, settings, Box::new(draw))
}

fn menus(settings: Settings) -> Vec<Part> {
    let usual = menu::Info {
        chapter: "The Mill".into(),
        pages_left: Some(47),
        pages: Pages::Counted(69, 520),
        percent: 13,
        minutes: 24,
        can_go_back: false,
        has_contents: true,
        is_refused: false,
    };
    let longest = menu::Info {
        chapter: "In which the miller and a stranger talk about the river".into(),
        pages_left: Some(4167),
        pages: Pages::Counted(4168, 4168),
        percent: 100,
        minutes: 10 * 60 + 59,
        ..usual.clone()
    };
    let refused = |pages, chapter: &str| menu::Info {
        chapter: chapter.into(),
        pages_left: None,
        pages,
        is_refused: true,
        ..longest.clone()
    };
    let menu =
        |name, info: menu::Info| part(name, settings, move |canvas| menu::draw(&info, canvas));
    vec![
        menu("menu", usual.clone()),
        menu(
            "menu-back",
            menu::Info {
                can_go_back: true,
                ..usual.clone()
            },
        ),
        menu("menu-longest", longest.clone()),
        // Large text can give a long book more than 10,000 pages.
        menu(
            "menu-five-digits",
            menu::Info {
                pages: Pages::Counted(20000, 20000),
                ..longest.clone()
            },
        ),
        menu(
            "menu-five-digits-halfway",
            menu::Info {
                pages: Pages::Counted(12000, 20000),
                percent: 60,
                can_go_back: true,
                ..longest.clone()
            },
        ),
        menu(
            "menu-four-digits",
            menu::Info {
                pages: Pages::Counted(9999, 9999),
                ..longest.clone()
            },
        ),
        menu(
            "menu-last-page",
            menu::Info {
                pages_left: Some(0),
                ..longest.clone()
            },
        ),
        menu(
            "menu-counting",
            menu::Info {
                pages: Pages::Counting,
                pages_left: None,
                ..longest.clone()
            },
        ),
        menu(
            "menu-without-contents",
            menu::Info {
                has_contents: false,
                chapter: String::new(),
                pages_left: None,
                ..longest.clone()
            },
        ),
        menu("menu-not-yet", refused(Pages::Counting, "")),
        menu("menu-not-possible", refused(Pages::Unknown, "")),
        menu("menu-no-chapters", refused(Pages::Counted(4168, 4168), "")),
    ]
}

/// The settings with each number at one end of its range, and each switch at
/// one of its values.
fn at_an_end(mut settings: Settings, is_high: bool) -> Settings {
    for setting in [
        Setting::Size,
        Setting::Thickness,
        Setting::LineSpacing,
        Setting::Margins,
        Setting::Refresh,
    ] {
        while setting.step(&mut settings, is_high) {}
    }
    for switch in Switch::ALL {
        if switch.is_on(&settings) != is_high {
            switch.flip(&mut settings);
        }
    }
    settings
}

fn panels(settings: Settings) -> Vec<Part> {
    let text = |unreadable: Option<&str>| look::Info::Text {
        font: "Source Serif 4".into(),
        unreadable: unreadable.map(String::from),
    };
    let look = |name, settings, info: look::Info| {
        part(name, settings, move |canvas| look::draw(&info, canvas))
    };
    let (low, high) = (at_an_end(settings, false), at_an_end(settings, true));
    // Two digits in each part, three digits of commits after the tag, the seven
    // of the commit that Git gives in a small repository, and changes.
    let version = "v10.10.10-999-g1a2b3c4-dirty";
    // It is cut within a word, right where the room ends.
    let long_name = look::Info::Text {
        font: "m".repeat(100),
        unreadable: Some("Source Serif for the very smallest sizes".into()),
    };
    vec![
        part("version", settings, move |canvas| {
            look::draw_version(version, canvas);
        }),
        look("text-long-name", settings, long_name),
        look("text", settings, text(None)),
        look("text-low", low, text(None)),
        look("text-high", high, text(None)),
        look("text-unreadable", settings, text(Some("KF Bitter"))),
        look("layout", settings, look::Info::Layout),
        look("layout-low", low, look::Info::Layout),
        look("layout-high", high, look::Info::Layout),
    ]
}

fn pads(settings: Settings) -> Vec<Part> {
    let typed = |digits: &[usize]| {
        let mut pad = Pad::new(4168);
        for &digit in digits {
            pad.press(Key::Digit(digit));
        }
        pad
    };
    let refused = |digits| {
        let mut pad = typed(digits);
        pad.go();
        pad
    };
    let pad = |name, pad: Pad| part(name, settings, move |canvas| pad::draw(&pad, canvas));
    vec![
        pad("pad", typed(&[4, 1, 6, 8])),
        pad("pad-nothing-typed", refused(&[])),
        pad("pad-no-such-page", refused(&[9, 0, 0, 0])),
    ]
}

fn lists(settings: Settings) -> Vec<Part> {
    let chapters: Vec<Chapter> = (0..30)
        .map(|number| Chapter {
            title: format!("Chapter {number}: What the miller found below the weir"),
            level: (number % 3) as u8,
            place: Place::new(number, 0),
        })
        .collect();
    let bookmarks: Vec<Bookmark> = (0..30)
        .map(|number| Bookmark {
            place: Place::new(number, 0),
            words: "The river ran slowly past the old mill in the summer".into(),
        })
        .collect();
    let names: Vec<String> = (1..=30)
        .map(|number| format!("Own family {number}"))
        .collect();
    let list = |name, list: List| part(name, settings, move |canvas| list::draw(&list, canvas));
    let contents = |screen| {
        List::contents(&chapters, screen, Some(2), |chapter| {
            Some(chapter.place.item * 143 + 1)
        })
    };
    let marked = |bookmarks: &[Bookmark], screen, has_contents| {
        List::bookmarks(bookmarks, screen, has_contents, |place| {
            (Some(4168), Some(chapters[place.item].title.clone()))
        })
    };
    vec![
        // As many screens as the longest list of a real library has.
        list(
            "contents-of-249-screens",
            List::contents(&vec![chapters[1].clone(); 3225], 199, None, |_| Some(1)),
        ),
        list("contents", contents(0)),
        list("contents-middle", contents(1)),
        list("contents-last", contents(2)),
        list("bookmarks", marked(&bookmarks, 0, true)),
        list("bookmarks-middle", marked(&bookmarks, 1, false)),
        list("no-bookmarks", marked(&[], 0, true)),
        list("no-bookmarks-without-contents", marked(&[], 0, false)),
        list("fonts", {
            let mut previews = Previews::new(Path::new(""));
            List::fonts(&names, 1, "Own family 15", &mut previews, settings)
        }),
        // Names in their own fonts, one with letters so large that it is cut.
        list("fonts-drawn", {
            let wide = list::tests::otherata("fits", |font| with_units_per_em(&font, 100));
            let names = ["Literata", "Source Serif 4", "Otherata"].map(String::from);
            let mut previews = Previews::new(&wide.0);
            List::fonts(&names, 0, "Literata", &mut previews, settings)
        }),
    ]
}

fn searches(settings: Settings) -> Vec<Part> {
    let keyboard = |name, words: &str, change: fn(&mut Keyboard)| {
        let mut keyboard = keyboard::tests::typed(words);
        change(&mut keyboard);
        part(name, settings, move |canvas| {
            keyboard::draw(&keyboard, canvas);
        })
    };
    let matches = |name, screen, is_similar, is_cut| {
        let found = |number| Match {
            place: Place::new(number, 0),
            block: 0,
            range: 0..4,
            words: "\u{2026}the river ran slowly past the old mill in the summer".into(),
        };
        let found = Found {
            matches: (0..100).map(found).collect(),
            is_similar,
            is_cut,
        };
        let chapter = "What the miller found below the weir in the autumn";
        let about = |_| (Some(4168), Some(chapter.to_owned()));
        let list = List::matches(&found, screen, Some(2), about);
        part(name, settings, move |canvas| list::draw(&list, canvas))
    };
    // With the mark at the top of the page or at its end.
    let bar = |name, number, y| {
        let bar = Bar {
            count: 100,
            is_similar: true,
            is_cut: true,
            ..found::tests::bar(number, y)
        };
        part(name, settings, move |canvas| found::draw(&bar, canvas))
    };
    let end = settings.screen.height - 100;
    vec![
        keyboard("keyboard", "", |_| {}),
        keyboard("keyboard-nothing-typed", "", |keyboard| {
            keyboard.words();
        }),
        keyboard("keyboard-longest", &"mw".repeat(30), Keyboard::refuse),
        keyboard("keyboard-digits", &"40".repeat(30), Keyboard::refuse),
        matches("matches", 0, false, false),
        matches("matches-middle", 3, false, true),
        matches("matches-similar", 3, true, false),
        matches("matches-similar-cut", 7, true, true),
        bar("match-first", 0, 300),
        bar("match-middle", 49, 300),
        bar("match-last", 99, 300),
        bar("match-first-at-the-end", 0, end),
        bar("match-middle-at-the-end", 49, end),
        bar("match-last-at-the-end", 99, end),
    ]
}

fn notes_and_notices(settings: Settings) -> Vec<Part> {
    let note = |name, sentences| {
        let note = footnote(&settings, sentences);
        part(name, settings, move |canvas| note::draw(&note, canvas))
    };
    let notice = |name, light, level| {
        part(name, settings, move |canvas| {
            notice::draw(light, level, canvas);
        })
    };
    // The last part of a long definition, whose counter has the most digits.
    let definition = |name, senses| {
        let (_epub, mut reader) = definition::tests::reader(settings);
        let text = definition::tests::definition(&mut reader, senses, 0);
        let last = text.parts() - 1;
        let text = reader.draw_definition(text.into_layout(), last);
        part(name, settings, move |canvas| {
            definition::draw(&text, canvas);
        })
    };
    vec![
        definition("definition-parts", 600),
        note("note", 2),
        note("note-cut", 80),
        notice("notice-brightness", Light::Brightness, 100),
        notice("notice-warmth", Light::Warmth, 1500),
    ]
}

/// Draws every screen of one size, and gives the name of each with what was
/// drawn on it.
fn screens(width: u16, height: u16, mut each: impl FnMut(&str, &Settings, Vec<Drawn>)) {
    let mut settings = Settings::default();
    (settings.screen.width, settings.screen.height) = (width, height);
    let parts = [menus, panels, pads, lists, searches, notes_and_notices];
    for (name, settings, draw) in parts.into_iter().flat_map(|parts| parts(settings)) {
        let mut image = GrayImage::new(settings.screen);
        DRAWN.take();
        draw(&mut Canvas {
            image: &mut image,
            painter: &mut Painter::default(),
            shaper: &mut Shaper::new(vec![amaron()], "en"),
            settings,
        });
        each(name, &settings, DRAWN.take());
    }
}

#[test]
fn all_has_room_on_the_screens_of_the_three_devices() {
    let mut all = Vec::new();
    for (width, height) in [(1072, 1448), (1264, 1680), (788, 1576)] {
        screens(width, height, |name, settings, drawn| {
            assert!(!drawn.is_empty() || name == "note", "{name}");
            let faults = faults(settings, &drawn).into_iter();
            all.extend(faults.map(|fault| format!("{width} px, {name}: {fault}")));
            // A message in the menu is cut to its room, as a title is, so it
            // never passes a side.
            if ["menu-not-yet", "menu-not-possible", "menu-no-chapters"].contains(&name) {
                let cut = drawn.iter().filter_map(|drawn| match drawn {
                    Drawn::Words(line) if line.words.contains(super::ELLIPSIS) => Some(&line.words),
                    _ => None,
                });
                all.extend(cut.map(|words| format!("{width} px, {name}: {words:?} is cut")));
            }
        });
    }
    assert!(all.is_empty(), "{}", all.join("\n"));
}
