//! Reads an EPUB: its files, reading order, table of contents and start of
//! reading.

mod archive;
mod link;
mod package;
mod toc;

use std::path::Path;

use crate::embedded::Fonts;
use crate::{Error, xml};
use archive::Archive;
use package::Package;

pub use link::Link;
pub use package::SpineItem;
pub use toc::TocEntry;

/// An open book. Its files are read from disk when they are needed.
pub struct Book {
    archive: Archive,
    pub title: String,
    /// The language tag in lower case, or empty.
    pub language: String,
    /// The XHTML files in reading order.
    pub spine: Vec<SpineItem>,
    /// Empty when the book has no usable table of contents.
    pub toc: Vec<TocEntry>,
    /// Where reading starts, if the book names it.
    pub start: Option<Link>,
    /// The fonts that the book carries.
    pub fonts: Fonts,
    /// The first identifier that is a UUID, which obscured fonts need.
    pub(crate) uuid: Option<[u8; 16]>,
}

impl Book {
    /// Makes every read fail, as when the drive is gone.
    #[cfg(test)]
    pub fn lose_file(&mut self) {
        self.archive.lose_file();
    }

    pub fn open(path: &Path) -> Result<Self, Error> {
        let archive = Archive::open(path)?;
        let package_path = package_path(&archive)?;
        let text = archive.read_text(&package_path)?;
        let package = Package::parse(&text, &package_path)?;
        refuse_protected(&archive, &package.spine)?;
        let (toc, start) = read_toc(&archive, &package);
        let mut book = Book {
            archive,
            title: package.title,
            language: package.language,
            spine: package.spine,
            toc,
            start,
            fonts: Fonts::default(),
            uuid: package.uuid,
        };
        book.fonts = Fonts::find(&book);
        Ok(book)
    }

    /// The start of reading, if it is in the reading order and at most half of
    /// the book lies in the files before its file. Some books name their last
    /// file by mistake.
    pub fn opening(&self) -> Option<&Link> {
        let start = self.start.as_ref()?;
        let item = self.spine.iter().position(|item| item.path == start.path)?;
        let size = |items: &[SpineItem]| -> usize {
            let sizes = items.iter().map(|item| self.size(&item.path));
            sizes.sum()
        };
        (size(&self.spine[..item]) * 2 <= size(&self.spine)).then_some(start)
    }

    /// The paths of all files of the book, in no order.
    pub(crate) fn paths(&self) -> impl Iterator<Item = &str> {
        self.archive.paths()
    }

    /// Another edition of the book has another hash.
    pub fn hash(&self) -> u64 {
        self.archive.hash
    }

    /// Reads one file of the book, such as an image.
    pub fn read(&self, path: &str) -> Result<Vec<u8>, Error> {
        self.archive.read(path)
    }

    /// The first bytes of a file of the book, or all of a shorter one.
    pub fn read_start(&self, path: &str, length: usize) -> Result<Vec<u8>, Error> {
        self.archive.read_start(path, length)
    }

    /// The size of a file of the book in bytes, or 0 if there is none.
    pub fn size(&self, path: &str) -> usize {
        self.archive.size(path)
    }

    /// The paths of the spine files, the largest first.
    pub fn spine_by_size(&self) -> Vec<&str> {
        let mut paths: Vec<&str> = self.spine.iter().map(|item| item.path.as_str()).collect();
        paths.sort_by_key(|path| std::cmp::Reverse(self.archive.size(path)));
        paths
    }

    pub fn read_text(&self, path: &str) -> Result<String, Error> {
        self.archive.read_text(path)
    }
}

fn package_path(archive: &Archive) -> Result<String, Error> {
    const CONTAINER: &str = "META-INF/container.xml";
    let text = archive.read_text(CONTAINER)?;
    xml::parse(&text, CONTAINER)?
        .descendants()
        .find(|node| node.tag_name().name() == "rootfile")
        .and_then(|node| node.attribute("full-path"))
        .map(str::to_owned)
        .ok_or(Error::Format("container.xml names no package file"))
}

/// Refuses a book with copy protection, so that it is never shown as garbage.
/// Protected books have `rights.xml`, or `encryption.xml` names their text.
/// Obfuscated fonts are in `encryption.xml` too, and such books can be read.
fn refuse_protected(archive: &Archive, spine: &[SpineItem]) -> Result<(), Error> {
    const RIGHTS: &str = "META-INF/rights.xml";
    const ENCRYPTION: &str = "META-INF/encryption.xml";
    if archive.size(RIGHTS) > 0 {
        return Err(Error::Protected);
    }
    if archive.size(ENCRYPTION) == 0 {
        return Ok(());
    }
    let text = archive.read_text(ENCRYPTION)?;
    let encrypted_text = xml::parse(&text, ENCRYPTION)?
        .descendants()
        .filter(|node| node.tag_name().name() == "CipherReference")
        .filter_map(|node| node.attribute("URI"))
        // These paths start at the root of the zip file.
        .map(|uri| Link::resolve("", uri).path)
        .any(|path| spine.iter().any(|item| item.path == path));
    match encrypted_text {
        true => Err(Error::Protected),
        false => Ok(()),
    }
}

