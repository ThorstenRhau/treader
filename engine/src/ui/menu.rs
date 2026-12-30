//! The menu: a white panel above the progress box, with the chapter, a row of
//! numbers about the place in the book and the time, the way back if there is
//! one, and a bar of icons with their words.

use crate::layout::Area;
use crate::settings::Settings;
use crate::text::Shaper;
use crate::ui::icons::{self, Icon};
use crate::ui::{self, Align, BOLD, Button, Canvas, RULE, SMALL, Style, TITLE, WORDS, words};

/// The look, in pixels. The bar of the choices, in cells of one width.
const BAR: u16 = 164;
const CELLS: u16 = 5;
/// From the top of the bar to its icons, and to the baseline of their words.
const ICON_TOP: u16 = 26;
const ICON_WORDS: u16 = 129;
/// "Aa", which stands for an icon, and from the top of the bar to its baseline.
const LETTERS: Style = Style {
    size: 58,
    weight: 600,
};
const LETTERS_BASELINE: u16 = 78;
/// The row of the way back with the rule at its end.
const BACK: u16 = 88;
const BACK_BASELINE: u16 = 54;
/// From its arrow to its word.
const ARROW: u16 = 44;
/// The numbers with the space above and below them. Their baselines and that of
/// the title are this far above the rule below the numbers.
const NUMBERS: u16 = 136;
const VALUE_BASELINE: u16 = 78;
const NAME_BASELINE: u16 = 35;
const TITLE_BASELINE: u16 = 155;
/// The title and what is above it, and the same without a title.
const TITLE_ROOM: u16 = 93;
const NO_TITLE_ROOM: u16 = 3;
/// The words below the numbers on a narrow screen.
const NARROW_NAME: Style = Style {
    size: 28,
    weight: 400,
};

/// What the menu shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    /// The title of the chapter. Empty in a book without chapters, and until
    /// they are known.
    pub chapter: String,
    /// The pages of the chapter after this one, once the pages are counted.
    pub pages_left: Option<usize>,
    pub pages: Pages,
    /// How much of the book is read, up to the end of the page.
    pub percent: usize,
    /// The time of this reading session.
    pub minutes: u64,
    pub can_go_back: bool,
    /// Whether the book has chapters, or may turn out to have some. If not, the
    /// bookmarks are where the contents would be.
    pub has_contents: bool,
    /// The user wants something that needs all pages counted, or chapters. The
    /// menu then says in place of the chapter why it does not work.
    pub is_refused: bool,
}

/// What is known about the pages of the book.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pages {
    /// The number of the page, counted from 1, and of all pages.
    Counted(usize, usize),
    /// The number of pages is not known yet.
    Counting,
    /// It will not be known, because the last try to count them crashed.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Contents,
    Bookmarks,
    Search,
    GoToPage,
    Settings,
    CloseBook,
    Back,
}

/// A number with what it means below it.
struct Number {
    value: String,
    name: String,
    x: u16,
    width: u16,
}

/// Draws the menu over a page. What is above the panel stays, and so does the
/// progress box below it.
pub fn draw(info: &Info, canvas: &mut Canvas) {
    let settings = canvas.settings;
    canvas.panel(top(info, &settings));
    let (width, side) = (settings.screen.width, ui::side(&settings));
    let rule = rule(info, &settings);
    let title = ui::cut(
        canvas.shaper,
        title(info, &settings),
        TITLE,
        width - 2 * side,
    );
    if !title.is_empty() {
        canvas.text(&title, TITLE, side, rule - TITLE_BASELINE, Align::Left);
    }
    let (value_style, name_style) = number_styles(&settings);
    let numbers = numbers(info, &settings, canvas.shaper);
    for (index, number) in numbers.iter().enumerate() {
        let (x, align) = match index + 1 == numbers.len() {
            true => (number.x + number.width, Align::Right),
            false => (number.x, Align::Left),
        };
        let [value, name] = [VALUE_BASELINE, NAME_BASELINE].map(|above| rule - above);
        canvas.text(&number.value, value_style, x, value, align);
        canvas.text(&number.name, name_style, x, name, align);
    }
    canvas.rule(rule);
    if info.can_go_back {
        let baseline = rule + RULE + BACK_BASELINE;
        canvas.text("\u{2190}", WORDS, side, baseline, Align::Left);
        canvas.text("Back", WORDS, side + ARROW, baseline, Align::Left);
        canvas.rule(rule + BACK);
    }
    for (cell, icon) in cells(info, &settings) {
        let Button { words, area, .. } = cell;
        let middle = area.x + area.width / 2;
        let mut words_at =
            |words, style, y| canvas.text_inside(area, words, style, middle, y, Align::Middle);
        words_at(words, SMALL, area.y + ICON_WORDS);
        match icon {
            Some(icon) => {
                let x = middle - icons::SIZE / 2;
                icon.draw(canvas.image, x, area.y + ICON_TOP);
            }
            None => canvas.put(
                "Aa",
                LETTERS,
                middle,
                area.y + LETTERS_BASELINE,
                Align::Middle,
            ),
        }
    }
}

