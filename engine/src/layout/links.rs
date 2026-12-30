//! Where the links of a page are, and which one a touch means.

use std::ops::Range;

use super::{Area, Layout, Page, Unit};
use crate::blocks::{Anchor, Block, Content, Section, TextLink};

/// How far from a link a touch may be, in pixels, which is 3.4 mm. The mark of
/// a note is only about 12 px wide.
const REACH: i32 = 40;

/// The place of a link on a page. A link over two lines has two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageLink {
    pub area: Area,
    /// The number of its block in the section, and of the link in the block.
    pub block: u32,
    pub link: u32,
}

/// What the letters of a link cover on a line.
pub(super) struct Span {
    /// The number of the link in its block.
    pub link: usize,
    pub x: Range<Unit>,
    /// The area has the height of the line, and starts higher if this is
    /// above it.
    pub top: Unit,
}

impl Span {
    /// Adds a glyph of a link to the spans of a line.
    pub fn add(spans: &mut Vec<Span>, link: usize, x: Range<Unit>, top: Unit) {
        match spans.last_mut() {
            Some(span) if span.link == link => {
                span.x = span.x.start.min(x.start)..span.x.end.max(x.end);
                span.top = span.top.min(top);
            }
            _ => spans.push(Span { link, x, top }),
        }
    }

    /// The span in a block and on a line, in pixels.
    pub fn on_page(self, block: usize, line: &Range<Unit>) -> PageLink {
        PageLink {
            // Raised letters on the first line can reach above the screen.
            area: Area::around(self.x, line.start.min(self.top)..line.end),
            block: block as u32,
            link: self.link as u32,
        }
    }
}

impl Page {
    /// The link nearest to a point, if one is near enough to be meant.
    pub fn link_at(&self, x: u16, y: u16) -> Option<&PageLink> {
        let squared_distance = |area: Area| {
            let outside = |at: u16, start: u16, length: u16| {
                let (at, start) = (i32::from(at), i32::from(start));
                (start - at).max(at - start - i32::from(length)).max(0)
            };
            let across = outside(x, area.x, area.width);
            let down = outside(y, area.y, area.height);
            across * across + down * down
        };
        let links = self.links.iter();
        let nearest = links.min_by_key(|link| squared_distance(link.area))?;
        (squared_distance(nearest.area) <= REACH * REACH).then_some(nearest)
    }
}

impl Layout {
    /// The element with an id, if the section has one.
    pub fn anchor(&self, id: &str) -> Option<&Anchor> {
        self.section.anchors.iter().find(|anchor| anchor.id == id)
    }

    /// What the section is made of.
    pub fn section(&self) -> &Section {
        &self.section
    }

