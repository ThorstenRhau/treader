//! Reads the table of contents from an NCX or an EPUB 3 nav document, and the
//! start of reading from the latter.

use roxmltree::Node;

use super::Link;
use crate::{Error, xml};

/// One line of the table of contents. Entries are listed in display order.
#[derive(Debug, PartialEq, Eq)]
pub struct TocEntry {
    pub title: String,
    /// 0 for the outermost entries.
    pub level: usize,
    /// None for a heading that only groups the entries below it.
    pub target: Option<Link>,
}

pub fn parse_ncx(text: &str, path: &str) -> Result<Vec<TocEntry>, Error> {
    let text = xml::replace_entities(text);
    let document = xml::parse(&text, path)?;
    let mut entries = Vec::new();
    if let Some(map) = document
        .descendants()
        .find(|node| node.tag_name().name() == "navMap")
    {
        add_nav_points(map, 0, path, &mut entries);
    }
    Ok(entries)
}

fn add_nav_points(parent: Node, level: usize, path: &str, entries: &mut Vec<TocEntry>) {
    for point in children(parent, "navPoint") {
        let source = children(point, "content")
            .next()
            .and_then(|content| content.attribute("src"));
        entries.push(TocEntry {
            title: children(point, "navLabel")
                .next()
                .map(text_of)
                .unwrap_or_default(),
            level,
            target: source.map(|source| Link::resolve(path, source)),
        });
        add_nav_points(point, level + 1, path, entries);
    }
}

/// Also returns where reading starts, if the landmarks name it.
pub fn parse_nav(text: &str, path: &str) -> Result<(Vec<TocEntry>, Option<Link>), Error> {
    let text = xml::replace_entities(text);
    let document = xml::parse(&text, path)?;
    let mut entries = Vec::new();
    if let Some(nav) = find_typed(document.root(), "nav", "toc") {
        add_list(nav, 0, path, &mut entries);
    }
    let start = find_typed(document.root(), "nav", "landmarks")
        .and_then(|nav| find_typed(nav, "a", "bodymatter"))
        .and_then(|link| link.attribute("href"))
        .map(|href| Link::resolve(path, href));
    Ok((entries, start))
}

/// The first element inside with this name whose `epub:type` has the word `kind`.
fn find_typed<'a, 'input>(
    parent: Node<'a, 'input>,
    name: &str,
    kind: &str,
) -> Option<Node<'a, 'input>> {
    const TYPE: (&str, &str) = ("http://www.idpf.org/2007/ops", "type");
    parent.descendants().find(|node| {
        let mut types = node.attribute(TYPE).unwrap_or_default().split(' ');
        node.tag_name().name() == name && types.any(|word| word == kind)
    })
}

fn add_list(parent: Node, level: usize, path: &str, entries: &mut Vec<TocEntry>) {
    let items = children(parent, "ol").flat_map(|list| children(list, "li"));
    for item in items {
        if let Some(label) = item
            .children()
            .find(|node| matches!(node.tag_name().name(), "a" | "span"))
        {
            let href = label.attribute("href");
            entries.push(TocEntry {
                title: text_of(label),
                level,
                target: href.map(|href| Link::resolve(path, href)),
            });
        }
        add_list(item, level + 1, path, entries);
    }
}

fn children<'a, 'input>(
    parent: Node<'a, 'input>,
    name: &'static str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    parent
        .children()
        .filter(move |node| node.tag_name().name() == name)
}

fn text_of(node: Node) -> String {
    let text: String = node
        .descendants()
        .filter(Node::is_text)
        .filter_map(|node| node.text())
        .collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, level: usize, target: Option<&str>) -> TocEntry {
        TocEntry {
            title: title.into(),
            level,
            target: target.map(|target| Link::resolve("", target)),
        }
    }

    #[test]
    fn reads_a_nested_ncx() {
        let ncx = r#"<ncx><docTitle><text>Book</text></docTitle><navMap>
            <navPoint><navLabel><text>Part&nbsp;One</text></navLabel><content src="a.xhtml"/>
                <navPoint><navLabel><text>
                    Chapter 1</text></navLabel><content src="a.xhtml#c1"/></navPoint>
            </navPoint>
            <navPoint><navLabel><text>End</text></navLabel><content src="b.xhtml"/></navPoint>
            </navMap></ncx>"#;
        assert_eq!(
            parse_ncx(ncx, "OEBPS/toc.ncx").unwrap(),
            [
                entry("Part One", 0, Some("OEBPS/a.xhtml")),
                entry("Chapter 1", 1, Some("OEBPS/a.xhtml#c1")),
                entry("End", 0, Some("OEBPS/b.xhtml")),
            ]
        );
    }

    #[test]
    fn reads_a_nested_nav_document() {
        let nav = r#"<html xmlns:epub="http://www.idpf.org/2007/ops">
            <nav epub:type="landmarks"><ol><li><a href="x.xhtml">Cover</a></li></ol></nav>
            <nav epub:type="toc"><h2>Contents</h2><ol>
                <li><span>Part <i>One</i></span>
                    <ol><li><a href="../a.xhtml#c1">Chapter 1</a></li></ol></li>
                <li><a href="b.xhtml">End</a></li>
            </ol></nav></html>"#;
        assert_eq!(
            parse_nav(nav, "OEBPS/nav.xhtml").unwrap().0,
            [
                entry("Part One", 0, None),
                entry("Chapter 1", 1, Some("a.xhtml#c1")),
                entry("End", 0, Some("OEBPS/b.xhtml")),
            ]
        );
    }

    #[test]
    fn a_file_without_entries_gives_an_empty_table() {
        assert!(parse_ncx("<ncx/>", "toc.ncx").unwrap().is_empty());
        assert!(parse_nav("<html/>", "nav.xhtml").unwrap().0.is_empty());
    }

    #[test]
    fn finds_the_start_in_the_landmarks() {
        let start = |kind: &str| {
            let nav = format!(
                r#"<html xmlns:epub="http://www.idpf.org/2007/ops">
                <nav epub:type="toc"><ol><li><a epub:type="bodymatter" href="0">1</a></li></ol></nav>
                <nav epub:type="{kind}"><ol>
                    <li><a epub:type="cover" href="cover">Cover</a></li>
                    <li><a epub:type="chapter bodymatter" href="../a%201#b%201">Start</a></li>
                    <li><a epub:type="bodymatter" href="2">Second</a></li>
                </ol></nav></html>"#
            );
            parse_nav(&nav, "OEBPS/text/nav").unwrap().1
        };
        let expected = Link {
            path: "OEBPS/a 1".into(),
            anchor: Some("b 1".into()),
        };
        assert_eq!(start("other landmarks"), Some(expected));
        assert_eq!(start("page-list"), None);
    }
}
