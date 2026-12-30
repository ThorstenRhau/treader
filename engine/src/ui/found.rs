//! A match of a search on its page: gray behind its words, and a white bar with
//! the buttons for stepping through the matches. The bar is above the progress
//! box, or at the top of the screen if it would cover the match there.

use crate::layout::Area;
use crate::search::MOST;
use crate::settings::Settings;
use crate::ui::{self, Align, Button, Canvas, LINE, WORDS};

/// The gray behind the words of the match.
const MARK_GRAY: u8 = 221;
/// The look, in pixels. From the edge of the bar to the baseline of its words.
const FIRST_BASELINE: u16 = 58;
/// From there down to the buttons.
const BELOW_WORDS: u16 = 30;

/// The bar, and what it knows of the match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bar {
    /// The number of the match, from 0, and of all matches.
    pub number: usize,
    pub count: usize,
    pub is_similar: bool,
    /// The search stopped before the end of the book.
    pub is_cut: bool,
    /// The words of the match on the page.
    pub marked: Vec<Area>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Previous,
    Next,
    /// The list of the matches.
    Results,
    Close,
}

impl Bar {
    fn words(&self) -> String {
        let name = if self.is_similar { "Similar" } else { "Match" };
        let number = self.number + 1;
        match self.is_cut {
            true => format!("{name} {number} of the first {MOST}"),
            false => format!("{name} {number} of {}", self.count),
        }
    }

    /// Whether the bar is at the top, because the match is where it would be.
    fn is_at_top(&self, settings: &Settings) -> bool {
        let top = ui::bottom(settings) - height();
        self.marked.iter().any(|area| area.y + area.height > top)
    }

    fn area(&self, settings: &Settings) -> Area {
        let y = match self.is_at_top(settings) {
            true => 0,
            false => ui::bottom(settings) - height(),
        };
        Area {
            x: 0,
            y,
            width: settings.screen.width,
            height: height(),
        }
    }
}

fn height() -> u16 {
    FIRST_BASELINE + BELOW_WORDS + ui::BUTTON_HEIGHT + ui::BELOW_BUTTONS
}

pub fn draw(bar: &Bar, canvas: &mut Canvas) {
    let settings = canvas.settings;
    for &area in &bar.marked {
        canvas.image.shade(area, MARK_GRAY);
    }
    let area = bar.area(&settings);
    match bar.is_at_top(&settings) {
        true => {
            canvas.image.fill(area, 255);
            let line = Area {
                y: area.y + area.height - LINE,
                height: LINE,
                ..area
            };
            canvas.image.fill(line, 0);
        }
        false => canvas.panel(area.y),
    }
    let baseline = area.y + FIRST_BASELINE;
    let side = ui::side(&settings);
    canvas.text(&bar.words(), WORDS, side, baseline, Align::Left);
    canvas.buttons(&buttons(bar, &settings));
}

pub fn hit(bar: &Bar, settings: &Settings, at: (i32, i32)) -> Option<Choice> {
    ui::hit(&buttons(bar, settings), at)
}

/// Whether a touch is on the page beside the bar. Below a bar at the bottom is
/// only the progress box.
pub fn is_outside(bar: &Bar, settings: &Settings, (_, y): (i32, i32)) -> bool {
    match bar.is_at_top(settings) {
        true => y >= height().into(),
        false => y < bar.area(settings).y.into(),
    }
}

