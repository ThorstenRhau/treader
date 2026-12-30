//! Applies CSS: works out the style of each element from the default sheet,
//! the book's sheets and inline styles.

mod declaration;

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::LazyLock;

use roxmltree::Node;
use simplecss::{
    AttributeOperator, DeclarationTokenizer, PseudoClass, Selector, SelectorToken,
    SelectorTokenizer, StyleSheet,
};

use crate::embedded;
use declaration::{Declaration, Measure};

/// The largest size of raised or lowered text, in that of the text beside it.
/// It is the one of `smaller`.
const RAISED_SIZE: f32 = 0.83;

/// A rule is passed over if its selector has more parts than this, such as the
/// two of `p + p`. simplecss calls itself for each part, and a full stack ends
/// the whole program.
const MOST_PARTS: usize = 64;

/// The computed style of an element.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub text: TextStyle,
    pub display: Display,
    pub align: Align,
    pub indent: Length,
    pub margin_top: Length,
    pub margin_right: Length,
    pub margin_bottom: Length,
    pub margin_left: Length,
    /// The left and the right margin are `auto`, which centres a box.
    pub auto_margins: [bool; 2],
    pub padding_top: Length,
    pub padding_right: Length,
    pub padding_bottom: Length,
    pub padding_left: Length,
    /// The size that the book asks for, which only pictures use.
    pub width: Option<Length>,
    pub height: Option<Length>,
    pub break_before: bool,
    pub break_after: bool,
    /// Line breaks and repeated spaces in the text are kept.
    pub pre: bool,
    pub transform: Transform,
    /// The lines under and through the text. They are not part of
    /// [`TextStyle`], so that they never split a word, which could move line
    /// breaks.
    pub decoration: Decoration,
    /// The text after it flows around it on the right.
    pub float_left: bool,
    /// See `Declaration::RaiseIfSmaller`.
    raise_if_smaller: bool,
    /// What stands before a list item.
    pub marks: Marks,
    /// Font size of the `html` element, which the unit rem refers to.
    root_size: f32,
}

/// The part of a style that can change within a paragraph.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    /// Font size as a multiple of the base size, which the reader chooses.
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub small_caps: bool,
    pub raise: Raise,
    /// The family of the book that `font-family` asks for, counted from 1, or 0
    /// for the user's font.
    pub font: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Block,
    /// A block that has a mark if it is a list item.
    ListItem,
    Inline,
    /// Inline, but with a width of its own.
    InlineBlock,
    None,
}

impl Display {
    pub fn is_block(self) -> bool {
        matches!(self, Self::Block | Self::ListItem)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
    Center,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raise {
    None,
    Super,
    Sub,
}

/// The lines that text has from `text-decoration`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Decoration {
    pub underline: bool,
    pub line_through: bool,
}

/// The case in which text is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transform {
    None,
    Upper,
    Lower,
}

/// The kind of bullet or number of list items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marks {
    None,
    Bullet,
    Decimal,
    Roman { upper: bool },
    Letters { upper: bool },
}

/// The sum of a length and a share of the page width.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Length {
    /// A multiple of the base font size, not of the element's own size.
    pub base: f32,
    pub percent: f32,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            text: TextStyle {
                size: 1.0,
                bold: false,
                italic: false,
                small_caps: false,
                raise: Raise::None,
                font: 0,
            },
            display: Display::Inline,
            align: Align::Left,
            indent: Length::default(),
            margin_top: Length::default(),
            margin_right: Length::default(),
            margin_bottom: Length::default(),
            margin_left: Length::default(),
            auto_margins: [false; 2],
            padding_top: Length::default(),
            padding_right: Length::default(),
            padding_bottom: Length::default(),
            padding_left: Length::default(),
            width: None,
            height: None,
            break_before: false,
            break_after: false,
            pre: false,
            transform: Transform::None,
            decoration: Decoration::default(),
            float_left: false,
            raise_if_smaller: false,
            marks: Marks::Bullet,
            root_size: 1.0,
        }
    }
}

impl Style {
    /// The style of a child element that no rule matches.
    fn inherited(&self) -> Self {
        Style {
            text: self.text,
            align: self.align,
            indent: self.indent,
            pre: self.pre,
            transform: self.transform,
            decoration: self.decoration,
            marks: self.marks,
            root_size: self.root_size,
            ..Style::default()
        }
    }

