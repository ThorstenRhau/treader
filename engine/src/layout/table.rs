//! Tables: divides the page into columns and sets the cells of a row side by
//! side. A table that would not be readable like that stays a list of
//! paragraphs, one below the other.

use std::collections::BTreeMap;
use std::ops::Range;

use super::look::ParagraphStyle;
use super::pages::{Row, keeps_with_line_above};
use super::paragraph::Context;
use super::{Layout, PIXEL, Unit};
use crate::blocks::{Block, Cell, Content};
use crate::style::Align;
use crate::text::Shaper;

/// The space between two columns, in percent of the text size.
const COLUMN_GAP: Unit = 60;
/// A cell whose text needs several lines is at least this wide, in text sizes.
const NARROWEST: Unit = 5;
/// The number of lines, besides the last, that make a text long. If a row has
/// two long texts, they are no table.
const LONG_CELL: usize = 8;
/// The same as [`NARROWEST`] for a long text.
const NARROWEST_LONG: Unit = 9;
/// Cells of a row that have the same number of lines in the book, from this
/// number on, are lists whose lines belong together.
const SHORTEST_LIST: usize = 3;

pub struct Table {
    /// Its places among the visible blocks.
    pub blocks: Range<usize>,
    /// The columns in the book where cells start. Another one is always empty
    /// or covered, and needs no room.
    starts: Vec<u32>,
    /// Empty if its cells stand below each other.
    columns: Vec<Column>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Column {
    left: Unit,
    width: Unit,
}

impl Table {
    /// The place of a cell among the columns that have room.
    fn columns(&self, cell: Cell) -> Range<usize> {
        let end = cell.column + u32::from(cell.span);
        let place = |column| self.starts.partition_point(|&start| start < column);
        place(cell.column)..place(end)
    }

    /// The place and width of a cell with all columns that it covers.
    fn area(&self, cell: Cell) -> Column {
        let columns = &self.columns[self.columns(cell)];
        let (first, last) = (columns[0], columns[columns.len() - 1]);
        Column {
            left: first.left,
            width: last.left + last.width - first.left,
        }
    }

    /// Divides the width among the columns. Each gets the width of its longest
    /// line. If that is too much, the wide ones share what the others leave.
    /// `widths` has the width of the longest line of each block.
    fn divide(&mut self, cells: &[Cell], widths: &[Unit], width: Unit, gap: Unit) {
        let mut wanted = vec![0; self.starts.len()];
        for (&cell, &width) in cells.iter().zip(widths) {
            let columns = self.columns(cell);
            if columns.len() == 1 {
                wanted[columns.start] = width.max(wanted[columns.start]);
            }
        }
        let limit = share(&wanted, width - gap * (wanted.len() as Unit - 1));
        let mut left = 0;
        self.columns.clear();
        for wanted in wanted {
            let width = wanted.min(limit);
            self.columns.push(Column { left, width });
            left += width + gap;
        }
    }
}

/// The largest width that a column may have, so that all of them fit into
/// `width`.
fn share(wanted: &[Unit], width: Unit) -> Unit {
    let mut wanted = wanted.to_vec();
    wanted.sort_unstable();
    let mut free = width;
    for (index, &column) in wanted.iter().enumerate() {
        let share = free / (wanted.len() - index) as Unit;
        if column > share {
            return share;
        }
        free -= column;
    }
    width
}

/// The style of text in a cell. The user's setting for alignment is for
/// running text, and narrow lines with even edges would have wide gaps.
fn cell_style(block: &Block, area: Column) -> ParagraphStyle {
    ParagraphStyle {
        align: match block.align {
            Align::Center | Align::Right => block.align,
            Align::Left | Align::Justify => Align::Left,
        },
        left: area.left,
        width: area.width,
        indent: 0,
        skips_white_space: true,
        hyphenate: false,
    }
}

impl Layout {
    /// Decides whether the tables around a block and the one above it have
    /// columns, on which the rows of the block depend.
    pub(super) fn divide_tables_at(&mut self, index: usize, shaper: &mut Shaper) {
        if index > 0 {
            self.divide_table_at(index - 1, shaper);
        }
        self.divide_table_at(index, shaper);
    }

