//! From a touched word to the text of the panel: which forms of the word a
//! dictionary is asked for, and its answer as XHTML. This file reads no
//! dictionary: [`stardict`] does.
//!
//! The answer is a piece of HTML, as a StarDict dictionary has it. Whatever it
//! holds, this never fails and always shows something.

pub mod stardict;

/// A headword and its definition, as the dictionary has it.
pub type Entry = (String, String);

/// What a dictionary has for some forms of a word, as the panel shows it:
/// nothing if it knows none of the forms, and the reason if there is no
/// dictionary.
pub type Lookup = Result<Vec<Entry>, String>;

/// The forms of a touched word that a dictionary is asked for: the word in small
/// letters and, if that differs, as it stands. The dictionary gets them together
/// and chooses what to show of all that they give. This is the one place for the
/// forms.
///
/// So a word at the start of a sentence finds the common word as well as the
/// name: "Rose" finds "rose" and "Rose". Of two entries with definitions of the
/// same length, both a form's own headword or both not, the one that the small
/// letters give comes first.
///
/// The word comes from [`Layout::word`](crate::layout::Layout::word), with
/// straight apostrophes and without soft hyphens. Both forms are
/// [`spelled`] as a dictionary writes its headwords.
pub fn forms(word: &str) -> Vec<String> {
    let word = spelled(word);
    let mut forms = vec![word.to_lowercase(), word];
    forms.dedup();
    forms
}

/// The accents of the letters of Latin-1 that can stand apart, each with the
/// letters that take it and what the two are as one letter.
const ACCENTS: [(char, &str, &str); 7] = [
    ('\u{300}', "aeiou", "àèìòù"),
    ('\u{301}', "aeiouy", "áéíóúý"),
    ('\u{302}', "aeiou", "âêîôû"),
    ('\u{303}', "ano", "ãñõ"),
    ('\u{308}', "aeiouy", "äëïöüÿ"),
    ('\u{30a}', "a", "å"),
    ('\u{327}', "c", "ç"),
];

/// A letter and the accent that stands apart after it as one letter.
fn accented(letter: char, accent: char) -> Option<char> {
    let (_, letters, accented) = ACCENTS.iter().find(|(known, ..)| *known == accent)?;
    let at = letters.find(letter.to_ascii_lowercase())?;
    let small = accented.chars().nth(at)?;
    match letter.is_ascii_uppercase() {
        true => small.to_uppercase().next(),
        false => Some(small),
    }
}

/// A word as a dictionary spells it: the letters of a joined letter such as
/// "ﬁ" (U+FB01) each for itself, and a letter with one of the [`ACCENTS`]
/// after it as one letter. Some books write "find" and "café" in the other way.
fn spelled(word: &str) -> String {
    let mut spelled = String::with_capacity(word.len());
    for character in word.chars() {
        let joined = match character {
            '\u{fb00}' => "ff",
            '\u{fb01}' => "fi",
            '\u{fb02}' => "fl",
            '\u{fb03}' => "ffi",
            '\u{fb04}' => "ffl",
            '\u{fb05}' | '\u{fb06}' => "st",
            _ => "",
        };
        let letter = spelled.chars().next_back();
        match letter.and_then(|letter| accented(letter, character)) {
            Some(one) => {
                spelled.pop();
                spelled.push(one);
            }
            None if joined.is_empty() => spelled.push(character),
            None => spelled.push_str(joined),
        }
    }
    spelled
}

/// Asks for the [`forms`] of a word.
pub fn ask(word: &str, look_up: impl FnOnce(&[String]) -> Lookup) -> Lookup {
    look_up(&forms(word))
}

/// What the panel shows for a touched word, as the body of an XHTML file.
pub fn define(word: &str, look_up: impl FnOnce(&[String]) -> Lookup) -> String {
    body(word, &ask(word, look_up))
}