/// What a touch in the menu means.
pub fn hit(
    info: &Info,
    settings: &Settings,
    shaper: &mut Shaper,
    at: (i32, i32),
) -> Option<Choice> {
    let rule = rule(info, settings);
    let number = &numbers(info, settings, shaper)[0];
    let page_number = Area {
        x: number.x,
        y: rule - NUMBERS,
        width: number.width,
        height: NUMBERS,
    };
    // Without the reach of a button, which would go past the top of a menu
    // without a title.
    if ui::contains(page_number, at) {
        return Some(Choice::GoToPage);
    }
    let mut buttons: Vec<_> = cells(info, settings).map(|(cell, _)| cell).into();
    if info.can_go_back {
        buttons.push(Button {
            means: Choice::Back,
            words: "",
            area: Area {
                x: 0,
                y: rule + RULE,
                width: settings.screen.width,
                height: BACK,
            },
            is_main: false,
        });
    }
    ui::hit(&buttons, at)
}

/// The top of the panel.
pub fn top(info: &Info, settings: &Settings) -> u16 {
    let above = match title(info, settings).is_empty() {
        true => NO_TITLE_ROOM,
        false => TITLE_ROOM,
    };
    rule(info, settings) - NUMBERS - above
}

/// The rule below the numbers. The way back moves it up, and all below that
/// stays in place.
fn rule(info: &Info, settings: &Settings) -> u16 {
    let back = if info.can_go_back { BACK } else { 0 };
    ui::bottom(settings) - BAR - back - RULE
}

/// The bold line. Empty if there is nothing to say.
fn title<'a>(info: &'a Info, settings: &Settings) -> &'a str {
    match info.pages {
        _ if !info.is_refused => &info.chapter,
        Pages::Counting => "Not yet: the pages are being counted.",
        Pages::Unknown => words::not_counted(settings),
        // The menu had the button for it until all was counted.
        Pages::Counted(..) => "This book has no chapters.",
    }
}

/// The styles of the numbers and of the words below them.
fn number_styles(settings: &Settings) -> (Style, Style) {
    match ui::is_narrow(settings) {
        true => (BOLD, NARROW_NAME),
        false => (TITLE, SMALL),
    }
}

/// The numbers from margin to margin, with equal space between them.
fn numbers(info: &Info, settings: &Settings, shaper: &mut Shaper) -> Vec<Number> {
    let texts = texts(info, settings);
    let (value_style, name_style) = number_styles(settings);
    let mut width = |[value, name]: &[String; 2]| {
        ui::width(shaper, value, value_style).max(ui::width(shaper, name, name_style))
    };
    let widths: Vec<u16> = texts.iter().map(&mut width).collect();
    let side = ui::side(settings);
    let space = settings.screen.width - 2 * side - widths.iter().sum::<u16>();
    let gaps = texts.len() as u16 - 1;
    let mut before = 0;
    let placed = (0..).zip(texts.into_iter().zip(widths));
    placed
        .map(|(index, ([value, name], width))| {
            let x = side + before + index * space / gaps;
            before += width;
            Number {
                value,
                name,
                x,
                width,
            }
        })
        .collect()
}

/// Each number with the words below it.
fn texts(info: &Info, settings: &Settings) -> Vec<[String; 2]> {
    let pages = match info.pages {
        Pages::Counted(page, pages) => words::page_of(settings, page, pages),
        Pages::Counting => ["Counting".into(), "pages".into()],
        Pages::Unknown => ["Not counted".into(), "pages".into()],
    };
    let percent = [
        format!("{}%", info.percent),
        words::of_the_book(settings).into(),
    ];
    // Only a chapter with a title has pages.
    let left = info
        .pages_left
        .filter(|_| !title(info, settings).is_empty());
    let left = left.map(|left| match left {
        0 => ["Last page".into(), "of the chapter".into()],
        1 => ["1 page".into(), "left in chapter".into()],
        _ => [format!("{left} pages"), "left in chapter".into()],
    });
    let (hours, minutes) = (info.minutes / 60, info.minutes % 60);
    let time = match hours {
        0 => format!("{minutes} min"),
        _ => format!("{hours} h {minutes} min"),
    };
    let numbers = [
        Some(pages),
        Some(percent),
        left,
        Some([time, "read".into()]),
    ];
    numbers.into_iter().flatten().collect()
}

