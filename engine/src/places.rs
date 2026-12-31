//! Keeps the saved places of all books in one text file. A line has the number
//! of the spine file, the position in it, the number of pictures passed at that
//! position, and the path of the book.
//!
//! The books for which the user chose their own fonts are in another file, one
//! path on a line, which an older version leaves alone. So are the bookmarks,
//! one on a line: the same as for a place, a tab and the first words of its
//! page.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::Path;

use crate::reader::Place;

pub fn read(file: &Path, book: &str) -> Option<Place> {
    find(&read_lines(file), book)
}

pub fn write(file: &Path, book: &str, place: Place) -> io::Result<()> {
    write_file(file, replace(&lines_to_keep(file)?, book, place).as_bytes())
}

/// Whether the user chose the fonts of a book.
pub fn has_book_fonts(file: &Path, book: &str) -> bool {
    read_lines(file).lines().any(|line| line == book)
}

/// Keeps that choice. The file is written only if this changes it.
pub fn set_book_fonts(file: &Path, book: &str, wanted: bool) -> io::Result<()> {
    if has_book_fonts(file, book) == wanted {
        return Ok(());
    }
    let books = lines_to_keep(file)?;
    let others = books.lines().filter(|line| *line != book);
    let mine = wanted.then_some(book);
    let books: String = others.chain(mine).map(|line| format!("{line}\n")).collect();
    write_file(file, books.as_bytes())
}

/// A page that the user has marked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    /// Where the page started when it was marked.
    pub place: Place,
    /// The first words from there.
    pub words: String,
}

/// The bookmarks of a book, in its order.
pub fn bookmarks(file: &Path, book: &str) -> Vec<Bookmark> {
    let text = read_lines(file);
    let mine = text.lines().filter_map(parse_bookmark);
    let mine = mine.filter(|(_, path)| *path == book);
    mine.map(|(bookmark, _)| bookmark).collect()
}

/// Writes these as the bookmarks of a book. All other lines stay.
pub fn write_bookmarks(file: &Path, book: &str, bookmarks: &[Bookmark]) -> io::Result<()> {
    let old = lines_to_keep(file)?;
    let others = old
        .lines()
        .filter(|line| parse_bookmark(line).is_none_or(|(_, path)| path != book));
    let mut text: String = others.map(|line| format!("{line}\n")).collect();
    for Bookmark { place, words } in bookmarks {
        let Place {
            item,
            position,
            pictures,
        } = place;
        text.push_str(&format!("{item} {position} {pictures} {book}\t{words}\n"));
    }
    write_file(file, text.as_bytes())
}

/// The text of a file, which is empty if it cannot be read.
pub fn read_lines(file: &Path) -> String {
    lines_to_keep(file).unwrap_or_default()
}

/// The text of a file that is about to be replaced. Only a missing one is
/// empty: after another error, the lines of all other books would be lost.
/// Bytes that are no text damage only their own line.
fn lines_to_keep(file: &Path) -> io::Result<String> {
    match fs::read(file) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(error) => {
            // The log shows this, and the user has to know which file it is.
            let name = file.file_name().unwrap_or_default().display();
            Err(io::Error::new(error.kind(), format!("{name}: {error}")))
        }
    }
}

fn parse_bookmark(line: &str) -> Option<(Bookmark, &str)> {
    let (head, words) = line.split_once('\t')?;
    let (place, path) = parse(head)?;
    let words = words.to_owned();
    Some((Bookmark { place, words }, path))
}

/// A crash or an empty battery leaves the old file or the new one.
pub fn write_file(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let new = file.with_extension("new");
    fs::write(&new, bytes)?;
    File::open(&new)?.sync_all()?;
    fs::rename(&new, file)
}

fn find(places: &str, book: &str) -> Option<Place> {
    let mut lines = places.lines().filter_map(parse);
    lines
        .find(|(_, path)| *path == book)
        .map(|(place, _)| place)
}

/// The place and the path of the book. The first version for the Clara wrote no
/// number of pictures: there the path, which starts with a slash, comes third.
fn parse(line: &str) -> Option<(Place, &str)> {
    let (item, rest) = line.split_once(' ')?;
    let (position, rest) = rest.split_once(' ')?;
    let (pictures, path) = match rest.starts_with('/') {
        true => ("0", rest),
        false => rest.split_once(' ')?,
    };
    let place = Place {
        item: item.parse().ok()?,
        position: position.parse().ok()?,
        pictures: pictures.parse().ok()?,
    };
    Some((place, path))
}