    fn apply(&mut self, declaration: Declaration, parent: &Style) {
        match declaration {
            Declaration::Display(display) => self.display = display,
            Declaration::Italic(italic) => self.text.italic = italic,
            Declaration::Bold(bold) => self.text.bold = bold,
            Declaration::SmallCaps(small_caps) => self.text.small_caps = small_caps,
            Declaration::FontSize(size) => {
                self.text.size = match size {
                    Measure::Em(n) => n * parent.text.size,
                    Measure::Percent(n) => n / 100.0 * parent.text.size,
                    Measure::Rem(n) => n * parent.root_size,
                    Measure::Absolute(n) => n,
                }
            }
            // The baseline is the parent's, which may itself be raised.
            Declaration::Raise(raise) => {
                self.text.raise = match raise {
                    Raise::None => parent.text.raise,
                    _ => raise,
                };
                self.raise_if_smaller = false;
            }
            Declaration::RaiseIfSmaller => {
                self.text.raise = parent.text.raise;
                self.raise_if_smaller = true;
            }
            Declaration::Align(align) => self.align = align,
            Declaration::Indent(indent) => self.indent = self.length(indent),
            Declaration::MarginTop(margin) => self.margin_top = self.length(margin),
            Declaration::MarginRight(margin) => {
                self.margin_right = margin.map_or_else(Length::default, |m| self.length(m));
                self.auto_margins[1] = margin.is_none();
            }
            Declaration::MarginBottom(margin) => self.margin_bottom = self.length(margin),
            Declaration::MarginLeft(margin) => {
                self.margin_left = margin.map_or_else(Length::default, |m| self.length(m));
                self.auto_margins[0] = margin.is_none();
            }
            Declaration::Width(width) => self.width = width.map(|width| self.length(width)),
            Declaration::Height(height) => self.height = height.map(|height| self.length(height)),
            Declaration::BreakBefore(value) => self.break_before = value,
            Declaration::BreakAfter(value) => self.break_after = value,
            Declaration::Pre(pre) => self.pre = pre,
            Declaration::Marks(marks) => self.marks = marks,
            Declaration::PaddingTop(padding) => self.padding_top = self.length(padding),
            Declaration::PaddingRight(padding) => self.padding_right = self.length(padding),
            Declaration::PaddingBottom(padding) => self.padding_bottom = self.length(padding),
            Declaration::PaddingLeft(padding) => self.padding_left = self.length(padding),
            Declaration::Transform(transform) => self.transform = transform,
            // As in CSS, the lines of the elements around it stay.
            Declaration::Decoration(own) => {
                self.decoration = Decoration {
                    underline: parent.decoration.underline || own.underline,
                    line_through: parent.decoration.line_through || own.line_through,
                }
            }
            Declaration::FloatLeft(value) => self.float_left = value,
            Declaration::Font(font) => self.text.font = font,
        }
    }

    fn length(&self, measure: Measure) -> Length {
        let base = match measure {
            Measure::Percent(percent) => return Length { base: 0.0, percent },
            Measure::Em(n) => n * self.text.size,
            Measure::Rem(n) => n * self.root_size,
            Measure::Absolute(n) => n,
        };
        Length { base, percent: 0.0 }
    }
}

/// The rules that apply to one spine file.
pub struct Cascade<'a> {
    rules: Rules<'a>,
    /// The names of the families that the book carries, in lower case.
    families: &'a [String],
}

/// Rules with an index, so that an element is only compared with rules that
/// name its class, id or element name.
struct Rules<'a> {
    /// Sorted by specificity, then by order in the book.
    all: Vec<Rule<'a>>,
    by_id: Index,
    by_class: Index,
    by_name: Index,
    others: Vec<usize>,
}

/// Places in `Rules::all`.
type Index = HashMap<String, Vec<usize>>;

struct Rule<'a> {
    selector: Selector<'a>,
    declarations: Vec<(Importance, Declaration)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Importance {
    Normal,
    Important,
}

static DEFAULT_RULES: LazyLock<Rules> =
    LazyLock::new(|| Rules::parse(&[include_str!("default.css")], &[]));

impl<'a> Cascade<'a> {
    /// Takes the text of the book's style sheets in document order, and the
    /// names of the families that the book carries.
    pub fn new(sheets: &'a [String], families: &'a [String]) -> Self {
        Cascade {
            rules: Rules::parse(sheets, families),
            families,
        }
    }

    /// Computes an element's style from its parent's.
    pub fn style(&self, element: Node, parent: &Style) -> Style {
        // Every rule overrides what comes from attributes, so those are first.
        let mut declarations = size_attributes(element);
        declarations.extend(
            DEFAULT_RULES
                .matching(element)
                .chain(self.rules.matching(element))
                .flat_map(|rule| rule.declarations.iter().copied()),
        );
        if let Some(inline) = element.attribute("style") {
            let inline = DeclarationTokenizer::from(inline);
            declarations.extend(parse_declarations(inline, self.families));
        }
        // The sort keeps the order of declarations that are equally important.
        declarations.sort_by_key(|(importance, _)| *importance);

        // Lengths in em refer to the font size, so that comes first.
        let (sizes, others): (Vec<_>, Vec<_>) = declarations
            .into_iter()
            .map(|(_, declaration)| declaration)
            .partition(|declaration| matches!(declaration, Declaration::FontSize(_)));
        let mut style = parent.inherited();
        for declaration in sizes {
            style.apply(declaration, parent);
        }
        if element.parent_element().is_none() {
            style.root_size = style.text.size;
        }
        for declaration in others {
            style.apply(declaration, parent);
        }
        if style.raise_if_smaller && style.text.size < parent.text.size {
            style.text.raise = Raise::Super;
        }
        // `vertical-align` moves only text within a line, and many books give
        // it to the cells of their tables.
        if style.display.is_block() {
            style.text.raise = parent.text.raise;
        } else if style.text.raise != Raise::None && parent.text.raise == Raise::None {
            style.text.size = style.text.size.min(RAISED_SIZE * parent.text.size);
        }
        style
    }
}

impl<'a> Rules<'a> {
    fn parse<T: AsRef<str>>(sheets: &'a [T], families: &[String]) -> Self {
        let mut all: Vec<Rule> = sheets
            .iter()
            .flat_map(|sheet| split_rules(sheet.as_ref()))
            .flat_map(|text| split_rules(media_rules(text)))
            .flat_map(|text| StyleSheet::parse(text).rules)
            .filter(|rule| !has_too_many_parts(&rule.selector))
            .map(|rule| Rule {
                selector: rule.selector,
                declarations: parse_declarations(rule.declarations, families),
            })
            .filter(|rule| !rule.declarations.is_empty())
            .collect();
        all.sort_by_key(|rule| rule.selector.specificity());

        let mut rules = Rules {
            all: Vec::new(),
            by_id: Index::new(),
            by_class: Index::new(),
            by_name: Index::new(),
            others: Vec::new(),
        };
        for (place, rule) in all.iter().enumerate() {
            rules.places_for(&rule.selector).push(place);
        }
        rules.all = all;
        rules
    }