    /// The link at a place on a page, with the block that it is in.
    pub fn link(&self, at: &PageLink) -> (&Block, &TextLink) {
        let block = &self.section.blocks[at.block as usize];
        let Content::Text(text) = &block.content else {
            unreachable!("only text has links");
        };
        (block, &text.links[at.link as usize])
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{all_pages, shaper, unfinished};
    use super::super::{MainStyle, PIXEL};
    use super::*;
    use crate::settings::Settings;

    const WORDS: &str = "The river ran slowly past the old mill, and nobody in the
        village could remember a summer that had been so extraordinarily quiet. Even
        the children had stopped shouting, because their grandmother was asleep.";

    fn first_page(css: &str, body: &str) -> (Layout, Page) {
        first_page_of(unfinished(css, body))
    }

    fn first_page_with(settings: Settings, body: &str) -> (Layout, Page) {
        let section = Section::from_html("", body);
        let main = MainStyle::of(&section.blocks);
        first_page_of(Layout::new(section, main, settings))
    }

    fn first_page_of(mut layout: Layout) -> (Layout, Page) {
        let page = all_pages(&mut layout, &mut shaper()).swap_remove(0);
        (layout, page)
    }

    /// The numbers of the glyphs whose origin is in an area, counted through
    /// the page.
    fn inside(page: &Page, area: Area) -> Vec<usize> {
        let is_in = |length: Unit, start: u16, size: u16| {
            (i32::from(start)..i32::from(start + size)).contains(&(length / PIXEL))
        };
        let glyphs = page.text.iter().flat_map(|run| &run.glyphs).enumerate();
        glyphs
            .filter(|(_, glyph)| {
                is_in(glyph.x, area.x, area.width) && is_in(glyph.y, area.y, area.height)
            })
            .map(|(number, _)| number)
            .collect()
    }

    fn glyphs_in_links(page: &Page) -> Vec<Vec<usize>> {
        let links = page.links.iter();
        links.map(|link| inside(page, link.area)).collect()
    }

    fn glyph_count(page: &Page) -> usize {
        page.text.iter().map(|run| run.glyphs.len()).sum()
    }

    fn glyph_x(page: &Page, number: usize) -> u16 {
        let mut glyphs = page.text.iter().flat_map(|run| &run.glyphs);
        (glyphs.nth(number).unwrap().x / PIXEL) as u16
    }

    #[test]
    fn a_link_has_an_area_around_its_letters() {
        let (layout, page) = first_page("", "<p>one <a href='#x'>two</a> three</p>");
        assert_eq!(glyphs_in_links(&page), [[3, 4, 5]]);
        let area = page.links[0].area;
        assert_eq!((area.x, area.y, area.height), (glyph_x(&page, 3), 56, 56));
        // It ends with the last letter, before the space.
        let right = area.x + area.width;
        assert!(right > glyph_x(&page, 5) + 10 && right < glyph_x(&page, 6));
        let (block, link) = layout.link(&page.links[0]);
        assert_eq!(link.target.anchor.as_deref(), Some("x"));
        assert_eq!(block.position, 0);
    }

    #[test]
    fn a_link_over_several_lines_has_an_area_on_each() {
        // Justified, with a hyphen at the end of a line.
        let mut shaper = shaper();
        let words = "incomprehensibility ".repeat(12);
        let mut layout = unfinished("", &format!("<p><a href='#x'>{words}</a></p>"));
        let page = all_pages(&mut layout, &mut shaper).swap_remove(0);
        let quality = layout.quality(&mut shaper);
        assert!(quality.hyphens > 0 && quality.lines == page.links.len());
        let areas = glyphs_in_links(&page);
        assert_eq!(areas.concat(), (0..glyph_count(&page)).collect::<Vec<_>>());
        // Every line but the last reaches the right margin.
        for link in &page.links[..page.links.len() - 1] {
            assert!(link.area.x + link.area.width >= 56 + 960 - 1);
        }
    }

    #[test]
    fn links_in_table_cells_have_their_own_areas() {
        let body = "<table><tr><td><a href='#a'>name</a></td>
                    <td><a href='#b'>value</a></td></tr></table>";
        let (layout, page) = first_page("", body);
        assert_eq!(
            glyphs_in_links(&page),
            [vec![0, 1, 2, 3], vec![4, 5, 6, 7, 8]]
        );
        let targets: Vec<_> = (page.links.iter())
            .map(|link| layout.link(link).1.target.anchor.clone().unwrap())
            .collect();
        assert_eq!(targets, ["a", "b"]);
        assert_eq!(page.links[0].area.y, page.links[1].area.y);
    }

    #[test]
    fn a_page_from_its_start_has_the_same_links() {
        let paragraph = format!("<p><a href='#x'>{WORDS}</a> <a href='#y'><sup>1</sup></a></p>");
        let row = "<tr><td><a href='#a'>name</a></td><td><a href='#b'>value</a></td></tr>";
        let body = format!(
            "{}<table>{}</table>{paragraph}",
            paragraph.repeat(4),
            row.repeat(14)
        );
        let (mut whole, mut shaper) = (unfinished("", &body), shaper());
        let pages = all_pages(&mut whole, &mut shaper);
        assert!(pages.len() > 2 && pages.iter().all(|page| !page.links.is_empty()));

        let mut known = unfinished("", &body);
        known.use_page_starts(whole.page_starts().to_vec());
        for (number, page) in pages.iter().enumerate().rev() {
            assert_eq!(known.page(number, &mut shaper).links, page.links);
        }
    }

    #[test]
    fn a_link_from_a_drop_cap_on_covers_the_lines_beside_it() {
        let css = ".cap { float: left; font-size: 3em }";
        let body = format!("<p><a href='#x'><span class='cap'>T</span>{WORDS}</a></p>");
        let (_, page) = first_page(css, &body);
        // All letters but the large one, which has no area of its own.
        assert!(page.links.iter().all(|link| link.area.height == 56));
        let found: usize = glyphs_in_links(&page).iter().map(Vec::len).sum();
        assert_eq!(found, glyph_count(&page) - 1);
        assert!(page.links[0].area.x > 56 + 30 && page.links[2].area.x == 56);
    }

    #[test]
    fn a_raised_number_is_in_its_area() {
        let (_, page) = first_page("", "<p>one<a href='#n'><sup>1</sup></a> two</p>");
        assert_eq!(glyphs_in_links(&page), [[3]]);
        // Its top can be above the line, so the area goes up there too.
        let area = page.links[0].area;
        assert!(area.y < 56 && area.y + area.height == 56 + 56);
    }

    #[test]
    fn a_raised_number_at_the_top_of_the_screen_has_its_area_there() {
        let mut settings = Settings::for_tests();
        settings.margins.top = 0;
        let (_, page) = first_page_with(settings, "<p><a href='#n'><sup>1</sup></a> two</p>");
        let area = page.links[0].area;
        assert_eq!(area.y, 0);
        assert_eq!(page.link_at(area.x, 500), None);
    }

    #[test]
    fn a_hyphen_goes_with_the_letters_before_it() {
        // Narrow, so that lines break where the link starts.
        let mut settings = Settings::for_tests();
        settings.screen.width = 301;
        let words = "incompre<a href='#x'>hensibility</a> ".repeat(12);
        let (_, page) = first_page_with(settings, &format!("<p>{words}</p>"));
        // A hyphen alone would be an area of its own.
        assert!(glyphs_in_links(&page).iter().all(|glyphs| glyphs.len() > 1));
    }

    #[test]
    fn links_change_no_text() {
        // The link ends within a word.
        let with = format!(
            "<p>{}</p>",
            WORDS.replace("extraord", "<a href='#x'>extraord</a>")
        );
        let without = format!("<p>{}</p>", WORDS.replace("extraord", "<a>extraord</a>"));
        let (_, with) = first_page("", &with);
        let (_, without) = first_page("", &without);
        assert_eq!(with.text, without.text);
        assert!(!with.links.is_empty() && without.links.is_empty());
    }

    #[test]
    fn a_touch_means_the_nearest_link_within_reach() {
        let link = |x, link| PageLink {
            area: Area {
                x,
                y: 100,
                width: 20,
                height: 20,
            },
            block: 0,
            link,
        };
        let page = Page {
            links: vec![link(100, 0), link(150, 1)],
            ..Page::default()
        };
        let at = |x, y| page.link_at(x, y).map(|link| link.link);
        assert_eq!(at(110, 110), Some(0));
        assert_eq!([at(61, 110), at(59, 110)], [Some(0), None]);
        assert_eq!([at(110, 159), at(110, 161)], [Some(0), None]);
        // 28 px in both directions are 39.6, and 30 px are 42.
        assert_eq!([at(72, 72), at(70, 70)], [Some(0), None]);
        assert_eq!([at(130, 110), at(140, 110)], [Some(0), Some(1)]);
        assert_eq!(Page::default().link_at(0, 0), None);
    }
}