/// Puts the new place first and leaves out the old one.
fn replace(places: &str, book: &str, place: Place) -> String {
    let Place {
        item,
        position,
        pictures,
    } = place;
    let mut text = format!("{item} {position} {pictures} {book}\n");
    for line in places.lines() {
        if parse(line).is_none_or(|(_, path)| path != book) {
            text.push_str(line);
            text.push('\n');
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn a_new_place_replaces_the_old_one() {
        let place = Place {
            pictures: 4,
            ..Place::new(2, 7)
        };
        let text = replace("", "/books/a b.epub", Place::new(1, 20));
        let text = replace(&text, "/books/c.epub", Place::new(3, 0));
        let text = replace(&text, "/books/a b.epub", place);
        assert_eq!(text, "2 7 4 /books/a b.epub\n3 0 0 /books/c.epub\n");
        assert_eq!(find(&text, "/books/a b.epub"), Some(place));
        assert_eq!(find(&text, "/books/b.epub"), None);
    }

    #[test]
    fn reads_and_replaces_lines_without_a_number_of_pictures() {
        let old = "2 7 /books/3 a b.epub\n3 0 /books/c.epub\n";
        assert_eq!(find(old, "/books/3 a b.epub"), Some(Place::new(2, 7)));
        let new = replace(old, "/books/3 a b.epub", Place::new(4, 1));
        assert_eq!(new, "4 1 0 /books/3 a b.epub\n3 0 /books/c.epub\n");
        assert_eq!(find(&new, "/books/c.epub"), Some(Place::new(3, 0)));
    }

    /// A file in the temporary folder, deleted when dropped.
    struct TestFile(PathBuf);

    impl TestFile {
        fn new(name: &str, bytes: &[u8]) -> Self {
            let name = format!("treader-places-{name}-{}", std::process::id());
            let file = TestFile(std::env::temp_dir().join(name));
            fs::write(&file.0, bytes).unwrap();
            file
        }
    }

    impl Drop for TestFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn a_byte_that_is_no_text_damages_only_the_place_on_its_line() {
        let bytes = b"1 20 0 /books/a.epub\n2 7 0 /books/\xff.epub\n3 5 4 /books/c.epub\n";
        let file = TestFile::new("place", bytes);
        let last = Place {
            pictures: 4,
            ..Place::new(3, 5)
        };
        assert_eq!(read(&file.0, "/books/a.epub"), Some(Place::new(1, 20)));
        assert_eq!(read(&file.0, "/books/c.epub"), Some(last));
        write(&file.0, "/books/a.epub", Place::new(1, 90)).unwrap();
        assert_eq!(read(&file.0, "/books/a.epub"), Some(Place::new(1, 90)));
        assert_eq!(read(&file.0, "/books/c.epub"), Some(last));
    }

    #[test]
    fn a_byte_that_is_no_text_damages_only_its_line_of_the_books_with_own_fonts() {
        let bytes = b"/books/a.epub\n/books/\xff.epub\n/books/c.epub\n";
        let file = TestFile::new("fonts", bytes);
        assert!(has_book_fonts(&file.0, "/books/a.epub"));
        set_book_fonts(&file.0, "/books/d.epub", true).unwrap();
        set_book_fonts(&file.0, "/books/a.epub", false).unwrap();
        let books = ["a", "c", "d"].map(|name| format!("/books/{name}.epub"));
        let chosen = books.map(|book| has_book_fonts(&file.0, &book));
        assert_eq!(chosen, [false, true, true]);
    }

    /// A card can fail to read a file and still take a new one in its place.
    #[test]
    fn a_file_that_cannot_be_read_is_not_replaced() {
        let book = "/books/a.epub";
        let text = "1 20 0 /books/b.epub\tWords\n/books/b.epub\n";
        let file = TestFile::new("unreadable", text.as_bytes());
        let set_mode = |mode| fs::set_permissions(&file.0, Permissions::from_mode(mode)).unwrap();
        let bookmark = Bookmark {
            place: Place::new(3, 0),
            words: "Words".to_owned(),
        };

        set_mode(0o000);
        let error = write(&file.0, book, Place::new(3, 0)).unwrap_err();
        let name = file.0.file_name().unwrap().to_str().unwrap();
        assert!(error.to_string().starts_with(&format!("{name}: ")));
        assert!(set_book_fonts(&file.0, book, true).is_err());
        // Nothing to write, so other changed settings are not held up.
        assert!(set_book_fonts(&file.0, book, false).is_ok());
        assert!(write_bookmarks(&file.0, book, &[bookmark]).is_err());
        set_mode(0o600);
        assert_eq!(fs::read_to_string(&file.0).unwrap(), text);
    }

    #[test]
    fn a_missing_file_is_written() {
        let file = TestFile::new("missing", b"");
        fs::remove_file(&file.0).unwrap();
        write(&file.0, "/books/a.epub", Place::new(3, 0)).unwrap();
        assert_eq!(read(&file.0, "/books/a.epub"), Some(Place::new(3, 0)));
    }

    #[test]
    fn damaged_lines_do_not_count() {
        assert_eq!(
            find("damaged\n\n1 x 0 /books/c.epub", "/books/c.epub"),
            None
        );
    }
}
