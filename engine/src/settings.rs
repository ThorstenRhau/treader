//! What the user can choose about the look of the text and the screen.

use crate::ui::progress;

/// The closest line spacing at which the letters of a line stay near enough to
/// it for the edges of the page.
const TIGHT: u16 = 110;

/// The defaults are the user's own on the Kobo Clara BW.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Settings {
    pub screen: Screen,
    /// The place of the font family in the list given to the shaper. Amaron,
    /// the default, is the first one there.
    pub family: usize,
    /// Text for which the book names a font of its own is in that font, and all
    /// else in `family`. The user chooses it for each book.
    pub book_fonts: bool,
    /// The text size in pixels.
    pub size: u16,
    /// From 100 to 900, where 400 is normal. Bold text is 300 heavier.
    pub weight: u16,
    /// Makes the strokes of any font bolder, in steps of about 0.15 pixels. It
    /// changes only the drawing, so all text stays in place.
    pub thickness: u8,
    /// From one baseline to the next, in percent of the text size.
    pub line_spacing: u16,
    pub margins: Margins,
    /// The height that the progress box takes from the text, right above the
    /// bottom margin. 0 shows no box.
    pub strip: u16,
    /// The indent of the first line, in percent of the text size.
    pub indent: u16,
    /// Straight right edge. Otherwise the text is aligned to the left, also
    /// where the book asks for a straight edge.
    pub justify: bool,
    pub hyphenate: bool,
    /// Every such turn of a page flashes the whole screen, which clears the
    /// traces of the old pages. It changes nothing in the look.
    pub turns_per_flash: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Screen {
    pub width: u16,
    pub height: u16,
    /// Pixels per inch.
    pub dpi: u16,
}

/// The space around the text, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Margins {
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
    pub left: u16,
}

impl Margins {
    /// The default width at the sides.
    pub const SIDE: u16 = 24;

    /// The margins that the user chooses with one value: it is that of the
    /// sides, and the top and the bottom have half of it.
    pub fn around(side: u16) -> Self {
        Margins {
            top: side / 2,
            right: side,
            bottom: side / 2,
            left: side,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            screen: Screen {
                width: 1072,
                height: 1448,
                dpi: 300,
            },
            family: 0,
            book_fonts: false,
            size: 38,
            weight: 400,
            thickness: 1,
            line_spacing: 125,
            margins: Margins::around(Margins::SIDE),
            strip: progress::STRIP,
            indent: 120,
            justify: false,
            hyphenate: true,
            turns_per_flash: 6,
        }
    }
}

impl Settings {
    pub fn text_width(&self) -> u16 {
        self.screen.width - self.margins.left - self.margins.right
    }

    /// Where the first line of a page starts.
    pub fn text_top(&self) -> u16 {
        self.margins.top + self.tight_room()
    }

    pub fn text_height(&self) -> u16 {
        let outside = self.margins.top + self.strip + self.margins.bottom;
        self.screen.height - outside - 2 * self.tight_room()
    }

    /// With lines closer than [`TIGHT`], the letters of the first line of a page
    /// reach higher above it and the tails of the last one further below it.
    /// Both ends of the text area keep this much free, so that nothing is cut
    /// off there.
    fn tight_room(&self) -> u16 {
        (self.size * TIGHT.saturating_sub(self.line_spacing)).div_ceil(200)
    }

    /// Justified text of 40 px in lines of 56 px, on a page of 960 px by ten
    /// lines with margins of 56 px. The tests keep these numbers when the
    /// defaults change.
    #[cfg(test)]
    pub fn for_tests() -> Self {
        Settings {
            screen: Screen {
                width: 960 + 2 * 56,
                height: 10 * 56 + 2 * 56,
                dpi: 300,
            },
            family: 0,
            book_fonts: false,
            size: 40,
            weight: 400,
            thickness: 1,
            line_spacing: 140,
            margins: Margins {
                top: 56,
                right: 56,
                bottom: 56,
                left: 56,
            },
            strip: 0,
            indent: 120,
            justify: true,
            hyphenate: true,
            turns_per_flash: 6,
        }
    }
}
