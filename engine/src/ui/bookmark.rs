//! The sign of a bookmark, a black folded corner at the top right of the page,
//! and the corner of the screen where a tap sets and removes one.

use crate::draw::GrayImage;
use crate::layout::Area;
use crate::settings::Settings;
use crate::ui;

/// The length of the two sides of the sign at the edges of the screen, in
/// pixels. In margins of 24 px and more, it covers no text.
const SIGN: u16 = 32;
/// The height and width of the corner of the screen that a tap means.
const CORNER: u16 = 130;

pub fn draw(image: &mut GrayImage, settings: &Settings) {
    for y in 0..SIGN - 1 {
        let width = SIGN - 1 - y;
        let row = Area {
            x: settings.screen.width - width,
            y,
            width,
            height: 1,
        };
        image.fill(row, 0);
    }
}

pub fn is_in_corner(settings: &Settings, at: (i32, i32)) -> bool {
    let corner = Area {
        x: settings.screen.width - CORNER,
        y: 0,
        width: CORNER,
        height: CORNER,
    };
    ui::contains(corner, at)
}