    /// The list that a rule belongs to: by the id, class or name that its
    /// selector asks of the element itself, in that order.
    fn places_for(&mut self, selector: &Selector) -> &mut Vec<usize> {
        // simplecss shows the parts of a selector only as text, in which
        // classes and ids are attributes.
        let text = selector.to_string();
        let (mut id, mut class, mut name) = (None, None, None);
        for token in SelectorTokenizer::from(text.as_str()) {
            match token {
                Ok(SelectorToken::AttributeSelector("id", AttributeOperator::Matches(value))) => {
                    id = Some(value)
                }
                Ok(SelectorToken::AttributeSelector(
                    "class",
                    AttributeOperator::Contains(value),
                )) => class = Some(value),
                Ok(SelectorToken::TypeSelector(value)) => name = Some(value),
                // What came before describes another element. A quote in an
                // attribute value causes an error.
                Ok(
                    SelectorToken::DescendantCombinator
                    | SelectorToken::ChildCombinator
                    | SelectorToken::AdjacentCombinator,
                )
                | Err(_) => (id, class, name) = (None, None, None),
                Ok(_) => {}
            }
        }
        match (id, class, name) {
            (Some(id), _, _) => self.by_id.entry(id.to_owned()).or_default(),
            (_, Some(class), _) => self.by_class.entry(class.to_owned()).or_default(),
            (_, _, Some(name)) => self.by_name.entry(name.to_owned()).or_default(),
            _ => &mut self.others,
        }
    }

    /// The rules that match an element, in the order in which they apply.
    fn matching(&self, element: Node) -> impl Iterator<Item = &Rule<'a>> {
        let id = element.attribute("id").and_then(|id| self.by_id.get(id));
        let classes = element.attribute("class").unwrap_or_default().split(' ');
        let mut places: Vec<usize> = classes
            .filter_map(|class| self.by_class.get(class))
            .chain(id)
            .chain(self.by_name.get(element.tag_name().name()))
            .chain([&self.others])
            .flatten()
            .copied()
            .filter(|&place| matches(&self.all[place].selector, element))
            .collect();
        places.sort_unstable();
        // A class can be given twice.
        places.dedup();
        places.into_iter().map(|place| &self.all[place])
    }
}

/// Splits a style sheet after each rule or `@` block. The time simplecss takes
/// grows with the square of the text length, which is over a second for the
/// largest sheets in real books.
fn split_rules(sheet: &str) -> impl Iterator<Item = &str> {
    let (mut depth, mut in_comment, mut previous) = (0_usize, false, ' ');
    sheet.split_inclusive(move |c| {
        match (previous, c) {
            ('/', '*') => in_comment = true,
            ('*', '/') => in_comment = false,
            (_, '{') if !in_comment => depth += 1,
            (_, '}') if !in_comment => depth = depth.saturating_sub(1),
            _ => {}
        }
        previous = c;
        c == '}' && depth == 0 && !in_comment
    })
}

/// The rules inside a `@media` block that is for every reader, or else the
/// text as it is. The parser ignores the other `@media` blocks. Those for
/// `screen` are among them: in real books they only add margins to the body,
/// which would make pictures smaller and not the text.
fn media_rules(text: &str) -> &str {
    let Some((prelude, block)) = text.split_once('{') else {
        return text;
    };
    let prelude = prelude.rsplit("*/").next().unwrap_or_default();
    let query = prelude.rsplit_once("@media").map(|(_, query)| query.trim());
    match query {
        Some("all" | "not amzn-mobi") => block.strip_suffix('}').unwrap_or(block),
        _ => text,
    }
}

fn parse_declarations<'a>(
    declarations: impl IntoIterator<Item = simplecss::Declaration<'a>>,
    families: &[String],
) -> Vec<(Importance, Declaration)> {
    let mut out = Vec::new();
    for declaration in declarations {
        let importance = match declaration.important {
            true => Importance::Important,
            false => Importance::Normal,
        };
        let mut parsed = Vec::new();
        let name = declaration.name.to_ascii_lowercase();
        let value = declaration.value.to_ascii_lowercase();
        // A book without fonts of its own has no use for the property.
        if name == "font-family" && !families.is_empty() {
            parsed.extend(parse_font_family(&value, families));
        }
        Declaration::parse(&name, &value, &mut parsed);
        out.extend(parsed.into_iter().map(|parsed| (importance, parsed)));
    }
    out
}

/// The first family of the list that the book carries, or else the user's font,
/// also for a generic name such as `serif`. None for `inherit`.
fn parse_font_family(value: &str, families: &[String]) -> Option<Declaration> {
    if value.trim() == "inherit" {
        return None;
    }
    let mut wanted = embedded::names(value);
    let place = wanted.find_map(|wanted| families.iter().position(|name| name == wanted));
    Some(Declaration::Font(place.map_or(0, |place| place as u16 + 1)))
}