/// The body for an answer: each headword that was found with its definition,
/// one after the other, or that there is none. It always shows something.
pub fn body(word: &str, answer: &Lookup) -> String {
    let none = [Entry::default()];
    let entries = match answer {
        Err(why) => return format!("<p>No dictionary.</p><p>{}</p>", plain(why)),
        Ok(entries) if entries.is_empty() => &none[..],
        Ok(entries) => &entries[..],
    };
    let mut body = String::new();
    for (headword, text) in entries {
        // A headword that shows nothing names no word, and a definition
        // without a line of text is like none.
        let name = match plain(headword) {
            headword if headword.trim().is_empty() => plain(word),
            headword => headword,
        };
        let mut lines = paragraphs(text);
        if lines.is_empty() {
            lines.push_str("<p>No definition found.</p>");
        }
        body += &format!("<p><b>{name}</b></p>{lines}");
    }
    body
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
struct Style {
    bold: bool,
    italic: bool,
}

/// The lines of a definition while they are read.
#[derive(Default)]
struct Lines {
    /// A paragraph for each line that has ended and is shown.
    done: String,
    /// The line that has not ended, as XHTML.
    line: String,
    /// The text of that line alone.
    text: String,
    /// Whether some of that text is not italic.
    has_upright: bool,
    /// The style of the text that comes next.
    style: Style,
    /// The style whose tags are open in the line.
    open: Style,
}

impl Lines {
    fn push(&mut self, character: char) {
        if self.open != self.style {
            self.close();
            if self.style.bold {
                self.line.push_str("<b>");
            }
            if self.style.italic {
                self.line.push_str("<i>");
            }
            self.open = self.style;
        }
        escape(character, &mut self.line);
        self.text.push(character);
        self.has_upright |= !self.style.italic && !character.is_whitespace();
    }

    /// Closes the tags that are open in the line.
    fn close(&mut self) {
        if self.open.italic {
            self.line.push_str("</i>");
        }
        if self.open.bold {
            self.line.push_str("</b>");
        }
        self.open = Style::default();
    }

    /// The style goes on in the next line, as in HTML. A line without text, a
    /// quoted example and a pronunciation are left out.
    fn end_line(&mut self) {
        self.close();
        let text = self.text.trim();
        let is_example =
            !self.has_upright && text.starts_with('\u{201c}') && text.ends_with('\u{201d}');
        let is_pronunciation =
            text.len() > 2 && text.starts_with(['/', '[']) && text.ends_with(['/', ']']);
        if !text.is_empty() && !is_example && !is_pronunciation {
            self.done += &format!("<p>{}</p>", self.line);
        }
        self.line.clear();
        self.text.clear();
        self.has_upright = false;
    }

    /// Takes the tag whose `<` was just read, and returns what follows it. None
    /// if this is no tag, and the `<` is text then: a tag starts with a letter
    /// or a slash, as "a < b" does not, and its `>` comes before the next `<`,
    /// as in "a <b and <i>c</i>" it does not.
    fn tag<'a>(&mut self, after: &'a str) -> Option<&'a str> {
        let (inside, mut rest) = after.split_once('>')?;
        let starts = |first: char| first.is_ascii_alphabetic() || first == '/';
        if inside.contains('<') || !inside.starts_with(starts) {
            return None;
        }
        let (is_end, name) = match inside.strip_prefix('/') {
            Some(name) => (true, name),
            None => (false, inside),
        };
        let name: String = name
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        match name.to_ascii_lowercase().as_str() {
            // The start of a block too, so that the text before it is a line
            // of its own.
            "br" | "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.end_line();
            }
            "b" | "strong" => self.style.bold = !is_end,
            "i" | "em" => self.style.italic = !is_end,
            name @ ("style" | "script") if !is_end => rest = after_element(rest, name),
            _ => {}
        }
        Some(rest)
    }
}

/// The lines of a definition as paragraphs of XHTML with `b` and `i`.
///
/// - `br` and the start or end of `p`, `div`, `li`, `tr` and `h1` to `h6` end
///   a line. Lines without text are left out.
/// - `b` and `strong` are bold, `i` and `em` italic, with attributes or
///   without. Other tags go and their text stays, except that of `style` and
///   `script`.
/// - A `<` that starts no tag is text. [`Lines::tag`] says what a tag is.
/// - `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`, `&nbsp;`, the quotes
///   `&ldquo;`, `&rdquo;`, `&lsquo;` and `&rsquo;`, `&mdash;`, `&ndash;`,
///   `&hellip;` and numbers such as `&#233;` and `&#x27;` are read. Other
///   names stay as they are written.
/// - A new line and a tab are a space, as in HTML. Other control characters
///   go.
/// - Left out, because the user asked for concise definitions on 2026-12-29:
///   a line that is a quoted example, which is all italic, starts with “ and
///   ends with ”, and a line that is a pronunciation, which starts with a
///   slash or `[`, ends with a slash or `]` and has more than the two.
fn paragraphs(text: &str) -> String {
    let mut lines = Lines::default();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        rest = &rest[first.len_utf8()..];
        match first {
            '\n' | '\t' => lines.push(' '),
            '<' => match lines.tag(rest) {
                Some(after) => rest = after,
                None => lines.push('<'),
            },
            '&' => match entity(rest) {
                Some((character, after)) => {
                    rest = after;
                    if is_shown(character) {
                        lines.push(character);
                    }
                }
                None => lines.push('&'),
            },
            _ if is_shown(first) => lines.push(first),
            _ => {}
        }
    }
    lines.end_line();
    lines.done
}

