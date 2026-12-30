//! What is on the screen: the book, or one message.

use engine::blocks::{Block, Content, Run, Section, Text};
use engine::draw::{GrayImage, Painter};
use engine::layout::{Layout, MainStyle};
use engine::settings::{Margins, Screen, Settings};
use engine::style::{Length, Style};
use engine::text::{Shaper, built_in};
use pocketbook::host::{Action, Event, Host, Refresh};

/// From the sides of the screen to the words of a message, in pixels.
const MARGIN: u16 = 80;

pub enum Shown {
    Book(Box<Host>),
    /// Why there is no book. It stays until a tap, of which the end is enough:
    /// InkView drops an up without a down, so the tap that started the program
    /// does not reach it.
    Message {
        page: Vec<u8>,
    },
}

impl Shown {
    pub fn message(screen: Screen, words: &str) -> Self {
        Shown::Message {
            page: draw(screen, words),
        }
    }

    /// The pixels of the screen, as [`Host::page`] gives them.
    pub fn page(&mut self) -> &[u8] {
        match self {
            Shown::Book(host) => host.page(),
            Shown::Message { page } => page,
        }
    }

    pub fn handle(&mut self, event: Event) -> Vec<Action> {
        if let Shown::Book(host) = self {
            return host.handle(event);
        }
        match event {
            Event::Show => vec![Action::Draw(Refresh::Flash)],
            Event::Up(_) | Event::Key(_) | Event::Leave | Event::Hidden { is_locked: false } => {
                vec![Action::Close]
            }
            _ => Vec::new(),
        }
    }
}

/// A page with one paragraph of the words, where `\n` starts a new line.
fn draw(screen: Screen, words: &str) -> Vec<u8> {
    let settings = Settings {
        screen,
        margins: Margins::around(MARGIN),
        strip: 0,
        indent: 0,
        hyphenate: false,
        ..Settings::default()
    };
    let style = Style::default();
    let text = Text {
        text: words.into(),
        runs: vec![Run {
            range: 0..words.len(),
            style: style.text,
        }],
        ..Text::default()
    };
    let block = Block {
        position: 0,
        content: Content::Text(text),
        page_break: false,
        heading: None,
        align: style.align,
        indent: Length::default(),
        margin_top: Length::default(),
        margin_bottom: Length::default(),
        margin_left: Length::default(),
        margin_right: Length::default(),
        marker: None,
        list_inset: 0.0,
        cell: None,
    };
    let section = Section {
        blocks: vec![block],
        ..Section::default()
    };
    let main = MainStyle::of(&section.blocks);
    let mut shaper = Shaper::new(built_in(), "en");
    let mut layout = Layout::new(section, main, settings);
    while layout.advance(&mut shaper) {}
    let page = layout.page(0, &mut shaper);
    let mut image = GrayImage::new(screen);
    let thickness = settings.thickness;
    Painter::default().draw(&page, thickness, &mut shaper, |_| None, &mut image);
    image.pixels
}

#[cfg(test)]
mod tests {
    use engine::reader::Turn;

    use super::*;

    const SCREEN: Screen = Screen {
        width: 1264,
        height: 1680,
        dpi: 300,
    };
    const CLOSE: [Action; 1] = [Action::Close];
    const AT: (i32, i32) = (600, 800);

    fn message() -> Shown {
        Shown::message(SCREEN, "No book.\n\nTap to close.")
    }

    #[test]
    fn a_message_is_drawn_inside_its_margins() {
        let page = message().page().to_vec();
        assert_eq!(page.len(), 1264 * 1680);
        let inked: Vec<usize> = (0..page.len()).filter(|&at| page[at] < 128).collect();
        assert!(!inked.is_empty());
        for at in inked {
            let (x, y) = (at % 1264, at / 1264);
            assert!((60..1204).contains(&x) && (20..840).contains(&y), "{x},{y}");
        }
        // Each reason looks different.
        let other = Shown::message(SCREEN, "Another reason.").page().to_vec();
        assert!(other != page);
    }

    #[test]
    fn a_message_is_shown_and_ends_at_a_tap() {
        let mut shown = message();
        assert_eq!(shown.handle(Event::Show), [Action::Draw(Refresh::Flash)]);
        assert_eq!(shown.handle(Event::Down(AT)), []);
        assert_eq!(shown.handle(Event::Up(AT)), CLOSE);
    }

    #[test]
    fn a_message_ends_at_a_button_at_home_and_at_usb_but_not_at_a_lock() {
        for event in [
            Event::Up(AT),
            Event::Key(Turn::Next),
            Event::Hidden { is_locked: false },
            Event::Leave,
        ] {
            assert_eq!(message().handle(event), CLOSE, "{event:?}");
        }
        for event in [
            Event::Down(AT),
            Event::Move(AT),
            Event::Cancel,
            Event::Hidden { is_locked: true },
            Event::Save,
            Event::Prepare,
            Event::Notice,
            Event::Hold,
        ] {
            assert_eq!(message().handle(event), [], "{event:?}");
        }
    }
}
