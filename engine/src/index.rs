//! What is known about a book as a whole: how long its files are, its chapters,
//! and where its pages start.

use crate::chapters::{Chapter, Finder};
use crate::epub::Book;
use crate::layout::{MainStyle, PageStart, page_with};

/// What does not depend on the look.
#[derive(Debug, Clone, PartialEq)]
pub struct Index {
    pub main: MainStyle,
    /// The number of characters in each spine file, or 1 for each in a book that
    /// has only pictures. Until all are counted, these are the sizes in the zip
    /// file.
    pub lengths: Vec<u32>,
    /// Empty until all files were read.
    pub chapters: Vec<Chapter>,
}

impl Index {
    pub fn new(book: &Book) -> Self {
        let sizes = book.spine.iter().map(|item| book.size(&item.path) as u32);
        Index {
            main: MainStyle::find(book),
            lengths: sizes.collect(),
            chapters: Vec::new(),
        }
    }

    /// Takes what was found in the files, after all were read.
    pub fn complete(&mut self, finder: Finder) {
        let has_text = finder.lengths.iter().any(|&length| length > Some(0));
        let fewest = u32::from(!has_text);
        let lengths = finder.lengths.iter();
        self.lengths = lengths
            .map(|length| length.unwrap_or(0).max(fewest))
            .collect();
        (_, self.chapters) = finder.finish();
    }

    /// The share of the book's text before a place, from 0 to 1. `part` is the
    /// share of its spine file.
    pub fn share(&self, item: usize, part: f64) -> f64 {
        let sum = |lengths: &[u32]| lengths.iter().map(|&length| f64::from(length)).sum::<f64>();
        let before = sum(&self.lengths[..item]) + part * f64::from(self.lengths[item]);
        before / sum(&self.lengths)
    }
}

/// The page starts of each spine file, for one look. None if a file is not laid
/// out yet, and empty if it shows nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageTable(pub Vec<Option<Vec<PageStart>>>);

impl PageTable {
    pub fn new(files: usize) -> Self {
        PageTable(vec![None; files])
    }

    pub fn is_complete(&self) -> bool {
        self.0.iter().all(Option::is_some)
    }

    /// The number of known pages in the first files.
    pub fn pages_before(&self, item: usize) -> usize {
        self.0[..item].iter().flatten().map(Vec::len).sum()
    }

    /// The number of the page of the whole book with a place, counted from 1.
    /// The table must be complete. A file that shows nothing has the page after
    /// it, also at the end of the book, where there is none.
    pub fn page_of(&self, item: usize, position: usize, pictures: usize) -> usize {
        let starts = self.0[item].as_deref().unwrap_or_default();
        self.pages_before(item) + page_with(starts, position, pictures) + 1
    }

    /// The file and the page in it of a page of the whole book, counted from 1.
    pub fn file_of(&self, page: usize) -> Option<(usize, usize)> {
        let mut left = page.checked_sub(1)?;
        for (item, starts) in self.0.iter().enumerate() {
            let pages = starts.as_ref().map_or(0, Vec::len);
            if left < pages {
                return Some((item, left));
            }
            left -= pages;
        }
        None
    }

    /// The number of pages in the book, seen from the files with known pages.
    /// Of the file `item`, which is open, a part with `pages` pages is laid out.
    pub fn estimate(&self, index: &Index, item: usize, part: f64, pages: usize) -> usize {
        let (mut known_pages, mut share) = (0, 0.0);
        for (file, starts) in self.0.iter().enumerate() {
            let (pages, part) = match starts {
                Some(starts) => (starts.len(), 1.0),
                None if file == item => (pages, part),
                None => continue,
            };
            known_pages += pages;
            share += index.share(file, part) - index.share(file, 0.0);
        }
        // Nothing but pictures may be laid out yet.
        match share > 0.0 {
            true => (known_pages as f64 / share).round() as usize,
            false => known_pages,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(lengths: &[u32]) -> Index {
        Index {
            main: MainStyle::default(),
            lengths: lengths.to_vec(),
            chapters: Vec::new(),
        }
    }

    #[test]
    fn a_share_counts_the_files_before() {
        let index = index(&[100, 0, 300]);
        let shares = [(0, 0.0), (0, 0.5), (1, 1.0), (2, 0.5), (2, 1.0)];
        let shares = shares.map(|(item, part)| index.share(item, part));
        assert_eq!(shares, [0.0, 0.125, 0.25, 0.625, 1.0]);
    }

    #[test]
    fn known_pages_tell_how_many_there_may_be() {
        let index = index(&[100, 100, 200, 0]);
        let mut table = PageTable::new(4);
        assert_eq!(table.estimate(&index, 2, 0.0, 0), 0);
        assert_eq!(table.estimate(&index, 2, 0.5, 10), 40);
        table.0[0] = Some(vec![PageStart::default(); 6]);
        assert_eq!(table.estimate(&index, 2, 0.5, 10), 32);
        assert_eq!((table.pages_before(3), table.is_complete()), (6, false));
    }
}