/// What follows the end tag of a `style` or `script` element, whose text is not
/// shown. Without an end tag, nothing follows.
fn after_element<'a>(rest: &'a str, name: &str) -> &'a str {
    let end = format!("</{name}");
    let Some(at) = rest.to_ascii_lowercase().find(&end) else {
        return "";
    };
    rest[at..].split_once('>').map_or("", |(_, after)| after)
}

/// The character of the entity whose `&` was just read, and what follows it.
fn entity(after: &str) -> Option<(char, &str)> {
    let (name, rest) = after.split_once(';')?;
    let character = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "ldquo" => '\u{201c}',
        "rdquo" => '\u{201d}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "mdash" => '\u{2014}',
        "ndash" => '\u{2013}',
        "hellip" => '\u{2026}',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => number.parse(),
            };
            char::from_u32(code.ok()?)?
        }
    };
    Some((character, rest))
}

/// Whether XML can hold the character as text. It cannot hold most control
/// characters, nor the two that are no characters.
fn is_shown(character: char) -> bool {
    !character.is_control() && !matches!(character, '\u{fffe}' | '\u{ffff}')
}

fn escape(character: char, to: &mut String) {
    match character {
        '&' => to.push_str("&amp;"),
        '<' => to.push_str("&lt;"),
        '>' => to.push_str("&gt;"),
        _ => to.push(character),
    }
}

