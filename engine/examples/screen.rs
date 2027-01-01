//! Opens a book as a device does, touches the screen, and draws what it shows to
//! a PNG file:
//!
//! ```text
//! screen <book.epub> <page> <image.png> [<touch>...]
//! ```
//!
//! Pages count from 1 through the whole book. A touch is a tap at a place in
//! pixels, such as `500,300`, or `next` or `previous` for a swipe. The same
//! variables as in `render` replace the default settings, and the touches can
//! change them. With `TREADER_UNCOUNTED`, the pages are not counted after the
//! book is opened.

mod common;

use std::error::Error;
use std::path::PathBuf;
use std::{env, fs, process};

use engine::choices::Choices;
use engine::draw::GrayImage;
use engine::session::Session;

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [book, page, out, touches @ ..] = &arguments[..] else {
        return Err("usage: screen <book.epub> <page> <image.png> [<touch>...]".into());
    };
    // So that a book given in the wrong place is not written over.
    if !out.ends_with(".png") {
        return Err("the image must end in .png".into());
    }
    // The place goes through the file with the places, so that the jump there
    // is none for the session that is drawn.
    let folder = env::temp_dir().join(format!("treader-screen-{}", process::id()));
    fs::create_dir(&folder)?;
    if common::book_fonts() {
        // As if the user had chosen them for this book before.
        fs::write(folder.join("book-fonts"), format!("{book}\n"))?;
    }
    let open = || {
        let (places, families) = (folder.join("places"), common::families());
        Session::open(book, places, common::settings(), families)
    };
    let mut session = open()?;
    session.work(&mut || false);
    session.go_to_page(page.parse()?);
    session.save()?;
    if env::var_os("TREADER_UNCOUNTED").is_some() {
        fs::remove_dir_all(folder.join("cache"))?;
    }
    let mut session = open()?;
    // What a touch changes is written there, and not to the reader's file.
    session.keep_choices(Choices {
        file: folder.join("settings.txt"),
        fonts: PathBuf::from(env::var_os("TREADER_FONTS").unwrap_or_default()),
        font: env::var("TREADER_FAMILY").unwrap_or_else(|_| "Amaron".into()),
    });

    for touch in touches {
        let (from, to) = match touch.as_str() {
            "next" => ((900, 700), (300, 700)),
            "previous" => ((300, 700), (900, 700)),
            place => {
                let (x, y) = place.split_once(',').ok_or("a tap is x,y")?;
                let at = (x.parse()?, y.parse()?);
                (at, at)
            }
        };
        println!("{touch}: {:?}", session.touch(from, to)?);
    }
    let mut image = GrayImage::new(common::settings().screen);
    image.pixels.copy_from_slice(session.page());
    fs::remove_dir_all(&folder)?;
    common::write_png(out, &image)
}
