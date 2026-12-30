//! The sheet for the settings, white above the progress box, with two tabs:
//! "Text" has the size, the letter thickness and the font, and "Layout" all
//! else and the version of tReader. The page above it shows the choices.

use crate::choices::{Setting, Switch};
use crate::layout::Area;
use crate::settings::Settings;
use crate::ui::head::{self, Tabs};
use crate::ui::{
    self, AFTER, Align, BOLD, BUTTON_BASELINE, BUTTON_HEIGHT, Button, Canvas, DIGIT, LINE, Label,
    MINUS, PLUS, ROW_GAP, SMALL, TITLE, WORDS, icons, words,
};

/// The version of tReader, which the scripts that build for a device take from
/// Git with `scripts/version`. Another build has none.
const VERSION: &str = match option_env!("TREADER_VERSION") {
    Some(version) => version,
    None => "dev",
};

/// A row of a tab.
enum Row {
    /// A number between two buttons that step it down and up.
    Steps(Setting),
    /// The button with the name of the font, which opens the list of fonts.
    Font,
    /// A check box for each setting that is on or off.
    Switches,
}

/// The rows of each tab, from the top down.
const TEXT: [Row; 3] = [
    Row::Steps(Setting::Size),
    Row::Steps(Setting::Thickness),
    Row::Font,
];
const LAYOUT: [Row; 4] = [
    Row::Steps(Setting::LineSpacing),
    Row::Steps(Setting::Margins),
    Row::Steps(Setting::Refresh),
    Row::Switches,
];
const TABS: [Label; 2] = [head::TEXT, head::LAYOUT];

/// The look, in pixels. What a message about a font adds above the rows, and
/// from its baseline down to them.
const MESSAGE_HEIGHT: u16 = 64;
const BELOW_MESSAGE: u16 = 36;
const DONE_WIDTH: u16 = 200;
/// The button with the font: from its sides to the name and the sign, which is
/// also the least space between the two, and the width of the sign.
const FONT_EDGE: u16 = 30;
const FONT_SIGN: u16 = 14;
/// A check box.
const BOX: u16 = 44;
const BOX_EDGE: u16 = 3;
const BOX_CORNER: u16 = 6;
/// What the version takes below the rows, and from its baseline down to the end
/// of the sheet.
const VERSION_HEIGHT: u16 = 44;
const BELOW_VERSION: u16 = 43;

const JUSTIFIED: Label = Label::new("Justified", 140);
const PROGRESS_BAR: Label = Label::new("Progress bar", 213);

/// Which tab it is, and what it shows besides the settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Info {
    Text {
        /// The name of the family that the page is in.
        font: String,
        /// The family that the user just chose and that cannot be read.
        unreadable: Option<String>,
    },
    Layout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// A step down.
    Less(Setting),
    /// A step up.
    More(Setting),
    /// The other value.
    Flip(Switch),
    /// The list of font families.
    Fonts,
    /// To the other tab.
    Other,
    /// Leaves the sheet.
    Done,
}

/// Draws a tab over a page.
pub fn draw(info: &Info, canvas: &mut Canvas) {
    let settings = canvas.settings;
    let top = top(info, &settings);
    canvas.panel(top);
    tabs(info).draw(top + LINE, canvas);
    let side = ui::side(&settings);
    let right = settings.screen.width - side;
    for (row, top) in rows(info, &settings) {
        let baseline = top + BUTTON_BASELINE;
        match (row, info) {
            (&Row::Steps(setting), _) => {
                canvas.text(name(setting, &settings), WORDS, side, baseline, Align::Left);
                let value = value_words(setting, &settings);
                let middle = right - steps_width(&settings) / 2;
                canvas.text(&value, BOLD, middle, baseline, Align::Middle);
            }
            (Row::Font, Info::Text { font, .. }) => {
                canvas.text("Font", WORDS, side, baseline, Align::Left);
                draw_font(font, font_area(&settings, top), canvas);
            }
            _ => draw_checks(top, canvas),
        }
    }
    canvas.buttons(&buttons(info, &settings));
    match info {
        Info::Text { unreadable, .. } => {
            if let Some(name) = unreadable {
                let message = format!("Cannot read the font {name}.");
                let message = ui::cut(canvas.shaper, &message, TITLE, right - side);
                let baseline = rows_top(info, &settings) - BELOW_MESSAGE;
                canvas.text(&message, TITLE, side, baseline, Align::Left);
            }
        }
        Info::Layout => draw_version(VERSION, canvas),
    }
}

