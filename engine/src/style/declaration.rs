//! Parses the CSS declarations that the engine uses. Everything else,
//! including a value it does not know, is ignored.

use super::{Align, Decoration, Display, Marks, Raise, Transform};

/// One property with its value, before it is applied to an element.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Declaration {
    Display(Display),
    Italic(bool),
    Bold(bool),
    SmallCaps(bool),
    FontSize(Measure),
    Raise(Raise),
    /// `vertical-align: top`, which raises text that is smaller than what is
    /// around it.
    RaiseIfSmaller,
    Align(Align),
    Indent(Measure),
    MarginTop(Measure),
    /// For the side margins and the sizes, None is `auto`.
    MarginRight(Option<Measure>),
    MarginBottom(Measure),
    MarginLeft(Option<Measure>),
    Width(Option<Measure>),
    Height(Option<Measure>),
    BreakBefore(bool),
    BreakAfter(bool),
    Pre(bool),
    Marks(Marks),
    PaddingTop(Measure),
    PaddingRight(Measure),
    PaddingBottom(Measure),
    PaddingLeft(Measure),
    Transform(Transform),
    /// The element's own lines, without those of the elements around it.
    Decoration(Decoration),
    FloatLeft(bool),
    /// `font-family`, as in [`TextStyle::font`](super::TextStyle::font). It is
    /// parsed beside the others, because it needs the families of the book.
    Font(u16),
}

/// A CSS length as written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Measure {
    Em(f32),
    Rem(f32),
    Percent(f32),
    /// An absolute length as a multiple of CSS's normal font size, which is
    /// 16 px or 12 pt.
    Absolute(f32),
}

impl Declaration {
    /// Adds the declarations that one `name: value` pair stands for.
    pub fn parse(name: &str, value: &str, out: &mut Vec<Self>) {
        if name == "margin" {
            if let Some([top, right, bottom, left]) = four_sides(value, parse_extent) {
                out.extend([
                    Self::MarginTop(top.unwrap_or(NONE)),
                    Self::MarginRight(right),
                    Self::MarginBottom(bottom.unwrap_or(NONE)),
                    Self::MarginLeft(left),
                ]);
            }
            return;
        }
        if name == "padding" {
            if let Some([top, right, bottom, left]) = four_sides(value, parse_measure) {
                out.extend([
                    Self::PaddingTop(top),
                    Self::PaddingRight(right),
                    Self::PaddingBottom(bottom),
                    Self::PaddingLeft(left),
                ]);
            }
            return;
        }
        let declaration = match name {
            "display" => parse_display(value).map(Self::Display),
            "font-style" => match value {
                "italic" | "oblique" => Some(Self::Italic(true)),
                "normal" => Some(Self::Italic(false)),
                _ => None,
            },
            "font-weight" => parse_bold(value).map(Self::Bold),
            "font-variant" => match value {
                "small-caps" => Some(Self::SmallCaps(true)),
                "normal" => Some(Self::SmallCaps(false)),
                _ => None,
            },
            "font-size" => parse_font_size(value).map(Self::FontSize),
            "vertical-align" => match value {
                "super" => Some(Self::Raise(Raise::Super)),
                "top" | "text-top" => Some(Self::RaiseIfSmaller),
                "sub" => Some(Self::Raise(Raise::Sub)),
                "baseline" => Some(Self::Raise(Raise::None)),
                _ => parse_raise(value).map(Self::Raise),
            },
            "text-align" => match value {
                "left" | "start" => Some(Self::Align(Align::Left)),
                "right" | "end" => Some(Self::Align(Align::Right)),
                "center" => Some(Self::Align(Align::Center)),
                "justify" => Some(Self::Align(Align::Justify)),
                _ => None,
            },
            "text-indent" => parse_measure(value).map(Self::Indent),
            "margin-top" => parse_margin_end(value).map(Self::MarginTop),
            "margin-right" => parse_extent(value).map(Self::MarginRight),
            "margin-bottom" => parse_margin_end(value).map(Self::MarginBottom),
            "margin-left" => parse_extent(value).map(Self::MarginLeft),
            "padding-top" => parse_measure(value).map(Self::PaddingTop),
            "padding-right" => parse_measure(value).map(Self::PaddingRight),
            "padding-bottom" => parse_measure(value).map(Self::PaddingBottom),
            "padding-left" => parse_measure(value).map(Self::PaddingLeft),
            // `capitalize` is left out.
            "text-transform" => match value {
                "uppercase" => Some(Self::Transform(Transform::Upper)),
                "lowercase" => Some(Self::Transform(Transform::Lower)),
                "none" => Some(Self::Transform(Transform::None)),
                _ => None,
            },
            // The shorthand can also give a colour, a style and a thickness.
            "text-decoration" | "text-decoration-line" => {
                parse_decoration(value).map(Self::Decoration)
            }
            "float" => match value {
                "left" => Some(Self::FloatLeft(true)),
                "right" | "none" => Some(Self::FloatLeft(false)),
                _ => None,
            },
            "width" => parse_extent(value).map(Self::Width),
            "height" => parse_extent(value).map(Self::Height),
            "page-break-before" | "break-before" => parse_break(value).map(Self::BreakBefore),
            "page-break-after" | "break-after" => parse_break(value).map(Self::BreakAfter),
            "white-space" => match value {
                "pre" | "pre-wrap" => Some(Self::Pre(true)),
                "normal" | "nowrap" | "pre-line" => Some(Self::Pre(false)),
                _ => None,
            },
            // The shorthand can also place the mark and name an image for it.
            "list-style" | "list-style-type" => value
                .split_whitespace()
                .find_map(parse_marks)
                .map(Self::Marks),
            _ => None,
        };
        out.extend(declaration);
    }
}

