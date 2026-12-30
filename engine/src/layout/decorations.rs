//! Underlines and lines through text: black rules on whole rows of pixels.
//!
//! They are placed with the glyphs of a line and move none of them.

use std::ops::Range;

use super::{Area, PIXEL, Unit};
use crate::style::Decoration;
use crate::text::{Metrics, Stroke};

/// Collects the rules of one line, glyph by glyph from the left.
pub(super) struct Rules {
    /// The baseline of the line, on a whole pixel.
    baseline: Unit,
    /// The underline and the line through that are still growing.
    open: [Option<Stretch>; 2],
    done: Vec<Area>,
}

/// Text in a row that has the same line under or through it.
struct Stretch {
    x: Range<Unit>,
    /// Of its largest text, which decides where the rule is and how thick.
    text: Font,
}

/// The font of a piece of text, and how far it is raised.
#[derive(Clone, Copy)]
pub(super) struct Font {
    pub size: Unit,
    pub raise: Unit,
    pub metrics: Metrics,
}

impl Rules {
    pub fn new(baseline: Unit) -> Self {
        Rules {
            baseline,
            open: [None, None],
            done: Vec::new(),
        }
    }

    /// Adds a glyph, or the space after a word. What has the same line as what
    /// came before it is joined with it, also over the gap between them.
    pub fn add(&mut self, decoration: Decoration, x: Range<Unit>, text: Font) {
        let has = [decoration.underline, decoration.line_through];
        for (kind, has) in has.into_iter().enumerate() {
            if !has {
                self.close(kind);
                continue;
            }
            match &mut self.open[kind] {
                Some(stretch) => {
                    stretch.x.start = stretch.x.start.min(x.start);
                    stretch.x.end = stretch.x.end.max(x.end);
                    if text.size > stretch.text.size {
                        stretch.text = text;
                    }
                }
                None => {
                    let x = x.clone();
                    self.open[kind] = Some(Stretch { x, text });
                }
            }
        }
    }

    pub fn finish(mut self) -> Vec<Area> {
        self.close(0);
        self.close(1);
        self.done
    }

    fn close(&mut self, kind: usize) {
        let Some(Stretch { x, text }) = self.open[kind].take() else {
            return;
        };
        let stroke = [text.metrics.underline, text.metrics.line_through][kind];
        let (top, thickness) = place(stroke, self.baseline - text.raise, text);
        self.done.push(Area::around(x, top..top + thickness));
    }
}

