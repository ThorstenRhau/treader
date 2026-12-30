//! Draws one page of a book to a PNG file, for looking at pages:
//!
//! ```text
//! render <book.epub> <spine item> <page> <image.png>
//! ```
//!
//! Items and pages count from 0. `TREADER_SETTINGS` names a file like the
//! reader's `settings.txt`, whose values replace the defaults, except the font.
//! `TREADER_WIDTH`, `TREADER_HEIGHT`, `TREADER_SIZE`, `TREADER_WEIGHT` and
//! `TREADER_THICKNESS` replace those, `TREADER_FAMILY` names another family than
//! Amaron, from the folder in `TREADER_FONTS` if it is not built in,
//! `TREADER_JUSTIFY` turns justification on, and `TREADER_BOOK_FONTS` draws
//! with the fonts that the book carries.

mod common;

use std::env;
use std::error::Error;

use engine::draw::{GrayImage, Painter};

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [book, item, page, out] = &arguments[..] else {
        return Err("usage: render <book.epub> <spine item> <page> <image.png>".into());
    };
    let settings = common::settings();
    let (book, mut layout, mut shaper) = common::open(book, item.parse()?, settings)?;
    let page: usize = page.parse()?;
    if page >= layout.page_count() {
        return Err(format!("the item has {} pages", layout.page_count()).into());
    }
    let page = layout.page(page, &mut shaper);
    let mut image = GrayImage::new(settings.screen);
    let read = |path: &str| book.read(path).ok();
    Painter::default().draw(&page, settings.thickness, &mut shaper, read, &mut image);
    common::write_png(out, &image)
}