/// Each button keeps its place when another is missing. A narrow screen has no
/// room for "Close", which a tap on the page does too.
fn buttons(bar: &Bar, settings: &Settings) -> Vec<Button<Choice>> {
    let area = bar.area(settings);
    let top = ui::row(area.y + area.height, 0);
    let is_narrow = ui::is_narrow(settings);
    let columns = if is_narrow { 3 } else { 4 };
    let is_last = bar.number + 1 == bar.count;
    let buttons = [
        (bar.number > 0, "Previous", Choice::Previous),
        (!is_last, "Next", Choice::Next),
        (true, "Results", Choice::Results),
        (!is_narrow, "Close", Choice::Close),
    ];
    let numbered = (0..).zip(buttons).filter(|(_, (is_there, ..))| *is_there);
    numbered
        .map(|(column, (_, words, choice))| {
            Button::in_columns(settings, columns, column, top, words, choice)
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::draw::{GrayImage, Painter};
    use crate::text::{Shaper, amaron};

    /// The bar for a match with one marked word, whose top is at a height.
    pub fn bar(number: usize, y: u16) -> Bar {
        let word = Area {
            x: 300,
            y,
            width: 120,
            height: 50,
        };
        Bar {
            number,
            count: 20,
            is_similar: false,
            is_cut: false,
            marked: vec![word],
        }
    }

    fn screens() -> [Settings; 2] {
        [(1072, 1448), (788, 1576)].map(|(width, height)| {
            let mut settings = Settings::default();
            (settings.screen.width, settings.screen.height) = (width, height);
            settings
        })
    }

    #[test]
    fn says_which_match_it_is() {
        let mut bar = bar(2, 100);
        assert_eq!(bar.words(), "Match 3 of 20");
        bar.is_similar = true;
        assert_eq!(bar.words(), "Similar 3 of 20");
        (bar.count, bar.is_cut) = (100, true);
        assert_eq!(bar.words(), "Similar 3 of the first 100");
        bar.is_similar = false;
        assert_eq!(bar.words(), "Match 3 of the first 100");
    }

    #[test]
    fn a_touch_finds_the_buttons_and_the_page() {
        let [clara, narrow] = screens();
        let (previous, next) = (Some(Choice::Previous), Some(Choice::Next));
        let (results, close) = (Some(Choice::Results), Some(Choice::Close));
        let columns = |settings, bar: &Bar, y| {
            // The middles of the four columns.
            [158, 410, 662, 914].map(|x| hit(bar, settings, (x, y)))
        };
        for (number, expected) in [
            (0, [None, next, results, close]),
            (5, [previous, next, results, close]),
            (19, [previous, None, results, close]),
        ] {
            assert_eq!(columns(&clara, &bar(number, 100), 1340), expected);
            // The same at the top of the screen.
            assert_eq!(columns(&clara, &bar(number, 1300), 130), expected);
        }
        let thirds = [130, 390, 650].map(|x| hit(&bar(5, 100), &narrow, (x, 1460)));
        assert_eq!(thirds, [previous, next, results]);

        let is_page = |bar: &Bar, y| is_outside(bar, &clara, (500, y));
        // From 1208 down to the progress box, and up to 213.
        assert_eq!(
            [1207, 1208, 1447].map(|y| is_page(&bar(5, 100), y)),
            [true, false, false]
        );
        assert_eq!(
            [0, 213, 214].map(|y| is_page(&bar(5, 1300), y)),
            [false, false, true]
        );
    }

    #[test]
    fn marks_the_match_alone_and_never_covers_it() {
        for settings in screens() {
            // The bar at the bottom starts this far down. A mark of 50 px that
            // ends there is still above it.
            let top = ui::bottom(&settings) - height();
            for y in [0, 200, top - 51, top - 50, top - 49, top, top + 150] {
                let bar = bar(5, y);
                let mut image = GrayImage::new(settings.screen);
                // Black, gray and white in every row.
                let page = [0, 100, 255, 255].into_iter().cycle();
                image
                    .pixels
                    .iter_mut()
                    .zip(page)
                    .for_each(|(to, from)| *to = from);
                let page = image.pixels.clone();
                draw(
                    &bar,
                    &mut Canvas {
                        image: &mut image,
                        painter: &mut Painter::default(),
                        shaper: &mut Shaper::new(vec![amaron()], "en"),
                        settings,
                    },
                );
                let covered = bar.area(&settings);
                let is_in = |area: Area, at: usize| {
                    let at = (at % image.width, at / image.width);
                    ui::contains(area, (at.0 as i32, at.1 as i32))
                };
                for (at, (&now, &before)) in image.pixels.iter().zip(&page).enumerate() {
                    if is_in(bar.marked[0], at) {
                        assert_eq!(now, before.min(MARK_GRAY), "{y}");
                    } else if !is_in(covered, at) {
                        assert_eq!(now, before, "{y}");
                    }
                }
            }
        }
    }
}
