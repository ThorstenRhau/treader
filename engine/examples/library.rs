//! Reads every EPUB under the folder in `TREADER_LIBRARY` and prints counts.
//! It prints no titles, paths or text.

mod common;

use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::time::Instant;

use engine::Error;
use engine::blocks::{Content, Section};
use engine::chapters::{Finder, Source};
use engine::epub::{Book, Link};
use engine::links::note;

fn main() -> io::Result<()> {
    let paths = common::library()?;
    let start = Instant::now();
    let mut counts = BTreeMap::new();
    let mut slowest = 0;
    for path in &paths {
        let start = Instant::now();
        count_book(path, &mut |name, amount| {
            *counts.entry(name).or_insert(0) += amount;
        });
        slowest = slowest.max(start.elapsed().as_millis());
    }

    println!("{:>12} books", paths.len());
    for (name, count) in counts {
        println!("{count:>12} {name}");
    }
    println!("{:>12} ms in total", start.elapsed().as_millis());
    println!("{slowest:>12} ms for the slowest book");
    Ok(())
}

fn count_book(path: &Path, count: &mut impl FnMut(&'static str, usize)) {
    let book = match Book::open(path) {
        Ok(book) => book,
        Err(error) => {
            count(kind(&error), 1);
            return;
        }
    };
    count("books without title", book.title.is_empty() as usize);
    count("books without language", book.language.is_empty() as usize);
    count("books in language und", (book.language == "und") as usize);
    count("books with empty contents", book.toc.is_empty() as usize);
    count("contents entries", book.toc.len());
    let has_start = |start: &Link| book.spine.iter().any(|item| item.path == start.path);
    let is_elsewhere = |start: &Link| start.anchor.is_some() || start.path != book.spine[0].path;
    count(
        "books with a start of reading",
        book.start.as_ref().is_some_and(has_start) as usize,
    );
    count(
        "books with a start of reading that is used",
        book.opening().is_some_and(is_elsewhere) as usize,
    );

    // None for a file that cannot be read.
    let mut sections = Vec::new();
    let mut finder = Finder::new(&book);
    let mut not_utf8 = 0;
    for (number, item) in book.spine.iter().enumerate() {
        count("spine files", 1);
        count("spine files, not linear", !item.linear as usize);
        // The engine reads such a file all the same, with U+FFFD in it.
        not_utf8 += book.read(&item.path).is_ok_and(|bytes| !is_utf8(&bytes)) as usize;
        match Section::read(&book, &item.path) {
            Ok(section) => {
                count_section(&section, count);
                finder.add(number, &section);
                sections.push(Some(section));
            }
            Err(error) => {
                count(kind(&error), 1);
                sections.push(None);
            }
        }
    }
    count("spine files that are not UTF-8", not_utf8);
    count(
        "books with a spine file that is not UTF-8",
        (not_utf8 > 0) as usize,
    );
    let targets = book.toc.iter().filter_map(|entry| entry.target.as_ref());
    for target in targets {
        let found = find(&book, &sections, target).is_some_and(|file| has_anchor(file, target));
        count("contents entries with unknown target", !found as usize);
    }
    let (source, chapters) = finder.finish();
    let source = match source {
        Some(Source::Contents) => "books with chapters from the contents",
        Some(Source::Headings) => "books with chapters from headings",
        Some(Source::Titles) => "books with chapters from title-like paragraphs",
        Some(Source::Files) => "books with chapters from spine files",
        None => "books without chapters",
    };
    count(source, 1);
    count("chapters", chapters.len());
    count_links(&book, &sections, count);
}

fn is_utf8(bytes: &[u8]) -> bool {
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    std::str::from_utf8(text).is_ok()
}

/// The file that a link leads to.
fn find<'a>(book: &Book, sections: &'a [Option<Section>], link: &Link) -> Option<&'a Section> {
    let number = book.spine.iter().position(|item| item.path == link.path)?;
    sections[number].as_ref()
}

/// Whether the file has what the link names in it.
fn has_anchor(section: &Section, link: &Link) -> bool {
    let id = link.anchor.as_ref();
    id.is_none_or(|id| section.anchors.iter().any(|anchor| anchor.id == *id))
}

fn count_links(
    book: &Book,
    sections: &[Option<Section>],
    count: &mut impl FnMut(&'static str, usize),
) {
    let (mut links, mut notes) = (0, 0);
    for (item, section) in sections.iter().enumerate() {
        let blocks = section.iter().flat_map(|section| &section.blocks);
        for block in blocks {
            let Content::Text(text) = &block.content else {
                continue;
            };
            for link in &text.links {
                links += 1;
                match find(book, sections, &link.target) {
                    None => count("links to a missing file", 1),
                    Some(target) if !has_anchor(target, &link.target) => {
                        count("links to a missing anchor", 1);
                    }
                    Some(target) => {
                        let note = note(&book.spine, item, block, link, target);
                        notes += note.is_some() as usize;
                    }
                }
            }
        }
    }
    count("links", links);
    count("books with links", (links > 0) as usize);
    count("books with 5 or more links", (links >= 5) as usize);
    count("notes", notes);
    count("books with notes", (notes > 0) as usize);
}

fn count_section(section: &Section, count: &mut impl FnMut(&'static str, usize)) {
    count("characters without white space", section.length);
    count("anchors", section.anchors.len());
    count(
        "spine files without blocks",
        section.blocks.is_empty() as usize,
    );
    for block in &section.blocks {
        count("page breaks", block.page_break as usize);
        match &block.content {
            Content::Text(text) => {
                count("text blocks", 1);
                count("headings", block.heading.is_some() as usize);
                count("text runs", text.runs.len());
            }
            Content::Image { .. } => count("images", 1),
            Content::Rule => count("rules", 1),
        }
    }
}

fn kind(error: &Error) -> &'static str {
    match error {
        Error::Io(_) => "errors: reading",
        Error::Format(_) => "errors: EPUB format",
        Error::NoText => "errors: no text",
        Error::Protected => "errors: copy protected",
        Error::Missing(_) => "errors: missing files",
        Error::Xml { .. } => "errors: malformed XML",
        Error::TooDeep(_) => "errors: elements nested too deep",
    }
}