    fn divide_table_at(&mut self, index: usize, shaper: &mut Shaper) {
        let Some(cell) = self.block(index).cell else {
            return;
        };
        let mut known = self.tables.iter().rev();
        if known.any(|table| table.blocks.contains(&index)) {
            return;
        }
        let is_inside = |&index: &usize| {
            let block = self.visible.get(index).map(|_| self.block(index));
            block.is_some_and(|block| block.cell.is_some_and(|other| other.table == cell.table))
        };
        let before = (0..index).rev().take_while(is_inside).count();
        let blocks = index - before..index + (index..).take_while(is_inside).count();
        // The gap above a table on a new page takes room from its first row.
        if blocks.start > 0 && self.starts_page(blocks.start) {
            self.divide_table_at(blocks.start - 1, shaper);
        }

        let table = self.divide(blocks.clone(), shaper);
        let has_columns = table.is_some();
        self.tables.push(table.unwrap_or_else(|| Table {
            blocks: blocks.clone(),
            starts: Vec::new(),
            columns: Vec::new(),
        }));
        if !has_columns {
            return;
        }
        for index in blocks.clone() {
            self.break_paragraph(index, shaper);
        }
        if !self.is_readable(blocks.clone()) {
            let last = self.tables.len() - 1;
            self.tables[last].columns.clear();
            for paragraph in self.paragraphs[blocks].iter_mut().flatten() {
                paragraph.lines.clear();
            }
        }
    }

    /// The rows of the table with columns that starts at a block.
    pub(super) fn table_rows(&self, first: usize) -> Vec<Row> {
        let end = self.next_block(first);
        let mut rows = Vec::new();
        let mut has_long_rows = false;
        for cells in self.cells_by_row(first..end) {
            let lines: Vec<_> = (0..)
                .map(|line| self.lines_on(cells.start, line))
                .take_while(|lines| !lines.is_empty())
                .collect();
            has_long_rows |= lines.len() > 1;
            for (line, beside) in lines.iter().enumerate() {
                let glued = line > 0 && self.stays_whole(beside, &cells);
                rows.push(Row {
                    block: cells.start as u32,
                    line: line as u32,
                    height: self.look.line_height(self.text_size(beside)),
                    keep: glued || keeps_with_line_above(line, lines.len()),
                    glued,
                    ..Row::default()
                });
            }
        }
        if has_long_rows {
            let line = self
                .look
                .line_height(self.look.settings.size as Unit * PIXEL);
            let starts_row = |row: &&mut Row| row.line == 0;
            let first_lines = rows.iter_mut().filter(starts_row);
            first_lines.for_each(|row| row.gap = line / 4);
        }
        rows[0].gap = self.gap_above(first);
        rows[0].new_page = self.starts_page(first);
        rows
    }

    /// The columns of a table. None if it has only one, needs more width than
    /// there is or holds more than plain text.
    fn divide(&mut self, blocks: Range<usize>, shaper: &mut Shaper) -> Option<Table> {
        let is_plain = |index| {
            let block = self.block(index);
            matches!(block.content, Content::Text(_)) && block.list_inset == 0.0
        };
        let cells: Vec<Cell> = blocks.clone().map(|index| self.cell(index)).collect();
        let mut starts: Vec<u32> = cells.iter().map(|cell| cell.column).collect();
        starts.sort_unstable();
        starts.dedup();
        if starts.len() < 2 || !blocks.clone().all(is_plain) {
            return None;
        }

        let size = self.look.settings.size as Unit * PIXEL;
        let page = Column {
            left: 0,
            width: self.look.settings.text_width() as Unit * PIXEL,
        };
        let mut widths = Vec::new();
        for index in blocks.clone() {
            let style = cell_style(self.block(index), page);
            self.shape_paragraph(index, style, shaper);
            if let Content::Text(text) = &self.block(index).content {
                let look = &self.look;
                let context = Context { text, look, style };
                widths.push(self.paragraph(index).natural_width(&context, shaper));
            }
        }
        let mut table = Table {
            blocks,
            starts,
            columns: Vec::new(),
        };
        table.divide(&cells, &widths, page.width, size * COLUMN_GAP / 100);
        let has_room = |(&cell, &wanted): (&Cell, &Unit)| {
            let width = table.area(cell).width;
            width >= wanted || width >= NARROWEST * size
        };
        cells.iter().zip(&widths).all(has_room).then_some(table)
    }

