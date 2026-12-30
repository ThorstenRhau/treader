//! Page breaking: decides after which row a page ends.

/// A line of text, an image or a rule. Heights are in pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Row {
    /// The place among the visible blocks.
    pub block: u32,
    /// The line in the paragraph.
    pub line: u32,
    /// The space above. It disappears when a page ends there, but not at the
    /// start of the section or after a page break in the book.
    pub gap: u16,
    pub height: u16,
    /// The row belongs on the same page as the one before it.
    pub keep: bool,
    /// Even more than `keep`: a page break before the row would divide a drop
    /// cap or part cells that stand side by side.
    pub glued: bool,
    /// The book starts a new page or section here.
    pub new_page: bool,
}

/// The space above a row that is the first on its page if `is_first`.
pub fn gap(row: &Row, is_first: bool) -> u16 {
    if is_first && !row.new_page {
        0
    } else {
        row.gap
    }
}

/// How many of the rows go on a page, or None if they fit and more could
/// follow. The page may end early to keep rows together. If that would leave
/// it empty, it ends where it is full, or else before glued rows that do not
/// fit.
pub fn page_length(rows: &[Row], page_height: u16) -> Option<usize> {
    let mut height = 0;
    let (mut last_break, mut last_row) = (None, None);
    for (at, row) in rows.iter().enumerate() {
        let is_first = at == 0;
        if !is_first && row.new_page {
            return Some(at);
        }
        if !is_first && !row.keep {
            last_break = Some(at);
        }
        if !is_first && !row.glued {
            last_row = Some(at);
        }
        height += gap(row, is_first) as u32 + row.height as u32;
        if !is_first && height > page_height as u32 {
            return Some(last_break.or(last_row).unwrap_or(at));
        }
    }
    None
}

/// Whether line `line` of a paragraph must follow the one before it. At least
/// two lines stay together on each side of a page break.
pub fn keeps_with_line_above(line: usize, lines: usize) -> bool {
    line == 1 || (line > 0 && line + 1 == lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> Row {
        Row {
            height: 10,
            ..Row::default()
        }
    }

    /// The rows of paragraphs with these numbers of lines.
    fn paragraphs(lines: &[usize]) -> Vec<Row> {
        let mut rows = Vec::new();
        for &lines in lines {
            rows.extend((0..lines).map(|line| Row {
                keep: keeps_with_line_above(line, lines),
                ..row()
            }));
        }
        rows
    }

    #[test]
    fn fills_the_page() {
        assert_eq!(page_length(&[row(); 5], 40), Some(4));
        assert_eq!(page_length(&[row(); 4], 40), None);
    }

    #[test]
    fn leaves_at_least_two_lines_on_both_pages() {
        // The first page would end with the first line of a paragraph.
        assert_eq!(page_length(&paragraphs(&[3, 4]), 40), Some(3));
        // The next page would start with the last line of a paragraph.
        assert_eq!(page_length(&paragraphs(&[5]), 40), Some(3));
        assert_eq!(page_length(&paragraphs(&[6]), 40), Some(4));
        // Three lines cannot be divided.
        assert_eq!(page_length(&paragraphs(&[2, 3]), 40), Some(2));
    }

    #[test]
    fn headings_stay_with_the_text_below() {
        let mut rows = paragraphs(&[3, 1, 4]);
        rows[4].keep = true;
        assert_eq!(page_length(&rows, 40), Some(3));
        assert_eq!(page_length(&rows, 50), Some(3));
        assert_eq!(page_length(&rows, 60), Some(6));
    }

    #[test]
    fn a_page_is_never_empty() {
        let rows = [Row {
            keep: true,
            ..row()
        }; 5];
        assert_eq!(page_length(&rows, 40), Some(4));
        assert_eq!(page_length(&rows, 5), Some(1));
        assert_eq!(page_length(&rows[..1], 5), None);
    }

    #[test]
    fn a_drop_cap_that_does_not_fit_below_a_heading_leaves_it() {
        let mut rows = [Row {
            keep: true,
            ..row()
        }; 6];
        for row in &mut rows[3..5] {
            row.glued = true;
        }
        assert_eq!(page_length(&rows, 40), Some(2));
        assert_eq!(page_length(&rows, 50), Some(5));
        // One that is higher than the page cannot stay whole.
        assert_eq!(page_length(&rows[2..], 20), Some(2));
    }

    #[test]
    fn page_breaks_in_the_book_are_kept() {
        let mut rows = [row(); 3];
        rows[0].new_page = true;
        rows[2].new_page = true;
        assert_eq!(page_length(&rows, 40), Some(2));
    }

    #[test]
    fn gaps_take_space_except_at_the_top() {
        let mut rows = [Row { gap: 5, ..row() }; 4];
        assert_eq!(page_length(&rows, 40), Some(3));
        rows[0].new_page = true;
        assert_eq!(page_length(&rows, 40), Some(2));
        assert_eq!(gap(&rows[0], true), 5);
        assert_eq!(gap(&rows[1], true), 0);
        assert_eq!(gap(&rows[1], false), 5);
    }
}