/// The button with the name of the font at its left.
fn draw_font(name: &str, area: Area, canvas: &mut Canvas) {
    icons::frame(canvas.image, area, ui::BUTTON_EDGE, ui::CORNER);
    let baseline = area.y + BUTTON_BASELINE;
    let end = area.x + area.width - FONT_EDGE;
    canvas.put(AFTER, DIGIT, end, baseline, Align::Right);
    let before_sign = Area {
        width: area.width - FONT_EDGE - FONT_SIGN,
        ..area
    };
    let x = area.x + FONT_EDGE;
    let name = ui::cut(canvas.shaper, name, BOLD, before_sign.width - 2 * FONT_EDGE);
    canvas.text_inside(before_sign, &name, BOLD, x, baseline, Align::Left);
}

/// The check boxes with their words right of them.
fn draw_checks(top: u16, canvas: &mut Canvas) {
    let settings = canvas.settings;
    for (switch, label, x) in checks(&settings) {
        let area = Area {
            x,
            y: top + (BUTTON_HEIGHT - BOX) / 2,
            width: BOX,
            height: BOX,
        };
        icons::frame(canvas.image, area, BOX_EDGE, BOX_CORNER);
        if switch.is_on(&settings) {
            let inside = (BOX - icons::TICK_SIZE) / 2;
            icons::TICK.draw(canvas.image, x + inside, area.y + inside);
        }
        let word = x + BOX + box_gap(&settings);
        let baseline = top + BUTTON_BASELINE;
        canvas.text(label.words, WORDS, word, baseline, Align::Left);
    }
}

pub(super) fn draw_version(version: &str, canvas: &mut Canvas) {
    let settings = canvas.settings;
    let right = settings.screen.width - ui::side(&settings);
    let baseline = ui::bottom(&settings) - BELOW_VERSION;
    let version = format!("Version {version}");
    canvas.text(&version, SMALL, right, baseline, Align::Right);
}

/// What a touch in the sheet means.
pub fn hit(info: &Info, settings: &Settings, at: (i32, i32)) -> Option<Choice> {
    let mut all = buttons(info, settings);
    let head = top(info, settings) + LINE;
    all.extend(tabs(info).other(settings, head, Choice::Other));
    for (row, top) in rows(info, settings) {
        match row {
            Row::Steps(_) => {}
            Row::Font => all.push(part(font_area(settings, top), Choice::Fonts)),
            Row::Switches => all.extend(check_parts(settings, top)),
        }
    }
    ui::hit(&all, at)
}

/// The top of the sheet, which is as low as its rows allow.
pub fn top(info: &Info, settings: &Settings) -> u16 {
    let message = match info {
        Info::Text {
            unreadable: Some(_),
            ..
        } => MESSAGE_HEIGHT,
        _ => 0,
    };
    rows_top(info, settings) - ROW_GAP - message - head::HEIGHT - LINE
}

fn tabs(info: &Info) -> Tabs {
    Tabs {
        labels: &TABS,
        chosen: match info {
            Info::Text { .. } => 0,
            Info::Layout => 1,
        },
    }
}

/// The top of the highest row.
fn rows_top(info: &Info, settings: &Settings) -> u16 {
    rows(info, settings).next().map_or(0, |(_, top)| top)
}