/// The cells of the bar with their icons. The one without an icon has letters.
fn cells(info: &Info, settings: &Settings) -> [(Button<Choice>, Option<&'static Icon>); 5] {
    // In a book with contents, their list leads to the bookmarks.
    let list = match info.has_contents {
        true => ("Contents", Choice::Contents),
        false => (words::bookmarks(settings), Choice::Bookmarks),
    };
    let width = settings.screen.width;
    let cell = |number: u16, (words, means), icon| {
        let x = number * width / CELLS;
        let area = Area {
            x,
            y: ui::bottom(settings) - BAR,
            width: (number + 1) * width / CELLS - x,
            height: BAR,
        };
        let button = Button {
            means,
            words,
            area,
            is_main: false,
        };
        (button, icon)
    };
    let go_to = (words::go_to_page(settings), Choice::GoToPage);
    let close = (words::close_book(settings), Choice::CloseBook);
    [
        cell(0, list, Some(&icons::LIST)),
        cell(1, ("Search", Choice::Search), Some(&icons::MAGNIFIER)),
        cell(2, go_to, Some(&icons::PAGE)),
        cell(3, ("Settings", Choice::Settings), None),
        cell(4, close, Some(&icons::BOOK)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{GrayImage, Painter};
    use crate::text::built_in;

    fn info() -> Info {
        Info {
            chapter: "The Mill".into(),
            pages_left: Some(47),
            pages: Pages::Counted(69, 520),
            percent: 13,
            minutes: 24,
            can_go_back: false,
            has_contents: true,
            is_refused: false,
        }
    }

    fn info_with_back() -> Info {
        Info {
            can_go_back: true,
            ..info()
        }
    }

    /// The settings for the PocketBook Q.
    fn narrow() -> Settings {
        let mut settings = Settings::default();
        (settings.screen.width, settings.screen.height) = (788, 1576);
        settings
    }

    fn shaper() -> Shaper {
        Shaper::new(built_in(), "en")
    }

    fn tap(info: &Info, settings: &Settings, at: (i32, i32)) -> Option<Choice> {
        hit(info, settings, &mut shaper(), at)
    }

    /// The numbers as they are read, each with its words.
    fn read(info: &Info, settings: &Settings) -> Vec<String> {
        let texts = texts(info, settings);
        texts.iter().map(|texts| texts.join(" ")).collect()
    }

    #[test]
    fn says_the_page_the_share_the_pages_left_and_the_time() {
        let settings = Settings::default();
        let mut info = info();
        let expected = ["69 of 520 page", "13% of the book"];
        let time = "24 min read";
        let left = "47 pages left in chapter";
        assert_eq!(
            read(&info, &settings),
            [&expected[..], &[left, time]].concat()
        );
        for (pages, left) in [
            (1, "1 page left in chapter"),
            (0, "Last page of the chapter"),
        ] {
            info.pages_left = Some(pages);
            assert_eq!(read(&info, &settings)[2], left);
        }
        info.pages_left = None;
        assert_eq!(read(&info, &settings), [&expected[..], &[time]].concat());
        // Nor without a title, as in the text before the first chapter.
        (info.pages_left, info.chapter) = (Some(47), String::new());
        assert_eq!(read(&info, &settings), [&expected[..], &[time]].concat());
    }

    #[test]
    fn has_no_page_numbers_until_they_are_counted() {
        let settings = Settings::default();
        for (pages, expected) in [
            (Pages::Counting, "Counting pages"),
            (Pages::Unknown, "Not counted pages"),
        ] {
            let info = Info {
                pages,
                pages_left: None,
                ..info()
            };
            let expected = [expected, "13% of the book", "24 min read"];
            assert_eq!(read(&info, &settings), expected);
        }
    }

    #[test]
    fn a_narrow_screen_has_shorter_words_and_two_lines_for_long_page_numbers() {
        let settings = narrow();
        let mut info = info();
        assert_eq!(
            read(&info, &settings)[..2],
            ["69 of 520 page", "13% of book"]
        );
        info.pages = Pages::Counted(12000, 20000);
        assert_eq!(texts(&info, &settings)[0], ["12000", "of 20000"]);
        let wide = texts(&info, &Settings::default());
        assert_eq!(wide[0], ["12000 of 20000", "page"]);
    }

    #[test]
    fn says_the_time_in_minutes_and_hours() {
        let times = [0, 12, 59, 60, 65, 135].map(|minutes| {
            let info = Info { minutes, ..info() };
            texts(&info, &Settings::default()).pop().unwrap()[0].clone()
        });
        let expected = [
            "0 min",
            "12 min",
            "59 min",
            "1 h 0 min",
            "1 h 5 min",
            "2 h 15 min",
        ];
        assert_eq!(times, expected);
    }

    #[test]
    fn the_numbers_reach_from_margin_to_margin_with_equal_space_between_them() {
        for (settings, side) in [(Settings::default(), 48), (narrow(), 24)] {
            for pages_left in [Some(47), None] {
                let info = Info {
                    pages_left,
                    ..info()
                };
                let numbers = numbers(&info, &settings, &mut shaper());
                let last = numbers.last().unwrap();
                assert_eq!(numbers[0].x, side);
                assert_eq!(last.x + last.width, settings.screen.width - side);
                let gaps = numbers
                    .windows(2)
                    .map(|two| two[1].x - two[0].x - two[0].width);
                let gaps: Vec<u16> = gaps.collect();
                let (least, most) = (gaps.iter().min().unwrap(), gaps.iter().max().unwrap());
                assert!(most - least <= 1 && *least > 40, "{gaps:?}");
            }
        }
    }

    /// The widths of the parts without ink, from left to right, in some rows.
    fn blank_runs(image: &GrayImage, rows: std::ops::Range<usize>) -> Vec<usize> {
        let mut columns = [false; 1072];
        for row in image.pixels.chunks(1072).take(rows.end).skip(rows.start) {
            for (has_ink, &pixel) in columns.iter_mut().zip(row) {
                *has_ink |= pixel < 255;
            }
        }
        let runs = columns.split(|&has_ink| has_ink).map(<[bool]>::len);
        runs.filter(|&width| width > 0).collect()
    }

    #[test]
    fn a_long_title_has_the_whole_width() {
        // One word, which is cut right where the room ends.
        let mut info = info();
        info.chapter = "m".repeat(100);
        let gaps = blank_runs(&drawn(&info, 0), 1060..1110);
        assert!((48..52).contains(&gaps[0]), "{gaps:?}");
        assert!((48..100).contains(gaps.last().unwrap()), "{gaps:?}");
        assert!(gaps[1..gaps.len() - 1].iter().all(|&gap| gap < 20));
    }

    /// The middles of the five cells on the Clara.
    const CELL_MIDDLES: [i32; 5] = [107, 321, 536, 750, 964];
    const CHOICES: [Choice; 5] = [
        Choice::Contents,
        Choice::Search,
        Choice::GoToPage,
        Choice::Settings,
        Choice::CloseBook,
    ];

    #[test]
    fn a_tap_anywhere_in_a_cell_of_the_bar_means_its_choice() {
        let settings = Settings::default();
        let expected = CHOICES.map(Some);
        for info in [info(), info_with_back()] {
            // The bar is from 1258 to 1422.
            for y in [1258, 1310, 1380, 1421] {
                let hits = CELL_MIDDLES.map(|x| tap(&info, &settings, (x, y)));
                assert_eq!(hits, expected, "{y}");
            }
            // From edge to edge, with nothing between two cells.
            let ends = [0, 213, 214, 427, 428, 856, 857, 1071];
            let hits = ends.map(|x| tap(&info, &settings, (x, 1340)).unwrap());
            let cells = [0, 0, 1, 1, 2, 3, 4, 4];
            assert_eq!(hits, cells.map(|cell: usize| CHOICES[cell]));
        }
    }

    #[test]
    fn the_whole_row_of_the_way_back_means_it() {
        let settings = Settings::default();
        // From the rule below the numbers to the one above the bar.
        for (x, y) in [(0, 1170), (60, 1210), (536, 1210), (1071, 1257)] {
            let back = tap(&info_with_back(), &settings, (x, y));
            assert_eq!(back, Some(Choice::Back), "{x}, {y}");
        }
        // Without one, the row is not there.
        assert_eq!(tap(&info(), &settings, (536, 1210)), None);
    }

    #[test]
    fn a_tap_on_the_page_number_is_like_its_button() {
        let settings = Settings::default();
        // "69 of 520" ends at 48 + 172 px or so. The way back moves it up.
        for (info, up) in [(info(), 0), (info_with_back(), 88)] {
            let hits = [
                (60, 1160),
                (200, 1215),
                (270, 1160),
                (700, 1160),
                (1000, 1160),
            ]
            .map(|(x, y)| tap(&info, &settings, (x, y - up)));
            let page = Some(Choice::GoToPage);
            assert_eq!(hits, [page, page, None, None, None]);
            // The title above it.
            assert_eq!(tap(&info, &settings, (60, 1090 - up)), None);
        }
        let counting = Info {
            pages: Pages::Counting,
            pages_left: None,
            ..info()
        };
        let hit = tap(&counting, &settings, (60, 1160));
        assert_eq!(hit, Some(Choice::GoToPage));
    }

    #[test]
    fn a_tap_above_the_menu_means_none_of_its_choices() {
        for settings in [Settings::default(), narrow()] {
            for chapter in ["The Mill", ""] {
                for can_go_back in [false, true] {
                    let info = Info {
                        chapter: chapter.into(),
                        can_go_back,
                        ..info()
                    };
                    let top = i32::from(top(&info, &settings));
                    for above in 1..=12 {
                        // Over the page number, the percent and the last word.
                        let hits = [60, 330, 700].map(|x| tap(&info, &settings, (x, top - above)));
                        assert_eq!(hits, [None; 3], "{above} px, {chapter:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_touch_on_a_narrow_screen_finds_the_cells_where_they_are() {
        // Five cells of 157 or 158 px, from 1386 to 1550.
        let settings = narrow();
        let hits = [20, 230, 390, 550, 780].map(|x| tap(&info(), &settings, (x, 1450)));
        assert_eq!(hits, CHOICES.map(Some));
        let back = tap(&info_with_back(), &settings, (700, 1340));
        assert_eq!(back, Some(Choice::Back));
    }

    #[test]
    fn says_why_something_needs_the_page_count() {
        let mut info = info();
        info.is_refused = true;
        info.pages = Pages::Counting;
        let settings = Settings::default();
        assert!(title(&info, &settings).starts_with("Not yet"));
        info.pages = Pages::Unknown;
        assert!(title(&info, &settings).starts_with("Not possible"));
    }

    #[test]
    fn a_book_without_chapters_has_the_bookmarks_in_place_of_contents() {
        let (settings, place) = (Settings::default(), (107, 1340));
        let mut info = info();
        assert_eq!(tap(&info, &settings, place), Some(Choice::Contents));
        info.has_contents = false;
        assert_eq!(tap(&info, &settings, place), Some(Choice::Bookmarks));
        assert_eq!(cells(&info, &settings)[0].0.words, "Bookmarks");
    }

    /// The menu on an image that is all of one gray, with the book in a
    /// family.
    fn drawn(info: &Info, family: usize) -> GrayImage {
        let settings = Settings {
            family,
            ..Settings::default()
        };
        let mut image = GrayImage::new(settings.screen);
        image.pixels.fill(85);
        let mut canvas = Canvas {
            image: &mut image,
            painter: &mut Painter::default(),
            shaper: &mut shaper(),
            settings,
        };
        draw(info, &mut canvas);
        image
    }

    #[test]
    fn leaves_the_page_above_and_the_progress_box_below() {
        let is_all = |image: &GrayImage, from: u16, to: u16, gray: u8| {
            let rows = usize::from(from) * 1072..usize::from(to) * 1072;
            image.pixels[rows].iter().all(|&pixel| pixel == gray)
        };
        let mut info = info();
        for (can_go_back, chapter, expected) in [
            (false, "The Mill", 1027),
            (true, "The Mill", 1027 - 88),
            (false, "", 1027 + 90),
        ] {
            (info.can_go_back, info.chapter) = (can_go_back, chapter.into());
            let top = top(&info, &Settings::default());
            assert_eq!(top, expected);
            let image = drawn(&info, 0);
            // The box starts at 1422.
            assert!(is_all(&image, 0, top, 85));
            assert!(is_all(&image, top, top + 3, 0));
            assert!(is_all(&image, top + 3, top + 24, 255));
            assert!(is_all(&image, 1400, 1422, 255));
            assert!(is_all(&image, 1422, 1448, 85));
            // The rule above the bar, which stays where it is.
            assert!(is_all(&image, 1256, 1258, 0));
        }
    }

    #[test]
    fn is_in_amaron_whatever_font_the_book_has() {
        assert_eq!(drawn(&info(), 1), drawn(&info(), 0));
    }
}