/// The `width` and `height` of an image, where a number alone is in px.
fn size_attributes(element: Node) -> Vec<(Importance, Declaration)> {
    let mut out = Vec::new();
    if element.tag_name().name() != "img" {
        return out;
    }
    for name in ["width", "height"] {
        if let Some(value) = element.attribute(name) {
            let mut value = value.trim().to_ascii_lowercase();
            if value.ends_with(|c: char| c.is_ascii_digit()) {
                value.push_str("px");
            }
            let mut parsed = Vec::new();
            Declaration::parse(name, &value, &mut parsed);
            out.extend(
                parsed
                    .into_iter()
                    .map(|parsed| (Importance::Normal, parsed)),
            );
        }
    }
    out
}

/// Whether a selector has more than [`MOST_PARTS`].
fn has_too_many_parts(selector: &Selector) -> bool {
    !selector.matches(&Counter(&Cell::new(MOST_PARTS - 1)))
}

/// Counts the parts of a selector, which simplecss does not show, and whose
/// text cannot always be read again. Every part matches this element, and each
/// one after the first asks for another element, until none are left.
struct Counter<'a>(&'a Cell<usize>);

impl Counter<'_> {
    fn next(&self) -> Option<Self> {
        self.0.set(self.0.get().checked_sub(1)?);
        Some(Counter(self.0))
    }
}

impl simplecss::Element for Counter<'_> {
    fn parent_element(&self) -> Option<Self> {
        self.next()
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        self.next()
    }

    fn has_local_name(&self, _: &str) -> bool {
        true
    }

    fn attribute_matches(&self, _: &str, _: AttributeOperator) -> bool {
        true
    }

    fn pseudo_class_matches(&self, _: PseudoClass) -> bool {
        true
    }
}

fn matches(selector: &Selector, node: Node) -> bool {
    let at_top = &Cell::new(false);
    selector.matches(&Element { node, at_top })
}

/// Lets simplecss match selectors against the XML tree.
struct Element<'a, 'input> {
    node: Node<'a, 'input>,
    /// A search for a parent has reached the outermost element, which ends the
    /// match. For each part, simplecss tries the nearest elements first, so what
    /// it would still try has fewer ancestors, all of which were tried. Without
    /// this it would try every combination of ancestors, which can take forever.
    at_top: &'a Cell<bool>,
}

impl simplecss::Element for Element<'_, '_> {
    fn parent_element(&self) -> Option<Self> {
        if self.at_top.get() {
            return None;
        }
        let parent = self.node.parent_element();
        self.at_top.set(parent.is_none());
        parent.map(|node| Element { node, ..*self })
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        let node = self.node.prev_sibling_element()?;
        Some(Element { node, ..*self })
    }

    fn has_local_name(&self, name: &str) -> bool {
        self.node.tag_name().name() == name
    }

    fn attribute_matches(&self, name: &str, operator: AttributeOperator) -> bool {
        self.node
            .attribute(name)
            .is_some_and(|value| operator.matches(value))
    }