    /// Whether a table is easy to read with the lines of its cells side by side.
    fn is_readable(&self, blocks: Range<usize>) -> bool {
        let narrowest = NARROWEST_LONG * self.look.settings.size as Unit * PIXEL;
        let mut cells = blocks.clone();
        if cells.any(|index| self.paragraph(index).cuts_words()) {
            return false;
        }
        self.cells_by_row(blocks.clone()).into_iter().all(|row| {
            // The lines that stay together have to fit on a page.
            let height: u32 = (0..)
                .map(|line| self.lines_on(row.start, line))
                .take_while(|beside| self.stays_whole(beside, &row))
                .map(|beside| u32::from(self.look.line_height(self.text_size(&beside))))
                .sum();
            let gap = match row.start == blocks.start && self.starts_page(row.start) {
                true => self.gap_above(row.start),
                false => 0,
            };
            // For each column, the lines that the book ends itself, and those
            // that end for lack of room.
            let mut counts: BTreeMap<u32, (usize, usize)> = BTreeMap::new();
            for index in row.clone() {
                let count = counts.entry(self.cell(index).column).or_default();
                for line in &self.paragraph(index).lines {
                    match line.is_last {
                        true => count.0 += 1,
                        false => count.1 += 1,
                    }
                }
            }
            let is_long = |index| counts[&self.cell(index).column].1 >= LONG_CELL;
            let is_too_narrow = row
                .clone()
                .any(|index| is_long(index) && self.style(index).width < narrowest);
            let long_cells = counts.values().filter(|count| count.1 >= LONG_CELL);
            // Lists side by side, in which the lines belong together.
            let has_lists = counts.values().any(|&(own, broken)| {
                let same = counts.values().filter(|count| count.0 == own);
                own >= SHORTEST_LIST && broken > 0 && same.count() > 1
            });
            let fits = u32::from(gap) + height <= self.look.settings.text_height().into();
            fits && !is_too_narrow && long_cells.count() < 2 && !has_lists
        })
    }

    /// Whether a line of a table row stays on the page of the line above it.
    /// Only the last cell can go on over a page break. The rest of another one
    /// would come after the start of the next cell.
    fn stays_whole(&self, beside: &[(usize, usize)], row: &Range<usize>) -> bool {
        let last = self.cell(row.end - 1).column;
        beside
            .first()
            .is_some_and(|&(index, _)| self.cell(index).column != last)
    }

    /// The blocks of each row of a table.
    fn cells_by_row(&self, blocks: Range<usize>) -> Vec<Range<usize>> {
        let mut rows: Vec<Range<usize>> = Vec::new();
        for index in blocks {
            match rows.last_mut() {
                Some(row) if self.cell(row.start).row == self.cell(index).row => {
                    row.end = index + 1;
                }
                _ => rows.push(index..index + 1),
            }
        }
        rows
    }

