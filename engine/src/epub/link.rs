/// A place in the book: a file and possibly the id of an element in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The path from the root of the zip file.
    pub path: String,
    pub anchor: Option<String>,
}

impl Link {
    /// Resolves a relative, percent-encoded reference in the file `base`.
    pub fn resolve(base: &str, reference: &str) -> Self {
        let (path, anchor) = match reference.split_once('#') {
            Some((path, anchor)) => (path, Some(percent_decode(anchor))),
            None => (reference, None),
        };
        if path.is_empty() {
            let path = base.to_owned();
            return Link { path, anchor };
        }
        let mut parts: Vec<&str> = base.split('/').collect();
        parts.pop();
        let path = percent_decode(path);
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                _ => parts.push(part),
            }
        }
        let path = parts.join("/");
        Link { path, anchor }
    }
}

fn percent_decode(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut parts = text.split('%');
    bytes.extend(parts.next().unwrap_or_default().bytes());
    for part in parts {
        let code = part
            .get(..2)
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match code {
            Some(byte) => {
                bytes.push(byte);
                bytes.extend(part[2..].bytes());
            }
            None => {
                bytes.push(b'%');
                bytes.extend(part.bytes());
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(base: &str, reference: &str) -> String {
        Link::resolve(base, reference).path
    }

    #[test]
    fn resolves_relative_paths() {
        assert_eq!(path("book.opf", "one.xhtml"), "one.xhtml");
        assert_eq!(
            path("OEBPS/book.opf", "text/one.xhtml"),
            "OEBPS/text/one.xhtml"
        );
        assert_eq!(
            path("OEBPS/text/one.xhtml", "../a/./b.css"),
            "OEBPS/a/b.css"
        );
    }

    #[test]
    fn decodes_percent_encoding() {
        assert_eq!(path("a", "my%20file%C3%A9.xhtml"), "my file\u{e9}.xhtml");
        assert_eq!(path("a", "100%.xhtml"), "100%.xhtml");
    }

    #[test]
    fn separates_the_anchor() {
        let link = Link::resolve("a/b.xhtml", "c.xhtml#note%201");
        assert_eq!(link.path, "a/c.xhtml");
        assert_eq!(link.anchor.as_deref(), Some("note 1"));
    }

    #[test]
    fn an_anchor_alone_stays_in_the_file() {
        let link = Link::resolve("a/b.xhtml", "#n");
        assert_eq!(link.path, "a/b.xhtml");
        assert_eq!(link.anchor.as_deref(), Some("n"));
    }
}