/// One line of text for XHTML.
fn plain(text: &str) -> String {
    let mut plain = String::new();
    for character in text.chars().filter(|&character| is_shown(character)) {
        escape(character, &mut plain);
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(word: &str, text: &str) -> Entry {
        (word.into(), text.into())
    }

    fn found(word: &str, text: &str) -> Lookup {
        Ok(vec![entry(word, text)])
    }

    /// Asks a made-up dictionary, and returns the forms that were asked for
    /// and the body.
    fn asked(word: &str, dictionary: impl Fn(&[String]) -> Lookup) -> (Vec<String>, String) {
        let mut asked = Vec::new();
        let body = define(word, |forms| {
            asked = forms.to_vec();
            dictionary(forms)
        });
        (asked, body)
    }

    /// The body for a headword with a definition.
    fn shown(word: &str, text: &str) -> String {
        body("touched", &found(word, text))
    }

    #[test]
    fn a_word_is_asked_for_in_small_letters_first() {
        assert_eq!(forms("weir"), ["weir"]);
        assert_eq!(forms("Weir"), ["weir", "Weir"]);
        assert_eq!(forms("\u{c4}RM"), ["\u{e4}rm", "\u{c4}RM"]);
        assert_eq!(forms(""), [""]);
    }

    #[test]
    fn a_word_is_asked_for_as_a_dictionary_spells_it() {
        // An accent that stands apart from its letter.
        assert_eq!(forms("cafe\u{301}"), ["caf\u{e9}"]);
        assert_eq!(forms("A\u{30a}l"), ["\u{e5}l", "\u{c5}l"]);
        assert_eq!(forms("nai\u{308}ve"), ["na\u{ef}ve"]);
        let apart = "a\u{300}e\u{302}n\u{303}c\u{327}";
        assert_eq!(forms(apart), ["\u{e0}\u{ea}\u{f1}\u{e7}"]);
        // Joined letters as one character.
        assert_eq!(forms("\u{fb01}nd"), ["find"]);
        assert_eq!(forms("O\u{fb03}ce"), ["office", "Office"]);
        let joined = "\u{fb00}\u{fb02}\u{fb04}\u{fb05}\u{fb06}";
        assert_eq!(forms(joined), ["ffflfflstst"]);
        // An accent that is not in the list stays where it is.
        assert_eq!(forms("x\u{301}e\u{304}"), ["x\u{301}e\u{304}"]);
        assert_eq!(forms("\u{301}"), ["\u{301}"]);
    }

    #[test]
    fn the_dictionary_gets_the_forms_together_and_its_answer_is_shown() {
        let rose = "<p><b>rose</b></p><p>A flower.</p><p><b>Rose</b></p><p>A name.</p>";
        let dictionary =
            |_: &[String]| Ok(vec![entry("rose", "A flower."), entry("Rose", "A name.")]);
        let (forms, body) = asked("Rose", dictionary);
        assert_eq!(forms, ["rose", "Rose"]);
        assert_eq!(body, rose);
        // A word in small letters is one form.
        let (forms, body) = asked("rose", dictionary);
        assert_eq!(forms, ["rose"]);
        assert_eq!(body, rose);
    }

    #[test]
    fn a_word_that_is_not_found_is_named() {
        let (forms, body) = asked("M<ill", |_| Ok(Vec::new()));
        assert_eq!(forms, ["m<ill", "M<ill"]);
        assert_eq!(body, "<p><b>M&lt;ill</b></p><p>No definition found.</p>");
    }

    #[test]
    fn the_reason_is_shown_for_a_dictionary_that_is_not_there() {
        let why = "en-en.ifo: version is \"1\" & <old>";
        let (_, body) = asked("Miller", |_| Err(why.into()));
        assert_eq!(
            body,
            "<p>No dictionary.</p><p>en-en.ifo: version is \"1\" &amp; &lt;old&gt;</p>"
        );
    }

    #[test]
    fn several_headwords_are_shown_one_after_the_other() {
        let answer = Ok(vec![
            (
                "leaf".to_owned(),
                "<div><i>n.</i> a part of a tree</div>".to_owned(),
            ),
            (
                "leave".to_owned(),
                "<div><i>v.</i> to go away</div>".to_owned(),
            ),
            ("left".to_owned(), String::new()),
        ]);
        assert_eq!(
            body("leaves", &answer),
            "<p><b>leaf</b></p><p><i>n.</i> a part of a tree</p>\
             <p><b>leave</b></p><p><i>v.</i> to go away</p>\
             <p><b>left</b></p><p>No definition found.</p>"
        );
    }

    #[test]
    fn a_headword_is_one_line_without_control_characters() {
        assert_eq!(
            shown("we\u{3}ir\n & <b>", "A dam."),
            "<p><b>weir &amp; &lt;b&gt;</b></p><p>A dam.</p>"
        );
    }

    /// Made-up text in the shape of the user's dictionary.
    const WEIR: &str = "<div style=\"color:#666666\">/w\u{26a}\u{259}/</div>\
        <div><i>n.</i> <span style=\"color:#666666\">1.</span> \
        <span>a low wall across a river</span><br/>\
        <i style=\"color:#666666\">&ldquo;The miller mended the weir.&rdquo;</i><br/>\
        <span style=\"color:#666666\">2.</span> <i style=\"color:#666666\">(countable)</i> \
        <b>dam, barrier</b> \
        <span style=\"color:#666666\">&mdash; a fence in a river to catch fish</span></div>\
        <div><i>v.</i> <span style=\"color:#666666\">1.</span> \
        <span>to build such a wall</span></div>";

    #[test]
    fn an_entry_of_the_users_dictionary_is_shown_without_its_example_and_pronunciation() {
        assert_eq!(
            paragraphs(WEIR),
            "<p><i>n.</i> 1. a low wall across a river</p>\
             <p>2. <i>(countable)</i> <b>dam, barrier</b> \u{2014} a fence in a river to catch fish</p>\
             <p><i>v.</i> 1. to build such a wall</p>"
        );
    }

    #[test]
    fn a_line_that_is_a_quoted_example_is_left_out() {
        let example = "<i>&ldquo;The mill stood still.&rdquo;</i>";
        assert_eq!(
            paragraphs(&format!("one<br/>{example}<br/>two")),
            "<p>one</p><p>two</p>"
        );
        // With white space around it, in its own block, and over two lines of
        // the file.
        for example in [
            " <i> &ldquo;The mill stood still.&rdquo;</i> \n",
            "<div><i>\u{201c}The mill stood still.\u{201d}</i></div>",
            "<i>&ldquo;The mill\nstood still,\n and the weir broke.&rdquo;</i>",
            "<em>&#x201c;The</em> <i>mill.&#8221;</i>",
        ] {
            assert_eq!(
                paragraphs(&format!("one<br/>{example}<br/>two")),
                "<p>one</p><p>two</p>",
                "{example}"
            );
        }
    }

    #[test]
    fn a_line_that_only_looks_like_an_example_stays() {
        for (line, shown) in [
            // Not italic, or not all of it.
            (
                "&ldquo;The mill stood still.&rdquo;",
                "\u{201c}The mill stood still.\u{201d}",
            ),
            (
                "<i>&ldquo;The mill</i> stood <i>still.&rdquo;</i>",
                "<i>\u{201c}The mill</i> stood <i>still.\u{201d}</i>",
            ),
            (
                "1. <i>&ldquo;The mill stood still.&rdquo;</i>",
                "1. <i>\u{201c}The mill stood still.\u{201d}</i>",
            ),
            // Italic, and not in these quotes from its start to its end.
            ("<i>(countable)</i>", "<i>(countable)</i>"),
            (
                "<i>&ldquo;still&rdquo; of a mill</i>",
                "<i>\u{201c}still\u{201d} of a mill</i>",
            ),
            (
                "<i>of a mill: &ldquo;still&rdquo;</i>",
                "<i>of a mill: \u{201c}still\u{201d}</i>",
            ),
            ("<i>\"The mill.\"</i>", "<i>\"The mill.\"</i>"),
            ("<i>&ldquo;</i>", "<i>\u{201c}</i>"),
        ] {
            assert_eq!(
                paragraphs(&format!("one<br/>{line}<br/>two")),
                format!("<p>one</p><p>{shown}</p><p>two</p>"),
                "{line}"
            );
        }
    }

    #[test]
    fn a_line_that_is_a_pronunciation_is_left_out() {
        for pronunciation in [
            "/w\u{26a}\u{259}/",
            " /w\u{26a}\u{259}/, /we\u{259}/ ",
            "<i>/w/</i>",
            "<span style=\"color:#666666\">/w\u{26a}\u{259}/</span>",
            "[w\u{26a}\u{259}]",
            "/w\u{26a}\u{259}/ [we\u{259}]",
            "[w\u{26a}\u{259}], /we\u{259}/",
        ] {
            assert_eq!(
                paragraphs(&format!("<div>{pronunciation}</div><div>a dam</div>")),
                "<p>a dam</p>",
                "{pronunciation}"
            );
        }
        for line in [
            "/",
            "//",
            "and/or",
            "/w\u{26a}\u{259}/ n.",
            "n. /w\u{26a}\u{259}/",
            "[",
            "[]",
            "[of a river] a dam",
            "a dam [of a river]",
        ] {
            assert_eq!(
                paragraphs(&format!("<div>{line}</div><div>a dam</div>")),
                format!("<p>{line}</p><p>a dam</p>"),
                "{line}"
            );
        }
    }

    #[test]
    fn breaks_and_blocks_end_a_line_and_empty_lines_are_left_out() {
        assert_eq!(
            paragraphs("one<br> two <br/><BR />three<br><br>"),
            "<p>one</p><p> two </p><p>three</p>"
        );
        assert_eq!(
            paragraphs(
                "<div>one</div><p>two</p>three<p class='x'>four<ul><li>five</li><li>six</li></ul><table><tr><td>seven</td></tr></table><h1>eight</h1><h6>nine</h6>ten"
            ),
            "<p>one</p><p>two</p><p>three</p><p>four</p><p>five</p><p>six</p>\
             <p>seven</p><p>eight</p><p>nine</p><p>ten</p>"
        );
        assert_eq!(
            paragraphs("<table><tr><td>one</td></tr><tr><td>two</td></tr></table>"),
            "<p>one</p><p>two</p>"
        );
        // Only a space that does not break is still an empty line.
        assert_eq!(
            paragraphs("one<p>&nbsp;</p><p>&#160;</p>two"),
            "<p>one</p><p>two</p>"
        );
    }

    #[test]
    fn a_new_line_and_a_tab_are_a_space() {
        assert_eq!(
            paragraphs("a low\nwall\tacross\r\na river\n<br/>\n"),
            "<p>a low wall across a river </p>"
        );
    }

    #[test]
    fn tags_start_and_end_bold_and_italic_with_attributes_or_without() {
        assert_eq!(
            paragraphs("<b>one</b> <strong>two</strong> <i>three</i> <EM>four</EM> five"),
            "<p><b>one</b> <b>two</b> <i>three</i> <i>four</i> five</p>"
        );
        assert_eq!(
            paragraphs(
                "<i style=\"color:#666666\">one</i> <b style=\"color:#666666\">two</b > \
                 <i >three</i> <b class=x id='y'>four</b>"
            ),
            "<p><i>one</i> <b>two</b> <i>three</i> <b>four</b></p>"
        );
    }

    #[test]
    fn other_tags_go_and_their_text_stays() {
        assert_eq!(
            paragraphs(
                "<span style=\"color:#666666\">a</span> <span>low</span> \
                 <a href=\"x\">dam</a><img src='y'/><u>!</u>"
            ),
            "<p>a low dam!</p>"
        );
        // A block with attributes is a block.
        assert_eq!(
            paragraphs("<div style=\"color:#666666\">one</div><div>two</div>"),
            "<p>one</p><p>two</p>"
        );
    }

    #[test]
    fn the_text_of_style_and_script_goes() {
        assert_eq!(
            paragraphs(
                "a<style>p { margin: 0 } b > i {}</style> <SCRIPT type='x'>if (a < b) {}</Script >dam"
            ),
            "<p>a dam</p>"
        );
        assert_eq!(paragraphs("a dam<script>and no end"), "<p>a dam</p>");
        // An end tag alone is like any other tag.
        assert_eq!(paragraphs("a</style> dam"), "<p>a dam</p>");
    }

    #[test]
    fn each_entity_is_read_and_other_names_stay_as_written() {
        assert_eq!(
            paragraphs("&lt;b&gt; &amp; &quot;a&quot; &apos;b&apos; c&nbsp;d"),
            "<p>&lt;b&gt; &amp; \"a\" 'b' c\u{a0}d</p>"
        );
        assert_eq!(
            paragraphs("&ldquo;a&rdquo; &lsquo;b&rsquo; c &mdash; d &ndash; e&hellip;"),
            "<p>\u{201c}a\u{201d} \u{2018}b\u{2019} c \u{2014} d \u{2013} e\u{2026}</p>"
        );
        assert_eq!(
            paragraphs("the miller&#x27;s &#233;&#xE9;&#Xe9; &#39;"),
            "<p>the miller's \u{e9}\u{e9}\u{e9} '</p>"
        );
        assert_eq!(
            paragraphs("&eacute; &; &#; &#x; &#zz; &#1114112; &#xD800; a & b; AT&T"),
            "<p>&amp;eacute; &amp;; &amp;#; &amp;#x; &amp;#zz; &amp;#1114112; \
             &amp;#xD800; a &amp; b; AT&amp;T</p>"
        );
        // A number for a control character shows nothing.
        assert_eq!(paragraphs("a&#3;b&#10;c"), "<p>abc</p>");
    }

    #[test]
    fn styles_are_closed_at_the_end_of_a_line_and_go_on_in_the_next() {
        assert_eq!(
            paragraphs("<b>one<br>two</b> three<br><i>four<br>five</i> six"),
            "<p><b>one</b></p><p><b>two</b> three</p><p><i>four</i></p>\
             <p><i>five</i> six</p>"
        );
    }

    #[test]
    fn styles_that_do_not_nest_are_made_to() {
        assert_eq!(
            paragraphs("<b>one <i>two</b> three</i> four </i></b>five"),
            "<p><b>one </b><b><i>two</i></b><i> three</i> four five</p>"
        );
    }

    #[test]
    fn control_characters_go() {
        assert_eq!(
            paragraphs("a\u{0}b\u{1}c\rd\u{7f}e\u{85}f\u{3}g"),
            "<p>abcdefg</p>"
        );
    }

    #[test]
    fn a_sign_that_starts_no_tag_is_text() {
        assert_eq!(
            paragraphs("a < b, c > d, e <3 f, 1<2"),
            "<p>a &lt; b, c &gt; d, e &lt;3 f, 1&lt;2</p>"
        );
        // No end, or the next tag comes before it.
        assert_eq!(paragraphs("a dam <b"), "<p>a dam &lt;b</p>");
        assert_eq!(paragraphs("a dam <"), "<p>a dam &lt;</p>");
        assert_eq!(paragraphs("a dam </"), "<p>a dam &lt;/</p>");
        assert_eq!(paragraphs("a <b<"), "<p>a &lt;b&lt;</p>");
        assert_eq!(
            paragraphs("a <b or <i>c</i> > d"),
            "<p>a &lt;b or <i>c</i> &gt; d</p>"
        );
        assert_eq!(
            paragraphs("<>a</>four< b>"),
            "<p>&lt;&gt;afour&lt; b&gt;</p>"
        );
    }

    #[test]
    fn every_heading_is_a_line_of_its_own() {
        for level in 1..=6 {
            assert_eq!(
                paragraphs(&format!("one<h{level}>two</h{level}>three")),
                "<p>one</p><p>two</p><p>three</p>",
                "h{level}"
            );
        }
    }

    #[test]
    fn a_find_without_a_line_of_text_is_shown_as_a_word_that_was_not_found() {
        let none = "<p><b>weir</b></p><p>No definition found.</p>";
        let examples = "<div>/w/</div><i>&ldquo;The weir.&rdquo;</i>";
        for text in [
            "",
            " \n\u{a0}",
            "\u{1}\u{4}",
            "<p><b></b></p><br>",
            examples,
        ] {
            assert_eq!(shown("weir", text), none, "{text:?}");
        }
        // A headword that shows nothing names no word, so the touched one does.
        for headword in ["", " ", "\u{3}\n", "\u{a0}"] {
            let none = "<p><b>touched</b></p><p>No definition found.</p>";
            assert_eq!(shown(headword, ""), none, "{headword:?}");
            let found = "<p><b>touched</b></p><p>A dam.</p>";
            assert_eq!(shown(headword, "A dam."), found, "{headword:?}");
        }
    }

    #[test]
    fn nothing_gives_nothing() {
        for text in ["", " \n\t", "<p></p>", "\u{3}\u{1}", "<b></b>"] {
            assert_eq!(paragraphs(text), "", "{text:?}");
        }
    }

    /// Made-up text from pieces that mean something to XML, HTML or this file,
    /// in an order that only the number decides.
    fn mixed(mut number: u32) -> String {
        const PIECES: [&str; 32] = [
            "<",
            ">",
            "&",
            "/",
            ";",
            "#",
            "x",
            "b",
            "i",
            "p",
            "1",
            "\"",
            "'",
            " ",
            "\n",
            "\u{201c}",
            "\u{201d}",
            "ldquo",
            "\u{0}",
            "\u{b}",
            "\u{85}",
            "\u{a0}",
            "\u{e9}",
            "\u{fffe}",
            "\u{ffff}",
            "\u{1f600}",
            "amp",
            "br",
            "style",
            "script",
            "dam",
            "=",
        ];
        let mut text = String::new();
        for _ in 0..number % 13 + 1 {
            number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            text.push_str(PIECES[(number >> 16) as usize % PIECES.len()]);
        }
        text
    }

    #[test]
    fn the_engine_can_read_whatever_a_dictionary_gives() {
        let bytes: Vec<u8> = (0..=255).collect();
        let all_bytes = String::from_utf8_lossy(&bytes).into_owned();
        let texts = (0..20_000).map(mixed).chain([all_bytes, WEIR.to_owned()]);
        for text in texts {
            let entry = (text.clone(), text.clone());
            let answers = [
                Ok(vec![entry.clone(), entry]),
                Ok(Vec::new()),
                Err(text.clone()),
            ];
            for answer in answers {
                let body = body(&text, &answer);
                let read = crate::ui::definition::read(&body);
                assert!(read.is_ok(), "{text:?} gives {body:?}: {:?}", read.err());
                // And it shows something, so that a long press is never
                // without an answer.
                let shows =
                    read.is_ok_and(|text| text.blocks.iter().any(|block| !block.is_blank()));
                assert!(shows, "{text:?} gives {body:?}");
            }
        }
    }
}
