//! Reads the package file (OPF), which describes the book.

use std::collections::HashMap;

use roxmltree::{Document, Node};

use super::Link;
use crate::{Error, xml};

pub struct Package {
    pub title: String,
    pub language: String,
    pub spine: Vec<SpineItem>,
    /// Path of the EPUB 3 nav document.
    pub nav: Option<String>,
    /// Path of the NCX, the EPUB 2 table of contents.
    pub ncx: Option<String>,
    /// The first identifier that is a UUID. It need not be the one that the
    /// package names as its own.
    pub uuid: Option<[u8; 16]>,
    /// Where reading starts, from the guide of EPUB 2.
    pub start: Option<Link>,
}

/// One file in the reading order.
#[derive(Debug, PartialEq, Eq)]
pub struct SpineItem {
    pub path: String,
    /// False for extra material outside the main text, such as notes.
    pub linear: bool,
}

impl Package {
    pub fn parse(text: &str, path: &str) -> Result<Self, Error> {
        let text = xml::replace_entities(text);
        let document = xml::parse(&text, path)?;
        let path_of = |item: Node| {
            let href = item.attribute("href")?;
            Some(Link::resolve(path, href).path)
        };
        let manifest: HashMap<&str, String> = elements(&document, "item")
            .filter_map(|item| Some((item.attribute("id")?, path_of(item)?)))
            .collect();
        let nav = elements(&document, "item")
            .find(|item| {
                let mut properties = item.attribute("properties").unwrap_or_default().split(' ');
                properties.any(|property| property == "nav")
            })
            .and_then(path_of);
        // Some books name the NCX only by its id, others only by its type.
        let ncx = elements(&document, "spine")
            .find_map(|spine| manifest.get(spine.attribute("toc")?).cloned())
            .or_else(|| {
                elements(&document, "item")
                    .find(|item| item.attribute("media-type") == Some("application/x-dtbncx+xml"))
                    .and_then(path_of)
            });
        let spine = elements(&document, "itemref")
            .filter_map(|item| {
                Some(SpineItem {
                    path: manifest.get(item.attribute("idref")?)?.clone(),
                    linear: item.attribute("linear") != Some("no"),
                })
            })
            .collect();
        let start = elements(&document, "guide")
            .flat_map(|guide| guide.children())
            .find(|node| {
                node.tag_name().name() == "reference" && node.attribute("type") == Some("text")
            })
            .and_then(|reference| reference.attribute("href"))
            .map(|href| Link::resolve(path, href));
        Ok(Package {
            title: metadata(&document, "title"),
            language: metadata(&document, "language").to_lowercase(),
            spine,
            nav,
            ncx,
            uuid: elements(&document, "identifier").find_map(|node| uuid(node.text()?)),
            start,
        })
    }
}

/// The bytes of an identifier such as
/// `urn:uuid:01234567-89ab-cdef-0123-456789abcdef`.
fn uuid(identifier: &str) -> Option<[u8; 16]> {
    let name = identifier.trim().rsplit(':').next()?;
    let digits: String = name.chars().filter(|&c| c != '-').collect();
    let number = u128::from_str_radix(&digits, 16).ok()?;
    (digits.len() == 32).then(|| number.to_be_bytes())
}

fn elements<'a, 'input>(
    document: &'a Document<'input>,
    name: &'static str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    document
        .descendants()
        .filter(move |node| node.tag_name().name() == name)
}

/// The first Dublin Core element with this name, or empty.
fn metadata(document: &Document, name: &str) -> String {
    let name = ("http://purl.org/dc/elements/1.1/", name);
    document
        .descendants()
        .find(|node| node.has_tag_name(name))
        .and_then(|node| node.text())
        .unwrap_or_default()
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACKAGE: &str = r#"<package xmlns:dc="http://purl.org/dc/elements/1.1/">
        <metadata><dc:title> Caf&eacute; </dc:title><dc:title>Second</dc:title>
        <dc:language>UND</dc:language></metadata>
        <manifest>
            <item id="b" href="b%201.xhtml"/>
            <item id="a" href="../a.xhtml"/>
            <item id="x" href="toc.ncx" media-type="text/xml"/>
            <item id="n" href="nav.xhtml" properties="scripted nav"/>
        </manifest>
        <spine toc="x">
            <itemref idref="a"/><itemref idref="gone"/><itemref idref="b" linear="no"/>
        </spine></package>"#;

    #[test]
    fn reads_the_spine_in_order() {
        let package = Package::parse(PACKAGE, "OEBPS/book.opf").unwrap();
        let item = |path: &str, linear| SpineItem {
            path: path.into(),
            linear,
        };
        assert_eq!(
            package.spine,
            [item("a.xhtml", true), item("OEBPS/b 1.xhtml", false)]
        );
    }

    #[test]
    fn finds_the_ncx_by_its_type() {
        let text = r#"<package><item href="a.ncx" media-type="application/x-dtbncx+xml"/>
            <spine/></package>"#;
        let package = Package::parse(text, "book.opf").unwrap();
        assert_eq!(package.ncx.as_deref(), Some("a.ncx"));
    }

    #[test]
    fn finds_the_start_in_the_guide() {
        let start = |guide: &str| {
            let text = format!("<package><spine/><guide>{guide}</guide></package>");
            Package::parse(&text, "OEBPS/book.opf").unwrap().start
        };
        let guide = r#"<reference type="cover" href="cover.xhtml"/>
            <reference type="Text" href="0.xhtml"/>
            <reference type="text" href="text/a%201.xhtml#b%201"/>
            <reference type="text" href="2.xhtml"/>"#;
        let expected = Link {
            path: "OEBPS/text/a 1.xhtml".into(),
            anchor: Some("b 1".into()),
        };
        assert_eq!(start(guide), Some(expected));
        assert_eq!(start(r#"<reference type="toc" href="1.xhtml"/>"#), None);
    }

    #[test]
    fn reads_metadata_and_contents_files() {
        let package = Package::parse(PACKAGE, "OEBPS/book.opf").unwrap();
        assert_eq!(package.title, "Caf\u{e9}");
        assert_eq!(package.language, "und");
        assert_eq!(package.nav.as_deref(), Some("OEBPS/nav.xhtml"));
        assert_eq!(package.ncx.as_deref(), Some("OEBPS/toc.ncx"));
    }
}
