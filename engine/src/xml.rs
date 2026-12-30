//! XML parsing for book files, which may use HTML's named entities.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;

use roxmltree::{Document, Node, ParsingOptions};

use crate::Error;

/// How many elements may be inside each other, the outermost one included.
///
/// The code that walks through a file calls itself for each level, and a full
/// stack ends the whole program, and Nickel with it. In a debug build, whose
/// levels are the largest, the 2 MiB of a test thread hold about 700. Real
/// books have at most 15.
pub const DEEPEST: usize = 256;

/// The HTML 4 entities except the five that XML defines itself.
static ENTITIES: LazyLock<HashMap<&str, char>> = LazyLock::new(|| {
    include_str!("entities.txt")
        .split_whitespace()
        .map(|entry| {
            let (name, code) = entry.split_once('=').expect("name=code");
            let code = u32::from_str_radix(code, 16).expect("a hexadecimal code");
            (name, char::from_u32(code).expect("a character"))
        })
        .collect()
});

/// Replaces named entities such as `&nbsp;`, which XML parsers do not know.
/// Other names stay as they are.
pub fn replace_entities(text: &str) -> Cow<'_, str> {
    let mut replaced = String::new();
    let mut copied = 0;
    for (start, _) in text.match_indices('&') {
        let name = text[start + 1..]
            .split(|c: char| !c.is_ascii_alphanumeric())
            .next()
            .unwrap_or_default();
        let end = start + 1 + name.len();
        if let Some(character) = ENTITIES.get(name)
            && text[end..].starts_with(';')
        {
            replaced.push_str(&text[copied..start]);
            replaced.push(*character);
            copied = end + 1;
        }
    }
    if copied == 0 {
        return Cow::Borrowed(text);
    }
    replaced.push_str(&text[copied..]);
    Cow::Owned(replaced)
}

/// Parses a file of the book. `path` is only used in the error.
pub fn parse<'a>(text: &'a str, path: &str) -> Result<Document<'a>, Error> {
    let options = ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let document = Document::parse_with_options(text, options).map_err(|source| Error::Xml {
        path: path.to_owned(),
        source,
    })?;
    // The first of the ancestors is the element itself, and the last is the
    // document.
    let is_too_deep = |node: Node| node.ancestors().nth(DEEPEST + 1).is_some();
    let mut elements = document.descendants().filter(Node::is_element);
    match elements.any(is_too_deep) {
        true => Err(Error::TooDeep(path.to_owned())),
        false => Ok(document),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_named_entities() {
        assert_eq!(
            replace_entities("a&nbsp;b &mdash;&eacute;"),
            "a\u{a0}b \u{2014}\u{e9}"
        );
    }

    #[test]
    fn leaves_other_references_alone() {
        let text = "&lt;b&gt; &amp; &#160; &unknown; &nbsp &";
        assert!(matches!(replace_entities(text), Cow::Borrowed(t) if t == text));
    }

    #[test]
    fn parses_a_file_with_a_doctype() {
        let text = "<!DOCTYPE html PUBLIC \"x\" \"y\"><html/>";
        assert!(parse(text, "a.xhtml").is_ok());
    }

    #[test]
    fn names_the_malformed_file() {
        let error = parse("<p>AT&T</p>", "a.xhtml").unwrap_err();
        assert!(matches!(error, Error::Xml { path, .. } if path == "a.xhtml"));
    }

    #[test]
    fn refuses_a_file_that_nests_too_deep() {
        let nested = |depth| format!("{}text{}", "<b>".repeat(depth), "</b>".repeat(depth));
        assert!(parse(&nested(DEEPEST), "a.xhtml").is_ok());
        for depth in [DEEPEST + 1, 50_000] {
            let text = nested(depth);
            let result = parse(&text, "a.xhtml");
            assert!(matches!(result, Err(Error::TooDeep(path)) if path == "a.xhtml"));
        }
    }
}