/// The table of contents and the start of reading. Prefers the EPUB 3 nav
/// document over the older NCX and guide. A missing or malformed file counts as
/// empty, since the book can be read without it.
fn read_toc(archive: &Archive, package: &Package) -> (Vec<TocEntry>, Option<Link>) {
    let read = |path: &Option<String>| {
        let path = path.clone()?;
        Some((archive.read_text(&path).ok()?, path))
    };
    let (mut toc, start) = read(&package.nav)
        .and_then(|(text, path)| toc::parse_nav(&text, &path).ok())
        .unwrap_or_default();
    if toc.is_empty() {
        toc = read(&package.ncx)
            .and_then(|(text, path)| toc::parse_ncx(&text, &path).ok())
            .unwrap_or_default();
    }
    (toc, start.or_else(|| package.start.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_epub::TestEpub;

    const NAV_ITEM: &str = r#"<item id="n" href="nav.xhtml" properties="nav"/>"#;
    const NCX_ITEM: &str = r#"<item id="ncx" href="toc.ncx"/>"#;
    const NAV: &str = r#"<html xmlns:epub="http://www.idpf.org/2007/ops"><nav epub:type="toc">
        <ol><li><a href="one.xhtml">From nav</a></li></ol></nav></html>"#;
    const NCX: &str = r#"<ncx><navMap><navPoint><navLabel><text>From NCX</text></navLabel>
        <content src="one.xhtml"/></navPoint></navMap></ncx>"#;

    fn toc_titles(manifest: &str, files: &[(&str, &str)]) -> Vec<String> {
        let epub = TestEpub::book(manifest, "", files);
        let toc = Book::open(&epub.path).unwrap().toc;
        toc.into_iter().map(|entry| entry.title).collect()
    }

    #[test]
    fn opens_a_book() {
        let epub = TestEpub::book(
            r#"<item id="a" href="text/one.xhtml"/>"#,
            r#"<itemref idref="a"/>"#,
            &[("OEBPS/text/one.xhtml", "\u{feff}<html/>")],
        );
        let book = Book::open(&epub.path).unwrap();

        assert_eq!(book.title, "A Title");
        assert_eq!(book.language, "en-gb");
        assert_eq!(book.spine[0].path, "OEBPS/text/one.xhtml");
        assert_eq!(book.read_text(&book.spine[0].path).unwrap(), "<html/>");
        assert_eq!(book.read(&book.spine[0].path).unwrap().len(), 10);
        assert!(book.toc.is_empty());
    }

    #[test]
    fn sorts_the_spine_by_size() {
        let epub = TestEpub::book(
            r#"<item id="a" href="a"/><item id="b" href="b"/><item id="c" href="c"/>"#,
            r#"<itemref idref="a"/><itemref idref="b"/><itemref idref="c"/>"#,
            &[("OEBPS/b", "short"), ("OEBPS/c", "the longest")],
        );
        let book = Book::open(&epub.path).unwrap();
        assert_eq!(book.spine_by_size(), ["OEBPS/c", "OEBPS/b", "OEBPS/a"]);
    }

    #[test]
    fn prefers_nav_over_ncx() {
        let manifest = [NCX_ITEM, NAV_ITEM].concat();
        let files = [("OEBPS/nav.xhtml", NAV), ("OEBPS/toc.ncx", NCX)];
        assert_eq!(toc_titles(&manifest, &files), ["From nav"]);
    }

    #[test]
    fn uses_the_ncx_when_nav_is_empty() {
        let manifest = [NCX_ITEM, NAV_ITEM].concat();
        let files = [("OEBPS/nav.xhtml", "<html/>"), ("OEBPS/toc.ncx", NCX)];
        assert_eq!(toc_titles(&manifest, &files), ["From NCX"]);
    }

    #[test]
    fn the_opening_can_be_in_a_file_that_is_not_linear() {
        let nav = r#"<html xmlns:epub="http://www.idpf.org/2007/ops"><nav epub:type="landmarks">
            <a epub:type="bodymatter" href="a">Start</a></nav></html>"#;
        let epub = TestEpub::book(
            &[r#"<item id="a" href="a"/>"#, NAV_ITEM].concat(),
            r#"<itemref idref="a" linear="no"/>"#,
            &[("OEBPS/a", "<html/>"), ("OEBPS/nav.xhtml", nav)],
        );
        let book = Book::open(&epub.path).unwrap();
        assert_eq!(book.opening(), Some(&Link::resolve("", "OEBPS/a")));
    }

    #[test]
    fn opens_with_a_malformed_ncx() {
        let files = [("OEBPS/toc.ncx", "<ncx>")];
        assert!(toc_titles(NCX_ITEM, &files).is_empty());
    }

    /// Opens a book with one chapter and a file that says what is encrypted.
    fn open_with(name: &str, encrypted: &str) -> Result<Book, Error> {
        let xml = format!(
            r#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
            <EncryptedData xmlns="http://www.w3.org/2001/04/xmlenc#"><CipherData>
            <CipherReference URI="{encrypted}"/></CipherData></EncryptedData></encryption>"#
        );
        let epub = TestEpub::book(
            r#"<item id="a" href="text/chapter%20one.xhtml"/>"#,
            r#"<itemref idref="a"/>"#,
            &[("OEBPS/text/chapter one.xhtml", "\u{1}\u{2}"), (name, &xml)],
        );
        Book::open(&epub.path)
    }

    #[test]
    fn refuses_a_book_with_encrypted_text() {
        let opened = open_with("META-INF/encryption.xml", "OEBPS/text/chapter%20one.xhtml");
        assert!(matches!(opened, Err(Error::Protected)));
    }

    #[test]
    fn refuses_a_book_with_a_rights_file() {
        let opened = open_with("META-INF/rights.xml", "");
        assert!(matches!(opened, Err(Error::Protected)));
    }

    #[test]
    fn opens_a_book_with_obfuscated_fonts() {
        assert!(open_with("META-INF/encryption.xml", "OEBPS/fonts/a.otf").is_ok());
    }

    #[test]
    fn rejects_a_container_without_a_package() {
        let epub = TestEpub::new(&[("META-INF/container.xml", "<container/>")]);
        assert!(matches!(Book::open(&epub.path), Err(Error::Format(_))));
    }
}