/// The lines that a value names. None if it names no kind of line, such as
/// `inherit` or a colour alone.
fn parse_decoration(value: &str) -> Option<Decoration> {
    let has = |line| value.split_whitespace().any(|word| word == line);
    let decoration = Decoration {
        underline: has("underline"),
        line_through: has("line-through"),
    };
    let is_known = decoration != Decoration::default() || has("none") || has("overline");
    is_known.then_some(decoration)
}

fn parse_display(value: &str) -> Option<Display> {
    match value {
        "none" => Some(Display::None),
        "inline" => Some(Display::Inline),
        "inline-block" | "inline-table" => Some(Display::InlineBlock),
        "block" | "table" | "table-row" | "table-cell" | "flex" | "grid" => Some(Display::Block),
        "list-item" => Some(Display::ListItem),
        _ => None,
    }
}

/// Text that is moved by a length or a percentage is raised or lowered, like
/// a superscript or subscript. A small shift is left out, and so is one of a
/// whole line or more, which converters use for other things.
fn parse_raise(value: &str) -> Option<Raise> {
    let up = match parse_measure(value)? {
        Measure::Em(n) | Measure::Rem(n) | Measure::Absolute(n) => n,
        Measure::Percent(n) => n / 100.0,
    };
    Some(match up {
        _ if up.abs() < 0.15 || up.abs() >= 1.0 => Raise::None,
        _ if up > 0.0 => Raise::Super,
        _ => Raise::Sub,
    })
}

fn parse_marks(value: &str) -> Option<Marks> {
    match value {
        "none" => Some(Marks::None),
        "disc" | "circle" | "square" => Some(Marks::Bullet),
        "decimal" => Some(Marks::Decimal),
        "lower-roman" => Some(Marks::Roman { upper: false }),
        "upper-roman" => Some(Marks::Roman { upper: true }),
        "lower-alpha" | "lower-latin" => Some(Marks::Letters { upper: false }),
        "upper-alpha" | "upper-latin" => Some(Marks::Letters { upper: true }),
        _ => None,
    }
}

fn parse_bold(value: &str) -> Option<bool> {
    match value {
        "bold" | "bolder" => Some(true),
        "normal" | "lighter" => Some(false),
        _ => value.parse::<u16>().ok().map(|weight| weight >= 600),
    }
}

fn parse_font_size(value: &str) -> Option<Measure> {
    let measure = match value {
        "xx-small" => Measure::Absolute(0.6),
        "x-small" => Measure::Absolute(0.75),
        "small" => Measure::Absolute(0.89),
        "medium" => Measure::Absolute(1.0),
        "large" => Measure::Absolute(1.2),
        "x-large" => Measure::Absolute(1.5),
        "xx-large" => Measure::Absolute(2.0),
        "xxx-large" => Measure::Absolute(3.0),
        "smaller" => Measure::Em(0.83),
        "larger" => Measure::Em(1.2),
        _ => return parse_measure(value),
    };
    Some(measure)
}

fn parse_break(value: &str) -> Option<bool> {
    match value {
        "page" | "always" | "left" | "right" | "recto" | "verso" => Some(true),
        "auto" | "avoid" | "avoid-page" => Some(false),
        _ => None,
    }
}

/// Parses `margin` or `padding`, whose one to four values go clockwise from
/// the top.
fn four_sides<T: Copy>(value: &str, parse: fn(&str) -> Option<T>) -> Option<[T; 4]> {
    let sides: Option<Vec<T>> = value.split_whitespace().map(parse).collect();
    match *sides?.as_slice() {
        [all] => Some([all; 4]),
        [vertical, horizontal] => Some([vertical, horizontal, vertical, horizontal]),
        [top, horizontal, bottom] => Some([top, horizontal, bottom, horizontal]),
        [top, right, bottom, left] => Some([top, right, bottom, left]),
        _ => None,
    }
}

const NONE: Measure = Measure::Absolute(0.0);