/// The rows of a tab with their tops, from the top down.
fn rows(info: &Info, settings: &Settings) -> impl Iterator<Item = (&'static Row, u16)> {
    let (rows, below): (&[Row], u16) = match info {
        Info::Text { .. } => (&TEXT, 0),
        Info::Layout => (&LAYOUT, VERSION_HEIGHT),
    };
    let bottom = ui::bottom(settings) - below;
    // Rows of buttons count upwards, from the lowest one.
    let numbers = (0..rows.len() as u16).rev();
    rows.iter()
        .zip(numbers.map(move |number| ui::row(bottom, number)))
}

fn name(setting: Setting, settings: &Settings) -> &'static str {
    match setting {
        Setting::Size => "Size",
        Setting::Thickness => "Thickness",
        Setting::LineSpacing => words::line_spacing(settings),
        Setting::Margins => "Margins",
        Setting::Refresh => "Full refresh",
    }
}

fn value_words(setting: Setting, settings: &Settings) -> String {
    let value = setting.value(settings);
    match setting {
        Setting::LineSpacing => format!("{value}%"),
        Setting::Refresh if value == 1 => "1 page".into(),
        Setting::Refresh => format!("{value} pages"),
        _ => setting.shown(value),
    }
}

/// The width of the button for a step.
fn step_width(settings: &Settings) -> u16 {
    if ui::is_narrow(settings) { 130 } else { 160 }
}

/// The width of a number with its two buttons, and of the button with the font.
fn steps_width(settings: &Settings) -> u16 {
    let value = if ui::is_narrow(settings) { 190 } else { 280 };
    value + 2 * step_width(settings)
}

fn font_area(settings: &Settings, top: u16) -> Area {
    let width = steps_width(settings);
    Area {
        x: settings.screen.width - ui::side(settings) - width,
        y: top,
        width,
        height: BUTTON_HEIGHT,
    }
}

/// From a check box to its word.
fn box_gap(settings: &Settings) -> u16 {
    if ui::is_narrow(settings) { 14 } else { 20 }
}