    fn pseudo_class_matches(&self, class: PseudoClass) -> bool {
        match class {
            PseudoClass::FirstChild => self.node.prev_sibling_element().is_none(),
            PseudoClass::Link => self.node.has_attribute("href"),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use roxmltree::Document;

    /// The style of the element with id "x", given a style sheet and a body.
    fn style(css: &str, body: &str) -> Style {
        style_with(&[css], body)
    }

    fn style_with(sheets: &[&str], body: &str) -> Style {
        style_of_book(&[], sheets, body)
    }

    /// The same in a book that carries the families with these names.
    fn style_of_book(families: &[String], sheets: &[&str], body: &str) -> Style {
        let text = format!("<html><body>{body}</body></html>");
        let document = Document::parse(&text).unwrap();
        let sheets: Vec<String> = sheets.iter().map(|sheet| sheet.to_string()).collect();
        let cascade = Cascade::new(&sheets, families);
        let target = document
            .descendants()
            .find(|node| node.attribute("id") == Some("x"))
            .unwrap();
        let mut path: Vec<Node> = target.ancestors().filter(Node::is_element).collect();
        path.reverse();
        path.iter().fold(Style::default(), |parent, element| {
            cascade.style(*element, &parent)
        })
    }

    fn base(base: f32) -> Length {
        Length { base, percent: 0.0 }
    }

    #[test]
    fn elements_have_their_usual_meaning() {
        let heading = style("", "<h2 id='x'/>");
        assert_eq!(heading.display, Display::Block);
        assert!(heading.text.bold);
        assert_eq!(heading.text.size, 1.5);
        assert!(style("", "<em id='x'/>").text.italic);
        assert_eq!(style("", "<sup id='x'/>").text.raise, Raise::Super);
        assert_eq!(style("", "<span id='x'/>").display, Display::Inline);
        assert_eq!(style("", "<p id='x' hidden=''/>").display, Display::None);
        assert_eq!(style("", "<p id='x' align='right'/>").align, Align::Right);
        assert!(style("", "<pre id='x'/>").pre);
    }

    #[test]
    fn reads_lines_under_and_through_text() {
        let lines = |css: &str, body: &str| {
            let decoration = style(css, body).decoration;
            (decoration.underline, decoration.line_through)
        };
        let under = (true, false);
        let through = (false, true);
        let none = (false, false);
        assert_eq!(lines("", "<u id='x'/>"), under);
        assert_eq!(lines("", "<ins id='x'/>"), under);
        for name in ["s", "strike", "del"] {
            assert_eq!(lines("", &format!("<{name} id='x'/>")), through);
        }
        let class = ".c { text-decoration: underline dotted red }";
        assert_eq!(lines(class, "<span class='c' id='x'/>"), under);
        let longhand = ".c { text-decoration-line: underline line-through }";
        assert_eq!(lines(longhand, "<p class='c' id='x'/>"), (true, true));
        assert_eq!(lines("", "<u><i><b id='x'/></i></u>"), under);
        let off = "i, u { text-decoration: none }";
        assert_eq!(lines(off, "<u id='x'/>"), none);
        assert_eq!(
            lines("i { text-decoration: none }", "<u><i id='x'/></u>"),
            under
        );
        assert_eq!(
            lines("s { text-decoration: none }", "<u><s id='x'/></u>"),
            under
        );
        // Words that name no line leave the usual one.
        assert_eq!(
            lines("u { text-decoration: inherit }", "<u id='x'/>"),
            under
        );
        assert_eq!(
            lines("u { text-decoration: overline }", "<u id='x'/>"),
            none
        );
    }

    #[test]
    fn a_rule_with_too_many_parts_is_passed_over() {
        // 64 elements before the one whose style is asked for.
        let (start, last) = (r#"<span title="'">"#, r#"<span title="'" id="x"/>"#);
        let nested = start.repeat(64) + last + &"</span>".repeat(64);
        let siblings = format!("{start}</span>").repeat(64) + last;
        for (joint, body) in [(" ", &nested), (">", &nested), ("+", &siblings)] {
            // The text of a selector with such a quote cannot be read again.
            for part in ["span", "*", r#"[title="'"]"#] {
                let look = |count| {
                    let selector = vec![part; count].join(joint);
                    let next = "span { font-weight: bold }";
                    let css = format!("{selector} {{ font-style: italic }} {next}");
                    let text = style(&css, body).text;
                    (text.italic, text.bold)
                };
                assert_eq!(look(64), (true, true), "{part}{joint}");
                assert_eq!(look(65), (false, true), "{part}{joint}");
            }
        }
    }

    /// Lets simplecss match without `Element::at_top`.
    struct Plain<'a, 'input>(Node<'a, 'input>);

    impl Plain<'_, '_> {
        fn ask(&self, question: impl Fn(&Element) -> bool) -> bool {
            let at_top = &Cell::new(false);
            question(&Element {
                node: self.0,
                at_top,
            })
        }
    }

    impl simplecss::Element for Plain<'_, '_> {
        fn parent_element(&self) -> Option<Self> {
            self.0.parent_element().map(Plain)
        }

        fn prev_sibling_element(&self) -> Option<Self> {
            self.0.prev_sibling_element().map(Plain)
        }

        fn has_local_name(&self, name: &str) -> bool {
            self.ask(|element| element.has_local_name(name))
        }

        fn attribute_matches(&self, name: &str, operator: AttributeOperator) -> bool {
            self.ask(|element| element.attribute_matches(name, operator))
        }

        fn pseudo_class_matches(&self, class: PseudoClass) -> bool {
            self.ask(|element| element.pseudo_class_matches(class))
        }
    }

    /// An element that allows only so many steps to other elements.
    struct Limited<'a, 'input>(Element<'a, 'input>, &'a Cell<usize>);

    impl Limited<'_, '_> {
        fn step(&self) {
            let left = self.1.get().checked_sub(1);
            self.1.set(left.expect("too many steps"));
        }
    }

    impl simplecss::Element for Limited<'_, '_> {
        fn parent_element(&self) -> Option<Self> {
            self.step();
            Some(Limited(self.0.parent_element()?, self.1))
        }

        fn prev_sibling_element(&self) -> Option<Self> {
            self.step();
            Some(Limited(self.0.prev_sibling_element()?, self.1))
        }

        fn has_local_name(&self, name: &str) -> bool {
            self.0.has_local_name(name)
        }

        fn attribute_matches(&self, name: &str, operator: AttributeOperator) -> bool {
            self.0.attribute_matches(name, operator)
        }

        fn pseudo_class_matches(&self, class: PseudoClass) -> bool {
            self.0.pseudo_class_matches(class)
        }
    }

    #[test]
    fn matching_takes_few_steps_in_deep_files() {
        // Each of the 256 nested elements has another one before it.
        let text = "<div><div/>".repeat(255) + "<div/>" + &"</div>".repeat(255);
        let document = Document::parse(&text).unwrap();
        let mut elements = document.descendants().filter(Node::is_element);
        let node = elements.rfind(|node| node.ancestors().count() == 257);
        let node = node.unwrap();
        for joints in [
            &[" "][..],
            &[" > "],
            &[" + "],
            &[" > ", " "],
            &[" + ", " "],
            &[" + ", " > ", " "],
            &[" ", " ", " > ", " + ", " > "],
        ] {
            for parts in [5, 8, 16, 64] {
                for first in ["p", "div"] {
                    // At each level it can try the parts up to the next space.
                    let steps = &Cell::new(parts + 256 * joints.len());
                    let joints = joints.iter().cycle().take(parts - 1);
                    let rest: String = joints.map(|joint| format!("{joint}div")).collect();
                    let text = format!("{first}{rest}");
                    let selector = Selector::parse(&text).unwrap();
                    let at_top = &Cell::new(false);
                    let element = Limited(Element { node, at_top }, steps);
                    // Only one element stands before another.
                    let found = first == "div" && !text.contains("+ div + ");
                    assert_eq!(selector.matches(&element), found, "{text}");
                }
            }
        }
    }

    #[test]
    fn matching_agrees_with_simplecss_alone() {
        const PARTS: [&str; 24] = [
            "a",
            "b",
            "c",
            "a",
            "b",
            "c",
            "*",
            ".k",
            ".l",
            "a.k",
            "b.l",
            ".k.l",
            "#i",
            "[title]",
            "[title='t-u']",
            "[title~='v']",
            "[title|='t']",
            "[title=\"'\"]",
            "a:first-child",
            ":first-child",
            ":link",
            "b:hover",
            ":lang(en)",
            "c[class='k l']",
        ];
        const ATTRIBUTES: [&str; 9] = [
            "",
            "",
            "class='k'",
            "class='l'",
            "class='k l'",
            "id='i' class='k'",
            "title='t-u'",
            "title='t v' href=''",
            "title=\"'\" lang='en'",
        ];

        /// Elements in each other, up to `depth` levels.
        fn tree(depth: usize, random: &mut impl FnMut(usize) -> usize) -> String {
            let name = ["a", "b", "c"][random(3)];
            let attributes = ATTRIBUTES[random(ATTRIBUTES.len())];
            let count = if depth > 1 { 1 + random(3) } else { 0 };
            let inside: String = (0..count).map(|_| tree(depth - 1, random)).collect();
            format!("<{name} {attributes}>{inside}</{name}>")
        }

        // Xorshift, which gives the same numbers in each run.
        let mut state = 1_u32;
        let mut random = |below: usize| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as usize % below
        };
        // How many elements match selectors of each number of parts.
        let mut found = [0; 7];
        for _ in 0..400 {
            let depth = 2 + random(6);
            let text = tree(depth, &mut random);
            let document = Document::parse(&text).unwrap();
            for _ in 0..40 {
                let parts = 1 + random(6);
                let mut text = PARTS[random(PARTS.len())].to_owned();
                for _ in 1..parts {
                    text += [" ", " ", " > ", " + "][random(4)];
                    // The first ones are more likely to match.
                    let kinds = [7, 7, PARTS.len()][random(3)];
                    text += PARTS[random(kinds)];
                }
                let selector = Selector::parse(&text).unwrap();
                for node in document.descendants().filter(Node::is_element) {
                    let expected = selector.matches(&Plain(node));
                    let agrees = matches(&selector, node) == expected;
                    assert!(agrees, "{text} in {}", document.input_text());
                    found[parts] += usize::from(expected);
                }
            }
        }
        assert!(found[1..].iter().all(|&found| found > 100), "{found:?}");
    }

    #[test]
    fn font_family_takes_the_first_name_that_the_book_has() {
        let families = ["one".to_owned(), "two words".to_owned()];
        let font = |css: &str, body: &str| {
            let sheet = format!("div {{ font-family: one }} {css}");
            let body = format!("<div>{body}</div>");
            style_of_book(&families, &[&sheet], &body).text.font
        };
        let span = "<span id='x'/>";
        assert_eq!(font("", span), 1);
        let cases = [
            ("'Two Words'", 2),
            ("Gone, \"TWO WORDS\", One", 2),
            ("ONE !important", 1),
            ("inherit", 1),
            // A generic name and one that the book lacks mean the user's font.
            ("serif", 0),
            ("monospace", 0),
            ("'Times New Roman', serif", 0),
        ];
        for (value, expected) in cases {
            let css = format!("span {{ font-family: {value} }}");
            assert_eq!(font(&css, span), expected, "{value}");
        }
        let inline = "<span id='x' style='font-family: \"two words\"'/>";
        assert_eq!(font("", inline), 2);
        // Without fonts in the book, the property is not read.
        assert_eq!(style("p { font-family: one }", "<p id='x'/>").text.font, 0);
    }

    #[test]
    fn matches_the_supported_selectors() {
        let body = "<div class='a b'><p/><p id='x' title='t'><a/></p></div>";
        let matching = [
            "p",
            ".b p",
            "div > p",
            "#x",
            "[title]",
            "p[title='t']",
            "p + p",
            "*",
        ];
        for selector in matching {
            let css = format!("{selector} {{ font-style: italic }}");
            assert!(style(&css, body).text.italic, "{selector}");
        }
        for selector in [
            "a",
            ".c p",
            "body > p",
            "p:first-child",
            "p:link",
            "p:hover",
        ] {
            let css = format!("{selector} {{ font-style: italic }}");
            assert!(!style(&css, body).text.italic, "{selector}");
        }
    }

    #[test]
    fn finds_rules_by_any_part_of_the_last_element() {
        let body = "<div class='a  b' id='x' title=\"it's\"/>";
        let matching = [
            ".a.b",
            "div.b",
            "body .a",
            "#x.a",
            "[class='a  b']",
            "[title=\"it's\"]",
            "body > div[id]",
        ];
        for selector in matching {
            let css = format!("{selector} {{ font-style: italic }}");
            assert!(style(&css, body).text.italic, "{selector}");
        }
    }

    #[test]
    fn the_book_overrides_the_default_sheet() {
        assert!(!style("* { font-weight: normal }", "<h1 id='x'/>").text.bold);
    }

    #[test]
    fn cells_and_rows_can_have_an_align_attribute() {
        let cases = [
            ("<td id='x' align='center'/>", Align::Center),
            ("<td id='x' align='right'/>", Align::Right),
            ("<th id='x' align='right'/>", Align::Right),
            ("<tr id='x' align='center'/>", Align::Center),
            ("<tr align='right'><td id='x'/></tr>", Align::Right),
            (
                "<tr align='right'><td id='x' align='left'/></tr>",
                Align::Left,
            ),
            (
                "<div align='right'><tr align='left'><td id='x'/></tr></div>",
                Align::Left,
            ),
            // The text of a head cell is centred without one of its own.
            ("<th id='x'/>", Align::Center),
            ("<tr align='left'><th id='x'/></tr>", Align::Center),
            ("<th id='x' align='left'/>", Align::Left),
        ];
        for (body, expected) in cases {
            assert_eq!(style("", body).align, expected, "{body}");
        }
        // The book's own rule wins.
        for body in ["<td id='x' align='right'/>", "<th id='x' align='left'/>"] {
            let css = "td, th { text-align: justify }";
            assert_eq!(style(css, body).align, Align::Justify, "{body}");
        }
    }

    #[test]
    fn the_later_name_of_a_page_break_wins() {
        let css = "p { page-break-before: always; break-before: auto;
            break-after: auto; page-break-after: always }";
        let style = style(css, "<p id='x'/>");
        assert!(!style.break_before && style.break_after);
    }

    #[test]
    fn higher_specificity_wins() {
        let css = "#x { text-align: right } .c { text-align: center } p { text-align: left }";
        assert_eq!(style(css, "<p id='x' class='c'/>").align, Align::Right);
        assert_eq!(
            style(css, "<p class='c'><b id='x'/></p>").align,
            Align::Right
        );
    }

    #[test]
    fn the_later_rule_wins_across_sheets() {
        let sheets = [".a { text-align: center }", ".b { text-align: right }"];
        let body = "<p id='x' class='b a'/>";
        assert_eq!(style_with(&sheets, body).align, Align::Right);
    }

    #[test]
    fn inline_styles_win_except_over_important() {
        let body = "<p id='x' style='text-align: right; text-indent: 1em'/>";
        let css = "#x { text-align: center; text-indent: 2em !important }";
        let style = style(css, body);
        assert_eq!(style.align, Align::Right);
        assert_eq!(style.indent, base(2.0));
    }

    #[test]
    fn declarations_may_be_in_upper_case() {
        let body = "<p id='x' style='Font-Weight: bold'/>";
        let style = style("p { text-align: CENTER; Text-Indent: 2EM }", body);
        assert_eq!(style.align, Align::Center);
        assert_eq!(style.indent, base(2.0));
        assert!(style.text.bold);
    }

    #[test]
    fn skips_media_blocks() {
        let css = "@media amzn-kf8 { p { text-align: right } p { text-align: center } }
            p { text-indent: 1em }";
        let style = style(css, "<p id='x'/>");
        assert_eq!(style.align, Align::Left);
        assert_eq!(style.indent, base(1.0));
    }

    #[test]
    fn applies_the_rules_in_media_blocks_for_every_reader() {
        for query in ["all", "not amzn-mobi"] {
            let css = format!(
                "@import 'x'; /* }} */ @media {query} {{ p {{ text-align: center }}
                    p {{ text-indent: 1em }} }} p {{ margin-top: 2em }}"
            );
            let style = style(&css, "<p id='x'/>");
            assert_eq!(style.align, Align::Center, "{query}");
            assert_eq!(style.indent, base(1.0), "{query}");
            assert_eq!(style.margin_top, base(2.0), "{query}");
        }
        for query in ["screen", "print", "amzn-mobi", "all and (min-width: 1px)"] {
            let css = format!("@media {query} {{ p {{ text-align: center }} }}");
            assert_eq!(style(&css, "<p id='x'/>").align, Align::Left, "{query}");
        }
    }