/// Above and below, `auto` counts as zero.
fn parse_margin_end(value: &str) -> Option<Measure> {
    parse_extent(value).map(|margin| margin.unwrap_or(NONE))
}

/// A length, or `auto`.
fn parse_extent(value: &str) -> Option<Option<Measure>> {
    match value {
        "auto" => Some(None),
        _ => parse_measure(value).map(Some),
    }
}

fn parse_measure(value: &str) -> Option<Measure> {
    let unit = value.trim_start_matches(|c: char| c.is_ascii_digit() || "+-.".contains(c));
    let number: f32 = value[..value.len() - unit.len()].parse().ok()?;
    match unit {
        "em" => Some(Measure::Em(number)),
        "rem" => Some(Measure::Rem(number)),
        "%" => Some(Measure::Percent(number)),
        "px" => Some(Measure::Absolute(number / 16.0)),
        "pt" => Some(Measure::Absolute(number / 12.0)),
        "pc" => Some(Measure::Absolute(number)),
        // An inch is 96 px.
        "in" => Some(Measure::Absolute(number * 6.0)),
        "cm" => Some(Measure::Absolute(number / 2.54 * 6.0)),
        "mm" => Some(Measure::Absolute(number / 25.4 * 6.0)),
        // What CSS allows where the height of an x is not known. The user's
        // font is not known here.
        "ex" => Some(Measure::Em(number / 2.0)),
        // Zero is the same in every unit, also in those not supported.
        _ if number == 0.0 => Some(Measure::Absolute(0.0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Declaration::*;
    use Measure::*;

    fn parse(name: &str, value: &str) -> Vec<Declaration> {
        let mut out = Vec::new();
        Declaration::parse(name, value, &mut out);
        out
    }

    #[test]
    fn parses_keywords() {
        let cases = [
            ("display", "none", Display(super::Display::None)),
            (
                "display",
                "inline-block",
                Display(super::Display::InlineBlock),
            ),
            ("display", "table-cell", Display(super::Display::Block)),
            ("font-style", "oblique", Italic(true)),
            ("font-style", "normal", Italic(false)),
            ("font-weight", "bolder", Bold(true)),
            ("font-weight", "lighter", Bold(false)),
            ("font-weight", "600", Bold(true)),
            ("font-weight", "500", Bold(false)),
            ("font-variant", "small-caps", SmallCaps(true)),
            ("font-variant", "normal", SmallCaps(false)),
            ("vertical-align", "super", Raise(super::Raise::Super)),
            ("vertical-align", "sub", Raise(super::Raise::Sub)),
            ("vertical-align", "baseline", Raise(super::Raise::None)),
            ("text-align", "left", Align(super::Align::Left)),
            ("text-align", "end", Align(super::Align::Right)),
            ("text-align", "center", Align(super::Align::Center)),
            ("text-align", "justify", Align(super::Align::Justify)),
            ("page-break-before", "always", BreakBefore(true)),
            ("page-break-after", "avoid", BreakAfter(false)),
            ("white-space", "pre-wrap", Pre(true)),
            ("white-space", "normal", Pre(false)),
            (
                "text-transform",
                "uppercase",
                Transform(super::Transform::Upper),
            ),
            (
                "text-transform",
                "lowercase",
                Transform(super::Transform::Lower),
            ),
            ("text-transform", "none", Transform(super::Transform::None)),
            ("float", "left", FloatLeft(true)),
            ("float", "none", FloatLeft(false)),
            ("list-style-type", "none", Marks(super::Marks::None)),
            ("list-style-type", "circle", Marks(super::Marks::Bullet)),
            ("list-style-type", "decimal", Marks(super::Marks::Decimal)),
            (
                "list-style",
                "inside lower-latin",
                Marks(super::Marks::Letters { upper: false }),
            ),
            (
                "list-style",
                "url(a.png) upper-roman",
                Marks(super::Marks::Roman { upper: true }),
            ),
        ];
        for (name, value, expected) in cases {
            assert_eq!(parse(name, value), [expected], "{name}: {value}");
        }
    }

    #[test]
    fn text_can_be_raised_by_a_length() {
        use super::Raise::{None, Sub, Super};
        let cases = [
            ("0.25em", Super),
            ("30%", Super),
            ("4px", Super),
            ("-0.15em", Sub),
            ("-35%", Sub),
            ("0.1em", None),
            ("-1px", None),
            ("0", None),
            // A shift of a whole line is not how notes are set.
            ("100%", None),
            ("1em", None),
            ("-1.5em", None),
        ];
        for (value, expected) in cases {
            assert_eq!(parse("vertical-align", value), [Raise(expected)], "{value}");
        }
        for value in ["top", "text-top"] {
            assert_eq!(parse("vertical-align", value), [RaiseIfSmaller], "{value}");
        }
        for value in ["middle", "bottom", "3vh"] {
            assert!(parse("vertical-align", value).is_empty(), "{value}");
        }
    }

    #[test]
    fn parses_units() {
        let cases = [
            ("1.5em", Em(1.5)),
            ("-.5em", Em(-0.5)),
            ("2rem", Rem(2.0)),
            ("5%", Percent(5.0)),
            ("8px", Absolute(0.5)),
            ("+6pt", Absolute(0.5)),
            ("0.5in", Absolute(3.0)),
            ("-2.54cm", Absolute(-6.0)),
            ("25.4mm", Absolute(6.0)),
            ("1.5pc", Absolute(1.5)),
            ("3ex", Em(1.5)),
            ("0", Absolute(0.0)),
            ("0vh", Absolute(0.0)),
        ];
        for (value, expected) in cases {
            assert_eq!(parse("text-indent", value), [Indent(expected)], "{value}");
        }
        for value in ["3vh", "3vw", "3vmin", "3ch", "3q", "3"] {
            assert!(parse("text-indent", value).is_empty(), "{value}");
        }
    }

    #[test]
    fn both_names_of_page_breaks_mean_the_same() {
        let cases = [
            ("page", Some(true)),
            ("always", Some(true)),
            ("left", Some(true)),
            ("right", Some(true)),
            ("recto", Some(true)),
            ("verso", Some(true)),
            ("auto", Some(false)),
            ("avoid", Some(false)),
            ("avoid-page", Some(false)),
            ("column", None),
            ("region", None),
            ("inherit", None),
        ];
        for (value, breaks) in cases {
            let before = Vec::from_iter(breaks.map(BreakBefore));
            let after = Vec::from_iter(breaks.map(BreakAfter));
            assert_eq!(parse("break-before", value), before, "{value}");
            assert_eq!(parse("page-break-before", value), before, "{value}");
            assert_eq!(parse("break-after", value), after, "{value}");
            assert_eq!(parse("page-break-after", value), after, "{value}");
        }
        assert!(parse("break-inside", "page").is_empty());
    }

    #[test]
    fn parses_font_size_keywords() {
        let cases = [
            ("xx-small", Absolute(0.6)),
            ("x-small", Absolute(0.75)),
            ("small", Absolute(0.89)),
            ("medium", Absolute(1.0)),
            ("large", Absolute(1.2)),
            ("x-large", Absolute(1.5)),
            ("xx-large", Absolute(2.0)),
            ("xxx-large", Absolute(3.0)),
            ("smaller", Em(0.83)),
            ("larger", Em(1.2)),
            ("80%", Percent(80.0)),
        ];
        for (value, expected) in cases {
            assert_eq!(parse("font-size", value), [FontSize(expected)], "{value}");
        }
    }

    #[test]
    fn parses_widths_and_heights() {
        assert_eq!(parse("width", "50%"), [Width(Some(Percent(50.0)))]);
        assert_eq!(parse("height", "8px"), [Height(Some(Absolute(0.5)))]);
        assert_eq!(parse("width", "auto"), [Width(None)]);
        assert!(parse("height", "inherit").is_empty());
    }

    #[test]
    fn expands_margin() {
        let margins = |value| {
            parse("margin", value)
                .into_iter()
                .map(|declaration| match declaration {
                    MarginTop(Em(n)) | MarginRight(Some(Em(n))) => n,
                    MarginBottom(Em(n)) | MarginLeft(Some(Em(n))) => n,
                    _ => 0.0,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(margins("1em"), [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(margins("1em auto"), [1.0, 0.0, 1.0, 0.0]);
        assert_eq!(margins("1em 2em 3em"), [1.0, 2.0, 3.0, 2.0]);
        assert_eq!(margins("1em 2em 3em 4em"), [1.0, 2.0, 3.0, 4.0]);
        assert!(margins("1em wide").is_empty());
    }

    #[test]
    fn expands_padding() {
        let expected = [
            PaddingTop(Em(1.0)),
            PaddingRight(Percent(2.0)),
            PaddingBottom(Em(1.0)),
            PaddingLeft(Percent(2.0)),
        ];
        assert_eq!(parse("padding", "1em 2%"), expected);
        assert_eq!(parse("padding-left", "8px"), [PaddingLeft(Absolute(0.5))]);
        assert!(parse("padding", "auto").is_empty());
        assert!(parse("padding-top", "auto").is_empty());
    }

    #[test]
    fn ignores_what_it_does_not_know() {
        let names = [
            "color",
            "display",
            "font-style",
            "font-variant",
            "font-weight",
            "margin-top",
            "page-break-after",
            "text-align",
            "vertical-align",
            "white-space",
        ];
        for name in names {
            assert!(parse(name, "inherit").is_empty(), "{name}");
        }
        assert!(parse("text-indent", "3vh").is_empty());
    }
}