/// The top and the thickness of a rule, both whole pixels and at least one
/// thick, so that it is sharp on the screen.
fn place(stroke: Stroke, baseline: Unit, text: Font) -> (Unit, Unit) {
    let scaled = |length: i32| {
        i64::from(length) * i64::from(text.size) / i64::from(text.metrics.units_per_em)
    };
    let whole = |length: i64| (length as Unit + PIXEL / 2).div_euclid(PIXEL) * PIXEL;
    let thickness = whole(scaled(stroke.thickness)).max(PIXEL);
    let top = whole(i64::from(baseline) - scaled(stroke.position));
    (top, thickness)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{all_pages, baselines, shaper, unfinished};
    use super::super::{Glyph, Layout, MainStyle, Page};
    use super::*;
    use crate::blocks::Section;
    use crate::settings::Settings;
    use crate::test_fonts::{LITERATA, SOURCE_SERIF};
    use crate::text::{Face, Family, Shaper, amaron, literata};

    const WORDS: &str = "The river ran slowly past the old mill, and nobody in the
        village could remember a summer that had been so extraordinarily quiet. Even
        the children had stopped shouting, because their grandmother was asleep.";

    fn page(css: &str, body: &str) -> Page {
        all_pages(&mut unfinished(css, body), &mut shaper()).swap_remove(0)
    }

    fn glyphs(page: &Page) -> Vec<Glyph> {
        page.text
            .iter()
            .flat_map(|run| run.glyphs.clone())
            .collect()
    }

    /// The left and right edge of each rule.
    fn edges(page: &Page) -> Vec<(u16, u16)> {
        let edges = |rule: &Area| (rule.x, rule.x + rule.width);
        page.rules.iter().map(edges).collect()
    }

    /// The pixel that a place is in.
    fn left(x: Unit) -> u16 {
        (x / PIXEL) as u16
    }

    #[test]
    fn a_line_goes_under_the_text_that_has_it_and_only_there() {
        let with = page("", "<p>one <u>two three</u> four</p>");
        let without = page("", "<p>one <span>two three</span> four</p>");
        assert!(without.rules.is_empty());
        // Nothing else differs.
        assert_eq!(with.text, without.text);
        assert_eq!(with.words, without.words);

        // From the "t" of "two" to where the space after "three" starts.
        let glyphs = glyphs(&with);
        let [(start, end)] = edges(&with)[..] else {
            panic!("{:?}", with.rules);
        };
        assert_eq!(start, left(glyphs[3].x));
        assert!(end > left(glyphs[10].x) && end <= left(glyphs[11].x));
    }

    #[test]
    fn a_line_is_a_whole_number_of_pixels_below_the_baseline() {
        let page = page("", "<p><u>one</u></p>");
        let baseline = baselines(&page)[0] as u16;
        let rule = page.rules[0];
        // Literata at 40 px puts it 4 px below the baseline, 2 px thick.
        assert_eq!((rule.y - baseline, rule.height), (4, 2));
    }

    #[test]
    fn a_line_is_at_least_one_pixel_thick() {
        let metrics = Metrics {
            units_per_em: 1000,
            ..Metrics::default()
        };
        let text = Font {
            size: 20 * PIXEL,
            raise: 0,
            metrics,
        };
        let stroke = Stroke {
            position: -100,
            thickness: 10,
        };
        assert_eq!(place(stroke, 100 * PIXEL, text), (102 * PIXEL, PIXEL));
        // A place between two rows is rounded to the nearer one.
        let between = Stroke {
            position: -130,
            thickness: 10,
        };
        assert_eq!(place(between, 100 * PIXEL, text), (103 * PIXEL, PIXEL));
    }

    #[test]
    fn lines_of_nested_elements_go_on_without_a_break() {
        let nested = page("", "<p><u>one <i>two</i> <b>three</b></u></p>");
        assert_eq!(nested.rules.len(), 1);
        let inherited = page(
            ".u { text-decoration: underline }",
            "<div class='u'><p>one <i style='text-decoration: none'>two</i> three</p></div>",
        );
        assert_eq!(inherited.rules.len(), 1);
        // From the margin, as the text is not indented.
        assert_eq!(edges(&inherited)[0].0, 56);
        // Two elements leave the space between them bare.
        let apart = page("", "<p><u>one</u> <u>two</u></p>");
        let [first, second] = edges(&apart)[..] else {
            panic!("{:?}", apart.rules);
        };
        assert!(second.0 > first.1 + 5);
    }

    #[test]
    fn raised_text_does_not_move_the_line_of_the_text_around_it() {
        let raised = page("", "<p><u><sup>1</sup>one<sup>2</sup></u></p>");
        let plain = page("", "<p><u>one</u></p>");
        let [rule] = raised.rules[..] else {
            panic!("{:?}", raised.rules);
        };
        // Also where raised text comes first. The "o" is on the baseline.
        let below = |rule: Area, o: Glyph| i32::from(rule.y) - o.y / PIXEL;
        assert_eq!(
            below(rule, glyphs(&raised)[1]),
            below(plain.rules[0], glyphs(&plain)[0])
        );
        // Raised text that alone has a line has it just below itself.
        let alone = page("", "<p>one<sup><u>2</u></sup></p>");
        let under = below(alone.rules[0], glyphs(&alone)[3]);
        assert!((1..=4).contains(&under), "{under}");
    }

    #[test]
    fn a_part_of_a_word_can_have_a_line() {
        let page = page("", "<p><u>Ann</u>: yes</p>");
        let glyphs = glyphs(&page);
        let [(_, end)] = edges(&page)[..] else {
            panic!("{:?}", page.rules);
        };
        assert!(end <= left(glyphs[3].x) + 1);
    }

    #[test]
    fn a_line_goes_under_each_line_of_text() {
        let body = |tag: &str| format!("<p><{tag}>{WORDS}</{tag}></p>");
        let with = page("", &body("u"));
        let without = page("", &body("span"));
        assert_eq!(with.text, without.text);
        let lines = baselines(&without);
        assert!(lines.len() > 2);
        let tops: Vec<Unit> = with.rules.iter().map(|rule| rule.y as Unit - 4).collect();
        assert_eq!(tops, lines);
        // Not under the space that ends a line: each rule ends with the last
        // letter of its line.
        let mut shaper = shaper();
        for (rule, &baseline) in with.rules.iter().zip(&lines) {
            let (run, last) = with
                .text
                .iter()
                .flat_map(|run| run.glyphs.iter().map(move |glyph| (run, glyph)))
                .rfind(|(_, glyph)| glyph.y / PIXEL == baseline)
                .unwrap();
            let face = shaper.load(run.face);
            let units = shaper.metrics(face).units_per_em;
            let end = last.x + shaper.advance(face, last.id) * run.size / units;
            assert!(rule.x + rule.width <= left(end) + 1, "{rule:?}");
        }
    }

    #[test]
    fn a_line_goes_under_the_stretched_spaces_of_a_justified_line() {
        let mut settings = Settings::for_tests();
        settings.justify = true;
        let section = Section::from_html("", &format!("<p><u>{WORDS}</u></p>"));
        let main = MainStyle::of(&section.blocks);
        let mut layout = Layout::new(section, main, settings);
        let page = all_pages(&mut layout, &mut shaper()).swap_remove(0);
        let lines = baselines(&page).len();
        assert_eq!(page.rules.len(), lines);
        for rule in &page.rules[..lines - 1] {
            assert_eq!(rule.x, 56);
            // To the edge, where a comma or hyphen can hang a little.
            assert!(rule.x + rule.width >= 1016, "{rule:?}");
        }
    }

    #[test]
    fn the_indent_and_the_punctuation_of_another_run_have_no_line() {
        let body = "<p>One.</p><p style='text-indent: 2em'><u>two</u>.</p>";
        let page = page("p { text-indent: 1em }", body);
        let glyphs = glyphs(&page);
        let [(start, end)] = edges(&page)[..] else {
            panic!("{:?}", page.rules);
        };
        assert_eq!(start, left(glyphs[4].x));
        assert!(start > 56 && end <= left(glyphs[7].x) + 1);
    }

    #[test]
    fn no_text_of_a_link_has_a_line() {
        let css = "a, .line { text-decoration: underline }";
        for body in [
            "<p><a href='#x'>here</a></p>",
            "<p><a href='https://example.org'>here</a></p>",
            "<p><a href='#x' style='text-decoration: underline'>here</a></p>",
            // Converters put the line on an element inside, or around.
            "<p><a href='#x'><span class='line'>here</span></a></p>",
            "<p><span class='line'><a href='#x'>here</a></span></p>",
            "<div class='line'><p><a href='#x'><u><s>here</s></u></a></p></div>",
        ] {
            assert_eq!(page(css, body).rules, [], "{body}");
        }
        // The text around a link keeps its line, and so does an anchor.
        let around = page(css, "<p><u>see <a href='#x'>here</a> now</u></p>");
        let glyphs = glyphs(&around);
        let [first, second] = edges(&around)[..] else {
            panic!("{:?}", around.rules);
        };
        // Up to the link, and from the space after it.
        assert!(first.1 <= left(glyphs[3].x) + 1, "{first:?}");
        assert!(second.0 > left(glyphs[6].x) && second.0 < left(glyphs[7].x));
        assert_eq!(page(css, "<p><a id='x'>here</a></p>").rules.len(), 1);
    }

    #[test]
    fn a_line_through_text_is_above_the_baseline() {
        let page = page(
            "",
            "<p><s>one</s> <del>two</del> <u><strike>six</strike></u></p>",
        );
        let baseline = baselines(&page)[0] as u16;
        let above: Vec<bool> = page.rules.iter().map(|rule| rule.y < baseline).collect();
        assert_eq!(above, [true, true, false, true]);
    }

    /// The rows below the baseline and the height of the underline of a word.
    fn underline(families: Vec<Family>, css: &str, names: &[String], text: &str) -> (i32, u16) {
        let body = format!("<p><u>{text}</u></p>");
        let section = Section::from_html_of_book(names, css, &body);
        let main = MainStyle::of(&section.blocks);
        let mut layout = Layout::new(section, main, Settings::for_tests());
        let page = all_pages(&mut layout, &mut Shaper::new(families, "en")).swap_remove(0);
        assert_eq!(page.rules.len(), 1, "{:?}", page.rules);
        let rule = page.rules[0];
        (i32::from(rule.y) - baselines(&page)[0], rule.height)
    }

    /// The same as the font's `post` table gives it.
    fn expected(family: Family) -> (i32, u16) {
        let mut shaper = Shaper::new(vec![family], "en");
        let face = shaper.load(Face {
            family: 0,
            italic: false,
            weight: 400,
            optical_size: 11,
            small_caps: false,
        });
        let metrics = shaper.metrics(face);
        let pixels =
            |length: i32| (length as f32 * 40.0 / metrics.units_per_em as f32).round() as i32;
        let stroke = metrics.underline;
        (
            -pixels(stroke.position),
            pixels(stroke.thickness).max(1) as u16,
        )
    }

    #[test]
    fn the_font_of_the_text_places_the_line() {
        let source_serif = || {
            let [upright, italic] = SOURCE_SERIF;
            Family::variable(upright, italic).unwrap()
        };
        // Source Serif has it closer to the baseline than the others.
        assert_ne!(expected(source_serif()), expected(literata()));
        assert_eq!(
            underline(vec![amaron()], "", &[], "one"),
            expected(amaron())
        );
        // A font of the book.
        let file = Some(SOURCE_SERIF[0].to_vec());
        let of_book = Family::of_book([file, None, None, None]).unwrap();
        let names = ["own".to_owned()];
        let css = "u { font-family: own }";
        assert_eq!(
            underline(vec![literata(), of_book], css, &names, "one"),
            expected(source_serif())
        );
        // Source Serif lacks this letter, so the word is in Literata.
        let fallback = vec![
            source_serif(),
            Family::variable(LITERATA[0], LITERATA[1]).unwrap(),
        ];
        assert_eq!(
            underline(fallback, "", &[], "\u{1f00}"),
            expected(literata())
        );
    }
}