    /// The blocks and their lines that stand side by side on a line of the
    /// table row that starts with block `first`. Outside of tables, this is
    /// only the line itself.
    pub(super) fn lines_on(&self, first: usize, line: usize) -> Vec<(usize, usize)> {
        let Some(table) = self.table(first) else {
            return vec![(first, line)];
        };
        let start = self.cell(first);
        let row = (first..table.blocks.end).take_while(|&index| self.cell(index).row == start.row);
        let mut lines = Vec::new();
        // The lines of the same cell above the block.
        let (mut column, mut above) = (start.column, 0);
        for index in row {
            if self.cell(index).column != column {
                (column, above) = (self.cell(index).column, 0);
            }
            let count = self.paragraph(index).lines.len();
            if (above..above + count).contains(&line) {
                lines.push((index, line - above));
            }
            above += count;
        }
        lines
    }

    /// The style of a block if it is in a table with columns.
    pub(super) fn style_in_table(&self, index: usize) -> Option<ParagraphStyle> {
        let table = self.table(index)?;
        let block = self.block(index);
        Some(cell_style(block, table.area(self.cell(index))))
    }

    /// The table with columns that a block is in.
    pub(super) fn table(&self, index: usize) -> Option<&Table> {
        self.block(index).cell?;
        // It is nearly always the last one.
        let mut tables = self.tables.iter().rev();
        let table = tables.find(|table| table.blocks.contains(&index));
        table.filter(|table| !table.columns.is_empty())
    }

