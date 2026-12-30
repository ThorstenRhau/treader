//! What the example programs share.

// No program uses all of it.
#![allow(dead_code)]

use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use engine::blocks::Section;
use engine::choices::Choices;
use engine::draw::GrayImage;
use engine::embedded;
use engine::epub::Book;
use engine::layout::{Layout, MainStyle};
use engine::settings::Settings;
use engine::text::{Family, Shaper, built_in, with_family};

/// Every EPUB under the folder in `TREADER_LIBRARY`.
pub fn library() -> io::Result<Vec<PathBuf>> {
    let library = env::var_os("TREADER_LIBRARY").expect("TREADER_LIBRARY names a folder");
    let mut paths = Vec::new();
    find_epubs(Path::new(&library), &mut paths)?;
    Ok(paths)
}

fn find_epubs(folder: &Path, paths: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            find_epubs(&path, paths)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "epub")
        {
            paths.push(path);
        }
    }
    Ok(())
}

/// The default settings, with the changes from the environment.
pub fn settings() -> Settings {
    let mut settings = Settings::default();
    if let Some(file) = env::var_os("TREADER_SETTINGS") {
        Choices::load(file.into(), PathBuf::new(), &mut settings);
    }
    let number = |name| env::var(name).ok()?.parse().ok();
    settings.screen.width = number("TREADER_WIDTH").unwrap_or(settings.screen.width);
    settings.screen.height = number("TREADER_HEIGHT").unwrap_or(settings.screen.height);
    settings.size = number("TREADER_SIZE").unwrap_or(settings.size);
    settings.family = fonts().1;
    settings.weight = number("TREADER_WEIGHT").unwrap_or(settings.weight);
    settings.thickness = number("TREADER_THICKNESS").map_or(settings.thickness, |n| n as u8);
    settings.line_spacing = number("TREADER_LINE_SPACING").unwrap_or(settings.line_spacing);
    settings.justify |= env::var_os("TREADER_JUSTIFY").is_some();
    settings
}

/// The fonts to shape with and the place of the chosen family. `TREADER_FAMILY`
/// names it, as `settings.txt` on the reader does, and an own family comes from
/// the folder in `TREADER_FONTS`.
fn fonts() -> (Vec<Family>, usize) {
    let Ok(name) = env::var("TREADER_FAMILY") else {
        return (built_in(), 0);
    };
    let folder = env::var_os("TREADER_FONTS").unwrap_or_default();
    with_family(&name, Path::new(&folder)).expect("TREADER_FAMILY names a family")
}

/// The built-in families, and the own one if one is chosen.
pub fn families() -> Vec<Family> {
    fonts().0
}

/// Whether `TREADER_BOOK_FONTS` asks for the fonts that the book carries.
pub fn book_fonts() -> bool {
    env::var_os("TREADER_BOOK_FONTS").is_some()
}

/// Those are added if they are asked for and can be read.
pub fn shaper(book: &Book) -> Shaper {
    let (mut families, user) = fonts();
    if book_fonts() {
        match embedded::read(book) {
            Ok(of_book) => families.extend(of_book),
            // The error names a file inside the book, which no output may.
            Err(_) => eprintln!("the fonts of a book cannot be used"),
        }
    }
    Shaper::new(families, &book.language).with_user(user)
}

/// Writes a gray image to a PNG file.
pub fn write_png(path: &str, image: &GrayImage) -> Result<(), Box<dyn Error>> {
    let file = io::BufWriter::new(fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, image.width as u32, image.height as u32);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.write_header()?.write_image_data(&image.pixels)?;
    Ok(())
}

/// Lays out one spine item of a book. Items count from 0.
pub fn open(
    path: &str,
    item: usize,
    settings: Settings,
) -> Result<(Book, Layout, Shaper), Box<dyn Error>> {
    let book = Book::open(Path::new(path))?;
    let main = MainStyle::find(&book);
    let mut shaper = shaper(&book);
    let item = book.spine.get(item).ok_or("the book has no such item")?;
    let mut section = Section::read(&book, &item.path)?;
    section.measure_pictures(&book);
    let mut layout = Layout::new(section, main, settings);
    while layout.advance(&mut shaper) {}
    Ok((book, layout, shaper))
}