/// The switches with the words and the left sides of their check boxes. They
/// reach from margin to margin, with equal space between them.
fn checks(settings: &Settings) -> [(Switch, &'static Label, u16); 3] {
    let hyphenation = words::hyphenation(settings);
    let width = |label: &Label| BOX + box_gap(settings) + label.width;
    let side = ui::side(settings);
    let last = settings.screen.width - side - width(&PROGRESS_BAR);
    let first_end = side + width(&JUSTIFIED);
    let space = last - first_end - width(hyphenation);
    [
        (Switch::Justify, &JUSTIFIED, side),
        (Switch::Hyphenate, hyphenation, first_end + space / 2),
        (Switch::Progress, &PROGRESS_BAR, last),
    ]
}

/// The three parts of the row with the check boxes. They meet in the middle
/// between a word and the next box, because three parts of one width would cut
/// through the box for hyphenation, on a wide screen and on a narrow one.
fn check_parts(settings: &Settings, top: u16) -> [Button<Choice>; 3] {
    let checks = checks(settings);
    let border = |number: usize| {
        let (_, label, x) = checks[number];
        let end = x + BOX + box_gap(settings) + label.width;
        end.midpoint(checks[number + 1].2)
    };
    let side = ui::side(settings);
    let ends = [side, border(0), border(1), settings.screen.width - side];
    [0, 1, 2].map(|number| {
        let area = Area {
            x: ends[number],
            y: top,
            width: ends[number + 1] - ends[number],
            height: BUTTON_HEIGHT,
        };
        part(area, Choice::Flip(checks[number].0))
    })
}

/// A part of the sheet that a touch can mean, and that is not drawn as a button.
fn part(area: Area, means: Choice) -> Button<Choice> {
    Button {
        means,
        words: "",
        area,
        is_main: false,
    }
}

/// The buttons in the usual look.
fn buttons(info: &Info, settings: &Settings) -> Vec<Button<Choice>> {
    let head = top(info, settings) + LINE;
    let mut buttons = vec![head::button(
        settings,
        head,
        DONE_WIDTH,
        "Done",
        Choice::Done,
    )];
    for (row, top) in rows(info, settings) {
        if let &Row::Steps(setting) = row {
            let steps = font_area(settings, top);
            let width = step_width(settings);
            let right = steps.x + steps.width - width;
            for (x, words, means) in [
                (steps.x, MINUS, Choice::Less(setting)),
                (right, PLUS, Choice::More(setting)),
            ] {
                buttons.push(Button {
                    means,
                    words,
                    area: Area { x, width, ..steps },
                    is_main: false,
                });
            }
        }
    }
    buttons
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{Shaper, amaron};

    fn text() -> Info {
        Info::Text {
            font: "Amaron".into(),
            unreadable: None,
        }
    }

    fn narrow() -> Settings {
        let mut settings = Settings::default();
        (settings.screen.width, settings.screen.height) = (788, 1576);
        settings
    }

    #[test]
    fn a_tap_on_the_text_tab_finds_what_it_is_on() {
        let settings = Settings::default();
        let tap = |x, y| hit(&text(), &settings, (x, y));
        for (y, setting) in [(1124, Setting::Size), (1232, Setting::Thickness)] {
            // Minus lowers the number, plus raises it.
            assert_eq!(tap(504, y), Some(Choice::Less(setting)));
            assert_eq!(tap(944, y), Some(Choice::More(setting)));
            // The name and the value are no buttons.
            assert_eq!([tap(100, y), tap(724, y)], [None, None]);
        }
        // The whole button with the font, but not the word before it.
        assert_eq!(
            [430, 724, 1020].map(|x| tap(x, 1340)),
            [Some(Choice::Fonts); 3]
        );
        assert_eq!(tap(100, 1340), None);
    }

    #[test]
    fn a_tap_on_the_layout_tab_finds_what_it_is_on() {
        let settings = Settings::default();
        let tap = |x, y| hit(&Info::Layout, &settings, (x, y));
        for (y, setting) in [
            (972, Setting::LineSpacing),
            (1080, Setting::Margins),
            (1188, Setting::Refresh),
        ] {
            assert_eq!(tap(504, y), Some(Choice::Less(setting)));
            assert_eq!(tap(944, y), Some(Choice::More(setting)));
            assert_eq!([tap(100, y), tap(724, y)], [None, None]);
        }
        // The version.
        assert_eq!(tap(950, 1370), None);
    }

    #[test]
    fn a_tap_on_a_check_box_or_its_word_flips_its_setting() {
        for (settings, y) in [(Settings::default(), 1296), (narrow(), 1424)] {
            let gap = box_gap(&settings);
            for (switch, label, x) in checks(&settings) {
                let word = x + BOX + gap;
                let end = word + label.width - 1;
                for x in [x, x + BOX - 1, word, end] {
                    let choice = hit(&Info::Layout, &settings, (x.into(), y));
                    assert_eq!(choice, Some(Choice::Flip(switch)), "{x}");
                }
            }
            // The middles of the thirds of the row, too.
            let side = ui::side(&settings);
            let width = settings.screen.width - 2 * side;
            let thirds = [1, 3, 5].map(|sixth| i32::from(side + width * sixth / 6));
            let hits = thirds.map(|x| hit(&Info::Layout, &settings, (x, y)));
            let expected = [Switch::Justify, Switch::Hyphenate, Switch::Progress];
            assert_eq!(hits, expected.map(|switch| Some(Choice::Flip(switch))));
        }
    }

    #[test]
    fn a_tap_in_the_head_shows_the_other_tab_or_leaves_the_sheet() {
        for (settings, done) in [(Settings::default(), 924), (narrow(), 664)] {
            let side = i32::from(ui::side(&settings));
            let (text_tab, layout_tab) = (side + 42, side + 200);
            for (info, tabs) in [
                (text(), [None, Some(Choice::Other)]),
                (Info::Layout, [Some(Choice::Other), None]),
            ] {
                let y = i32::from(top(&info, &settings)) + 50;
                let tap = |x| hit(&info, &settings, (x, y));
                assert_eq!([tap(text_tab), tap(layout_tab)], tabs);
                assert_eq!(tap(done), Some(Choice::Done));
                assert_eq!(tap(done - 130), None);
                // The page right above the sheet.
                let above = i32::from(top(&info, &settings)) - 1;
                for x in [text_tab, layout_tab, done] {
                    assert_eq!(hit(&info, &settings, (x, above)), None);
                }
            }
        }
    }

    #[test]
    fn a_message_moves_the_tabs_and_done_up_and_not_the_rows() {
        let info = Info::Text {
            font: "Amaron".into(),
            unreadable: Some("Otherata".into()),
        };
        let tap = |x, y| hit(&info, &Settings::default(), (x, y));
        // The sheet starts at 895, and "Layout" and "Done" are from 910 to 981.
        for y in [911, 945, 980] {
            assert_eq!(tap(250, y), Some(Choice::Other), "{y}");
            assert_eq!(tap(924, y), Some(Choice::Done), "{y}");
        }
        // The message, where the two are without one.
        assert_eq!([tap(250, 1020), tap(924, 1020)], [None, None]);
        assert_eq!(tap(504, 1124), Some(Choice::Less(Setting::Size)));
    }

    #[test]
    fn a_touch_on_a_narrow_screen_finds_the_buttons_where_they_are() {
        // Minus is from 314 to 443 and plus from 634 to 763.
        let settings = narrow();
        let tap = |info: &Info, x, y| hit(info, &settings, (x, y));
        let size = [320, 440, 640, 760].map(|x| tap(&text(), x, 1252));
        let (less, more) = (Choice::Less(Setting::Size), Choice::More(Setting::Size));
        assert_eq!(size, [less, less, more, more].map(Some));
        assert_eq!(tap(&text(), 540, 1252), None);
        assert_eq!(tap(&text(), 540, 1468), Some(Choice::Fonts));
        let spacing = tap(&Info::Layout, 320, 1100);
        assert_eq!(spacing, Some(Choice::Less(Setting::LineSpacing)));
    }

    #[test]
    fn is_as_low_as_it_can_be_and_higher_with_a_message() {
        let settings = Settings::default();
        assert_eq!(top(&text(), &settings), 959);
        assert_eq!(top(&Info::Layout, &settings), 807);
        let info = Info::Text {
            font: "Amaron".into(),
            unreadable: Some("Otherata".into()),
        };
        assert_eq!(top(&info, &settings), 895);
    }

    #[test]
    fn the_words_of_the_check_boxes_have_the_width_that_is_kept() {
        let mut shaper = Shaper::new(vec![amaron()], "en");
        let labels = [JUSTIFIED, words::HYPHENATION, words::HYPHENS, PROGRESS_BAR];
        let kept = labels.each_ref().map(|label| label.width);
        let widths = labels.map(|label| ui::width(&mut shaper, label.words, WORDS));
        assert_eq!(kept, widths);
    }

    #[test]
    fn says_the_values() {
        let mut settings = Settings {
            size: 44,
            line_spacing: 140,
            ..Settings::default()
        };
        let said = [
            Setting::Size,
            Setting::Thickness,
            Setting::LineSpacing,
            Setting::Margins,
            Setting::Refresh,
        ]
        .map(|setting| value_words(setting, &settings));
        assert_eq!(said, ["10.5", "1", "140%", "24", "6 pages"]);
        // A whole size has no decimal.
        settings.size = 38;
        assert_eq!(value_words(Setting::Size, &settings), "9");
        settings.turns_per_flash = 1;
        assert_eq!(value_words(Setting::Refresh, &settings), "1 page");
    }

    #[test]
    fn has_the_version_of_a_build_without_one() {
        // The tests are built without a version.
        assert_eq!(VERSION, "dev");
    }
}
