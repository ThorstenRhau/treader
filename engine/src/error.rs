use std::fmt;
use std::io;

use crate::xml::DEEPEST;

/// Why a book or one of its files cannot be shown.
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// The book breaks the EPUB format; the text says how.
    Format(&'static str),
    /// There is no page at a place in the book.
    NoText,
    /// The book has copy protection, so its text cannot be read.
    Protected,
    /// The book refers to a file that it does not contain.
    Missing(String),
    /// A file in the book is not well-formed XML.
    Xml {
        path: String,
        source: roxmltree::Error,
    },
    /// The elements of a file in the book nest deeper than tReader follows.
    TooDeep(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(error) => write!(f, "the book cannot be read: {error}"),
            Error::Format(problem) => write!(f, "not a valid EPUB: {problem}"),
            Error::NoText => write!(f, "there is no text to show"),
            Error::Protected => write!(f, "the book is copy protected"),
            Error::Missing(path) => write!(f, "{path} is missing from the book"),
            Error::Xml { path, source } => write!(f, "{path} is malformed: {source}"),
            Error::TooDeep(path) => {
                write!(
                    f,
                    "{path} has more than {DEEPEST} elements inside each other"
                )
            }
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Error::Io(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_name_the_problem() {
        let source = roxmltree::Document::parse("<a>").unwrap_err();
        let xml = Error::Xml {
            path: "one.xhtml".into(),
            source,
        };
        let messages = [
            Error::from(io::Error::other("disk gone")),
            Error::Format("no spine"),
            Error::Missing("two.xhtml".into()),
            Error::NoText,
            xml,
            Error::TooDeep("three.xhtml".into()),
        ]
        .map(|error| error.to_string());

        assert_eq!(messages[0], "the book cannot be read: disk gone");
        assert_eq!(messages[1], "not a valid EPUB: no spine");
        assert_eq!(messages[2], "two.xhtml is missing from the book");
        assert_eq!(messages[3], "there is no text to show");
        assert!(messages[4].starts_with("one.xhtml is malformed: "));
        assert_eq!(
            messages[5],
            "three.xhtml has more than 256 elements inside each other"
        );
    }
}