    #[test]
    fn finds_rules_around_comments_and_stray_braces() {
        let css = "/* } a { b { */ i { color: red } /* p { text-align: right } */
            p { text-align: center } } p { text-indent: 1em }";
        let style = style(css, "<p id='x'/>");
        assert_eq!(style.align, Align::Center);
        assert_eq!(style.indent, base(1.0));
    }

    #[test]
    fn inherits_text_properties_but_not_margins() {
        let css = "div { font-style: italic; font-variant: small-caps; font-weight: bold;
            text-align: center; text-indent: 1em; white-space: pre;
            margin: 3em; page-break-before: always; page-break-after: always;
            float: left }";
        let style = style(css, "<div><span id='x'/></div>");
        assert!(style.text.italic && style.text.small_caps && style.text.bold && style.pre);
        assert_eq!(style.align, Align::Center);
        assert_eq!(style.indent, base(1.0));
        assert_eq!(style.margin_left, base(0.0));
        assert!(!style.break_before && !style.break_after && !style.float_left);
    }

    #[test]
    fn font_sizes_are_relative_to_the_parent() {
        let css = "div { font-size: 2em } p { font-size: 50% } b { font-size: 1.5rem }
            i { font-size: 8px } html { font-size: 1.2em }";
        let size = |body| style(css, body).text.size;
        assert_eq!(size("<div id='x'/>"), 2.4);
        assert_eq!(size("<div><p id='x'/></div>"), 1.2);
        assert_eq!(size("<div><b id='x'/></div>"), 1.5 * 1.2);
        assert_eq!(size("<div><i id='x'/></div>"), 0.5);
    }

    #[test]
    fn lengths_use_the_elements_own_font_size() {
        let css = "p { margin: 1em 5% 12pt 2rem; text-indent: 1em; font-size: 2em }";
        let style = style(css, "<p id='x'/>");
        assert_eq!(style.margin_top, base(2.0));
        assert_eq!(style.margin_right.percent, 5.0);
        assert_eq!(style.margin_bottom, base(1.0));
        assert_eq!(style.margin_left, base(2.0));
        assert_eq!(style.indent, base(2.0));
    }

    #[test]
    fn elements_can_have_a_width_and_a_height() {
        let style = |css, body| {
            let style = style(css, body);
            (style.width, style.height)
        };
        let percent = |percent| Some(Length { base: 0.0, percent });
        let px = |n: f32| Some(base(n / 16.0));
        let css = "img { width: 40%; height: 2em; font-size: 50% }";
        assert_eq!(
            style(css, "<img id='x'/>"),
            (percent(40.0), Some(base(1.0)))
        );
        // Attributes count only where no CSS says otherwise.
        let image = "<img id='x' width='300' height=' 50% '/>";
        assert_eq!(style("", image), (px(300.0), percent(50.0)));
        assert_eq!(style("* { width: auto }", image), (None, percent(50.0)));
        assert_eq!(style("img { height: 8px }", image), (px(300.0), px(8.0)));
        // Other elements do not have these attributes, and nothing inherits.
        assert_eq!(style("", "<td id='x' width='30'/>"), (None, None));
        let css = "div { width: 10px }";
        assert_eq!(style(css, "<div><img id='x'/></div>"), (None, None));
    }

    #[test]
    fn list_items_have_the_marks_of_their_list() {
        let marks = |css, body| style(css, body).marks;
        assert_eq!(marks("", "<ul><li id='x'/></ul>"), Marks::Bullet);
        assert_eq!(marks("", "<ol><li id='x'/></ol>"), Marks::Decimal);
        let nested = "<ol><li><ul><li id='x'/></ul></li></ol>";
        assert_eq!(marks("", nested), Marks::Bullet);
        let types = [
            ("1", Marks::Decimal),
            ("a", Marks::Letters { upper: false }),
            ("A", Marks::Letters { upper: true }),
            ("i", Marks::Roman { upper: false }),
            ("I", Marks::Roman { upper: true }),
        ];
        for (kind, expected) in types {
            let body = format!("<ol type='{kind}'><li id='x'/></ol>");
            assert_eq!(style("", &body).marks, expected, "{kind}");
        }
        let body = "<ol type='a'><li id='x'/></ol>";
        assert_eq!(marks("ol { list-style: none }", body), Marks::None);
    }

    #[test]
    fn padding_is_not_inherited_but_text_transform_is() {
        let css = "div { padding: 1em; text-transform: uppercase; font-size: 2em }";
        let outer = style(css, "<div id='x'/>");
        assert_eq!(outer.padding_top, base(2.0));
        assert_eq!(outer.padding_left, base(2.0));
        let inner = style(css, "<div><span id='x'/></div>");
        assert_eq!(inner.padding_top, base(0.0));
        assert_eq!(inner.transform, Transform::Upper);
    }

    #[test]
    fn lists_are_inset_by_padding() {
        let list = style("", "<ul id='x'/>");
        assert_eq!(
            (list.margin_left, list.padding_left),
            (base(0.0), base(2.5))
        );
    }

    #[test]
    fn raised_text_is_smaller_than_the_text_beside_it() {
        let css = "a { vertical-align: super } .same { font-size: 100% }
            .low { vertical-align: -0.3em; font-size: 1em } .tiny { font-size: 50% }";
        let size = |body| style(css, body).text.size;
        assert_eq!(size("<p><sup class='same' id='x'/></p>"), 0.83);
        assert_eq!(size("<p><a id='x'/></p>"), 0.83);
        assert_eq!(size("<p><span class='low' id='x'/></p>"), 0.83);
        assert_eq!(size("<p><sup class='tiny' id='x'/></p>"), 0.5);
        // It does not get smaller again in raised text.
        assert_eq!(size("<p><sup><a id='x'/></sup></p>"), 0.83);
        assert_eq!(size("<p><sup><b class='same' id='x'/></sup></p>"), 0.83);
        // Nor when the text around it is small.
        assert_eq!(size("<div class='tiny'><a id='x'/></div>"), 0.415);
    }

    #[test]
    fn only_text_within_a_line_is_raised() {
        // Books align the cells of their tables to the top.
        let css = "td, tr, div { vertical-align: top; font-size: 1em }";
        let cell = "<table><tr><td id='x'/></tr></table>";
        assert_eq!(style(css, cell).text.raise, Raise::None);
        let within = "<table><tr><td><span id='x'/></td></tr></table>";
        assert_eq!(style(css, within).text.raise, Raise::None);
        assert_eq!(style(css, within).text.size, 1.0);
    }

    #[test]
    fn text_at_the_top_is_raised_only_if_it_is_smaller() {
        // A browser does not move text of the same size.
        let raise = |css| style(css, "<p><span id='x'/></p>").text.raise;
        assert_eq!(raise("span { vertical-align: top }"), Raise::None);
        let small = "span { vertical-align: text-top; font-size: 0.7em }";
        assert_eq!(raise(small), Raise::Super);
        let reset = "span { vertical-align: top; font-size: 0.7em }
            p span { vertical-align: baseline }";
        assert_eq!(raise(reset), Raise::None);
        // Within a superscript it stays raised, and a later value counts.
        let link = style("a { vertical-align: top }", "<sup><a id='x'/></sup>");
        assert_eq!(link.text.raise, Raise::Super);
        let lowered = "span { vertical-align: top; font-size: 0.7em }
            p span { vertical-align: sub }";
        assert_eq!(raise(lowered), Raise::Sub);
    }

    #[test]
    fn text_in_a_superscript_stays_raised() {
        let css = "a { vertical-align: baseline }";
        let link = style(css, "<sup><a id='x'/></sup>");
        assert_eq!(link.text.raise, Raise::Super);
        let reset = style("sup { vertical-align: baseline }", "<sup id='x'/>");
        assert_eq!(reset.text.raise, Raise::None);
    }
}
