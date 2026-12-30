//! The head of the sheet for the settings and of a list: tabs or a title at the
//! left, a button at the right if there is one, and a rule below them.

use crate::layout::Area;
use crate::settings::Settings;
use crate::ui::{self, Align, BOLD, Button, Canvas, Label, RULE, TITLE, WORDS};

/// The look, in pixels. The whole head with the rule at its end.
pub(super) const HEIGHT: u16 = 98;
/// From the top of the head to the baseline of its words.
const BASELINE: u16 = 66;
/// The line under the chosen tab stands on the rule, and is wider than its words
/// by this much on both sides.
const MARK: u16 = 6;
const TAB_EDGE: u16 = 4;
/// Between two tabs.
const TAB_GAP: u16 = 56;
/// The button, and what a touch on a tab means, start this far below the top.
const ABOVE_BUTTON: u16 = 12;
const BUTTON_HEIGHT: u16 = 72;

pub(super) const TEXT: Label = Label::new("Text", 73);
pub(super) const LAYOUT: Label = Label::new("Layout", 116);
pub(super) const CONTENTS: Label = Label::new("Contents", 153);
pub(super) const BOOKMARKS: Label = Label::new("Bookmarks", 194);

/// Tabs from left to right, with the width of their words in bold, and the
/// number of the chosen one.
pub(super) struct Tabs {
    pub labels: &'static [Label],
    pub chosen: usize,
}

impl Tabs {
    /// Each tab with its area.
    fn areas(&self, settings: &Settings, top: u16) -> impl Iterator<Item = (&Label, Area)> {
        let mut x = ui::side(settings);
        self.labels.iter().map(move |label| {
            let area = Area {
                x,
                y: top + ABOVE_BUTTON,
                width: label.width + 2 * TAB_EDGE,
                height: BUTTON_HEIGHT,
            };
            x += area.width + TAB_GAP;
            (label, area)
        })
    }

    /// The tab that is not chosen, if there is one. There are at most two.
    pub(super) fn other<T>(&self, settings: &Settings, top: u16, means: T) -> Option<Button<T>> {
        let mut others = self.areas(settings, top).enumerate();
        let (_, (label, area)) = others.find(|&(number, _)| number != self.chosen)?;
        Some(Button {
            means,
            words: label.words,
            area,
            is_main: false,
        })
    }

    pub(super) fn draw(&self, top: u16, canvas: &mut Canvas) {
        let settings = canvas.settings;
        for (number, (label, area)) in self.areas(&settings, top).enumerate() {
            let is_chosen = number == self.chosen;
            let style = if is_chosen { BOLD } else { WORDS };
            let x = area.x + TAB_EDGE;
            canvas.text(label.words, style, x, top + BASELINE, Align::Left);
            if is_chosen {
                let mark = Area {
                    y: top + HEIGHT - RULE - MARK,
                    height: MARK,
                    ..area
                };
                canvas.image.fill(mark, 0);
            }
        }
        canvas.rule(top + HEIGHT - RULE);
    }
}

pub(super) fn draw_title(words: &str, canvas: &mut Canvas) {
    let side = ui::side(&canvas.settings);
    canvas.text(words, TITLE, side, BASELINE, Align::Left);
    canvas.rule(HEIGHT - RULE);
}

/// The button at the right margin.
pub(super) fn button<T>(
    settings: &Settings,
    top: u16,
    width: u16,
    words: &'static str,
    means: T,
) -> Button<T> {
    let area = Area {
        x: settings.screen.width - ui::side(settings) - width,
        y: top + ABOVE_BUTTON,
        width,
        height: BUTTON_HEIGHT,
    };
    Button {
        means,
        words,
        area,
        is_main: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{Shaper, amaron};

    #[test]
    fn the_tabs_are_as_wide_as_their_bold_words() {
        let mut shaper = Shaper::new(vec![amaron()], "en");
        let labels = [TEXT, LAYOUT, CONTENTS, BOOKMARKS];
        let kept = labels.each_ref().map(|label| label.width);
        let widths = labels.map(|label| ui::width(&mut shaper, label.words, BOLD));
        assert_eq!(kept, widths);
    }

    #[test]
    fn the_other_tab_is_beside_the_chosen_one() {
        let settings = Settings::default();
        let area = |chosen| {
            let tabs = Tabs {
                labels: &[TEXT, LAYOUT],
                chosen,
            };
            tabs.other(&settings, 100, ()).unwrap().area
        };
        let (layout, text) = (area(0), area(1));
        assert_eq!((text.x, text.width), (48, 81));
        assert_eq!((layout.x, layout.width), (48 + 81 + 56, 124));
        let alone = Tabs {
            labels: &[BOOKMARKS],
            chosen: 0,
        };
        assert!(alone.other(&settings, 0, ()).is_none());
    }
}