    fn cell(&self, index: usize) -> Cell {
        self.block(index).cell.expect("the block is in a table")
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{all_pages, baselines, shaper, unfinished};
    use super::*;
    use crate::blocks::Section;
    use crate::settings::Settings;
    use crate::test_fonts::{LITERATA, with_units_per_em};
    use crate::text::Family;

    /// A table with a row for each line, whose cells are divided by "|".
    fn table(rows: &str) -> String {
        let cells = |row: &str| format!("<tr><td>{}</td></tr>", row.replace('|', "</td><td>"));
        let rows: String = rows.lines().map(cells).collect();
        format!("<table>{rows}</table>")
    }

    fn words(count: usize) -> String {
        vec!["word"; count].join(" ")
    }

    fn laid_out(css: &str, body: &str) -> Layout {
        let mut layout = unfinished(css, body);
        all_pages(&mut layout, &mut shaper());
        layout
    }

    /// The number of tables with columns.
    fn count(layout: &Layout) -> usize {
        let tables = layout.tables.iter();
        tables.filter(|table| !table.columns.is_empty()).count()
    }

    fn has_columns(body: &str) -> bool {
        count(&laid_out("", body)) > 0
    }

    fn rows(css: &str, body: &str) -> Vec<Row> {
        let mut layout = unfinished(css, body);
        let (mut rows, mut index) = (Vec::new(), 0);
        while index < layout.visible.len() {
            rows.extend(layout.block_rows(index, &mut shaper()));
            index = layout.next_block(index);
        }
        rows
    }

    /// The first row of the second page.
    fn second_page(css: &str, body: &str) -> Row {
        laid_out(css, body).page_rows(1, &mut shaper())[0]
    }

    /// The left edge and width of a block in pixels.
    fn area(layout: &Layout, block: usize) -> (Unit, Unit) {
        let style = layout.style(block);
        (style.left / PIXEL, style.width / PIXEL)
    }

    #[test]
    fn wide_columns_share_what_the_others_leave() {
        assert_eq!(share(&[10, 50, 20], 100), 100);
        assert_eq!(share(&[10, 500, 20], 100), 70);
        assert_eq!(share(&[500, 10, 80], 100), 45);
        assert_eq!(share(&[500, 40, 80], 90), 30);
    }

    #[test]
    fn columns_are_as_wide_as_the_words_in_a_font_with_other_units() {
        // As if Literata were drawn on twice as many units, so that its
        // letters look half as large.
        let [upright, italic] = LITERATA.map(|font| with_units_per_em(font, 2000));
        let font = Family::variable(upright, italic).unwrap();
        let body = table("understanding|two");
        let mut halved = unfinished("", &body);
        all_pages(&mut halved, &mut Shaper::new(vec![font], "en"));
        let (usual, halved) = (area(&laid_out("", &body), 0).1, area(&halved, 0).1);
        assert!((2 * halved - usual).abs() <= 2, "{halved} of {usual}");
    }

    #[test]
    fn the_cells_of_a_row_stand_side_by_side() {
        let mut layout = unfinished("", &table("one|two\nthree|four"));
        let page = &all_pages(&mut layout, &mut shaper())[0];
        // Half a line keeps the table apart from what is above.
        assert_eq!(baselines(page), [28 + 96, 28 + 96 + 56]);
        // The first column is as wide as its longest word. The second one
        // starts after a gap of 0.6 times the text size.
        let (left, width) = area(&layout, 0);
        assert_eq!((left, area(&layout, 1).0), (0, width + 24));
        assert_eq!(area(&layout, 2), (left, width));
        let mut glyphs = page.text.iter().flat_map(|run| &run.glyphs);
        assert_eq!(glyphs.nth(3).unwrap().x / PIXEL, 56 + width + 24);
    }

    #[test]
    fn a_long_cell_wraps_in_its_column() {
        let body = table(&format!("1.|{}\n2.|two", words(30)));
        let layout = laid_out("", &body);
        // The columns fill the page, except for what is lost by rounding.
        let (left, width) = area(&layout, 1);
        assert!((959..=960).contains(&(left + width)));
        // Without an indent, and to the left although the text is justified.
        let style = layout.style(1);
        assert_eq!((style.align, style.indent), (Align::Left, 0));
        let lines = layout.paragraph(1).lines.len();
        assert!(lines > 2);
        // A quarter of a line between the rows keeps them apart.
        let rows = rows("", &body);
        assert_eq!((rows.len(), rows[lines].gap), (lines + 1, 14));
    }

    #[test]
    fn centred_cells_and_those_on_the_right_stay_so() {
        let css = "td { text-align: center } td + td { text-align: right }";
        let layout = laid_out(css, &table("one|two"));
        let aligns = [0, 1].map(|block| layout.style(block).align);
        assert_eq!(aligns, [Align::Center, Align::Right]);
    }

    #[test]
    fn a_cell_can_cover_several_columns() {
        let body = "<table><tr><td colspan='2'>a long title over both of the cells</td></tr>
            <tr><td>one word</td><td>two words</td></tr></table>";
        let layout = laid_out("", body);
        let [title, last] = [0, 2].map(|block| layout.style(block));
        assert_eq!((title.left, title.width), (0, last.left + last.width));
        // A title does not make its columns wider, so it may need more lines.
        assert!(layout.paragraph(0).lines.len() > 1);
    }

    #[test]
    fn columns_without_text_take_no_room() {
        let without = laid_out("", &table("one|two"));
        let empty = laid_out("", &table("one||&#160;|two"));
        assert_eq!(area(&empty, 1), area(&without, 1));
        // Also if a cell covers them in every row.
        let covered = "<table><tr><td colspan='9'>one</td><td>two</td></tr></table>";
        assert_eq!(area(&laid_out("", covered), 1), area(&without, 1));
    }

    #[test]
    fn a_table_that_would_not_be_readable_is_a_list_of_paragraphs() {
        let long = words(40);
        let list = |last: &str| ["one", "two", last].join("<br/>");
        let unreadable = [
            // Each column would have less than five times the text size.
            [long.as_str(); 6].join("|"),
            // Two texts, and a text in a narrow column.
            format!("{0}|{0}", words(80)),
            format!("{}|{long}|{long}", words(80)),
            // A word that is wider than its column.
            format!("{}|{long}", "x".repeat(60)),
            // The lines of the lists would no longer be beside each other.
            format!("{}|{}", list(&long), list("three")),
            // More than text.
            "one|<img src='a'/>".to_owned(),
            "one|<hr/>".to_owned(),
            "one|<ul><li>two</li></ul>".to_owned(),
            // A single column.
            "one\ntwo".to_owned(),
        ];
        for rows in unreadable {
            let body = table(&rows);
            assert!(!has_columns(&body), "{rows}");
            let mut paragraphs = body.clone();
            for name in ["table>", "tr>", "td>"] {
                paragraphs = paragraphs.replace(name, "div>");
            }
            let pages = |body| all_pages(&mut unfinished("", body), &mut shaper());
            assert_eq!(pages(&body), pages(&paragraphs), "{rows}");
        }
        assert!(has_columns(&table(&format!("one|{long}"))));
        let lists = format!("{}|{}", list("three"), list("four"));
        assert!(has_columns(&table(&lists)));
    }

    #[test]
    fn paragraphs_in_a_cell_follow_each_other() {
        let body = table("one<br/>two|<p>three</p><p>four</p><p>five</p>");
        let layout = laid_out("", &body);
        let lines = [0, 1, 2, 3].map(|line| layout.lines_on(0, line));
        assert_eq!(lines[0], [(0, 0), (1, 0)]);
        assert_eq!(lines[1], [(0, 1), (2, 0)]);
        assert_eq!(lines[2], [(3, 0)]);
        assert!(lines[3].is_empty());
        assert_eq!(rows("", &body).len(), 3);
    }

    #[test]
    fn large_text_in_a_cell_makes_its_line_higher() {
        let body = table("one|<b>two</b>\nthree|four") + "<p>the ordinary text</p>";
        let rows = rows("b { font-size: 2em }", &body);
        let heights: Vec<u16> = rows.iter().map(|row| row.height).collect();
        assert_eq!(heights, [96, 56, 56]);
    }

    #[test]
    fn a_table_stands_apart_from_the_text_around_it() {
        let css = "p { margin: 0; text-indent: 1em }";
        let body = format!("<p>one</p>{}<p>two</p><p>three</p>", table("a|b\nc|d"));
        let gaps: Vec<u16> = rows(css, &body).iter().map(|row| row.gap).collect();
        assert_eq!(gaps, [0, 28, 0, 28, 0]);
        // As below a heading, the next paragraph has no indent.
        let layout = laid_out(css, &body);
        let indents = [5, 6].map(|block| layout.style(block).indent / PIXEL);
        assert_eq!(indents, [0, 48]);
    }

    #[test]
    fn a_heading_stays_with_the_table_below() {
        let body = "<p>one</p>".repeat(8) + "<h4>two</h4>" + &table("a|b\nc|d");
        assert_eq!(second_page("p, h4 { margin: 0 }", &body).block, 8);
    }

    #[test]
    fn a_table_with_columns_is_no_caption() {
        let css = "td { text-align: center }";
        let picture = "<img src='a'/>";
        let has_caption = |body: &str| rows(css, body)[1].keep;
        assert!(!has_caption(&format!("{picture}{}", table("one|two"))));
        // Text below a picture in the same table can be one.
        assert!(has_caption(&table(&format!("{picture}\none"))));
        // So can text on one side of a table without columns.
        let caption = "<p style='text-align: center'>one</p>";
        assert!(has_caption(&(table(picture) + caption)));
        assert!(has_caption(&(picture.to_owned() + &table("one"))));
    }

    /// A table over several pages, in which either cell can be the longer one.
    fn long_table() -> String {
        let rows = [(2, 30), (20, 3), (1, 90), (24, 2), (1, 1), (20, 45)];
        let rows = rows.map(|(left, right)| format!("{}|{}", words(left), words(right)));
        let text = words(50);
        format!("<p>{text}</p>{}<p>{text}</p>", table(&rows.join("\n")))
    }

    #[test]
    fn a_table_goes_on_over_page_breaks() {
        let body = long_table();
        let mut layout = unfinished("", &body);
        let mut shaper = shaper();
        let pages = all_pages(&mut layout, &mut shaper);
        assert!(count(&layout) == 1 && pages.len() > 3);
        // Every letter is on one of the pages.
        let runs = pages.iter().flat_map(|page| &page.text);
        let letters: usize = runs.map(|run| run.glyphs.len()).sum();
        assert_eq!(letters, Section::from_html("", &body).length);
        // Some pages start inside of a row.
        let mut starts = layout.page_starts.iter();
        assert!(starts.any(|start| start.line > 0));
        let positions: Vec<usize> = pages.iter().map(|page| page.position).collect();
        assert!(positions.is_sorted_by(|a, b| a < b), "{positions:?}");
        for (page, &position) in positions.iter().enumerate() {
            let mut layout = unfinished("", &body);
            assert_eq!(layout.page_at(position, &mut shaper), Some(page));
        }
    }

    #[test]
    fn a_page_break_does_not_part_two_cells() {
        let list = |lines| vec!["word"; lines].join("<br/>");
        let rows = format!("{0}|{0}\n{0}|{0}", list(6));
        assert_eq!(second_page("", &table(&rows)).line, 0);
        // The last cell can go on alone, but not the one before it.
        let rows = format!("{}|{}", list(6), list(20));
        assert_eq!(second_page("", &table(&rows)).line, 9);
        let rows = format!("{0}|{0}\n{0}|{1}", list(6), list(2));
        assert_eq!(second_page("", &table(&rows)).line, 0);
        // These would have to break before the last cell is alone.
        for last in [20, 2] {
            let rows = format!("{}|{}", list(20), list(last));
            assert!(!has_columns(&table(&rows)));
        }
        // At the start of a section, the gap above takes the room of a line.
        let rows = table(&format!("{0}|{0}", list(10)));
        assert!(!has_columns(&rows));
        assert!(has_columns(&("<p>one</p>".to_owned() + &rows)));
    }

    #[test]
    fn empty_cells_leave_no_gap_around_a_table_with_columns() {
        let gaps = |cells: &str| {
            // The other paragraphs make no gap the ordinary one.
            let (before, after) = ("<p>one</p>".repeat(3), "<p>two</p>".repeat(2));
            let body = before + &table(cells) + &after;
            assert!(has_columns(&body));
            let rows = rows("p { margin: 0 }", &body);
            rows.iter().map(|row| row.gap).collect::<Vec<u16>>()
        };
        assert_eq!(gaps("&#160;|&#160;\na|b\n&#160;|&#160;"), gaps("a|b"));
    }

    #[test]
    fn a_long_cell_is_too_narrow_also_with_several_paragraphs() {
        // Together they take ten lines that are full.
        let cell = format!("<p>{}</p>", words(6)).repeat(5);
        let narrow = format!("{0}|{0}|{0}|{1}", words(10), cell);
        assert!(!has_columns(&table(&narrow)));
    }

    #[test]
    fn a_table_at_another_size_is_the_same_as_a_new_one() {
        let mut layout = unfinished("", &long_table());
        let mut shaper = shaper();
        all_pages(&mut layout, &mut shaper);
        // At the last size, the table becomes paragraphs.
        for (size, tables) in [(30, 1), (44, 1), (90, 0)] {
            let settings = Settings {
                size,
                ..Settings::for_tests()
            };
            layout.restart(settings);
            let mut new = unfinished("", &long_table());
            new.restart(settings);
            let pages = all_pages(&mut layout, &mut shaper);
            assert_eq!(pages, all_pages(&mut new, &mut shaper));
            assert_eq!(count(&layout), tables);
        }
    }

    #[test]
    fn a_position_in_the_second_column_finds_its_row() {
        let mut layout = unfinished("", &table(&vec!["one|two"; 30].join("\n")));
        // The half line above the table leaves room for nine rows, with six
        // letters in each.
        let pages = [6 * 8 + 3, 6 * 9 + 3].map(|at| layout.page_at(at, &mut shaper()));
        assert_eq!(pages, [0, 1].map(Some));
    }
}
