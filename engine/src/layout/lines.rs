//! Total-fit line breaking after Knuth and Plass: chooses the breaks of a
//! whole paragraph together, so that no line is much looser or tighter than
//! the others.
//!
//! Every possible line gets a cost, its demerits, and the breaks with the
//! lowest sum win. Only integers are used, so that the result is the same on
//! every device.

use super::Unit;

/// A place where a line may end and the next one start.
///
/// Widths count from the start of the paragraph. They are kept apart for text
/// and spaces, because only spaces stretch and shrink. The line from point `a`
/// to point `b` holds `b.end - a.start` of text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Point {
    /// The text before the point if a line ends here, with a hyphen if one
    /// appears, and without the part that hangs into the margin.
    pub end: Unit,
    /// The text before the point that is not on the next line, plus the part
    /// that hangs into the margin there.
    pub start: Unit,
    pub spaces_at_end: Unit,
    pub spaces_at_start: Unit,
    /// A hyphen appears if the line ends here.
    pub hyphen: bool,
}

/// The shape of the lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub width: Unit,
    /// Spaces change so that all lines but the last are equally wide.
    pub justify: bool,
}

/// How much wider or narrower than normal the spaces of a justified line are,
/// and how far its letters spread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spread {
    /// The sum over all spaces of the line.
    pub spaces: Unit,
    /// The sum over all letters of the line.
    pub letters: Unit,
}

/// Ratios have 128 steps. A line has the ratio 1 if its spaces are stretched
/// by half their width, and -1 if they are shrunk by a quarter. Tighter words
/// seem to run together in a font with narrow spaces, such as Literata.
const ONE: i32 = 128;

/// The ratios up to which a justified line is accepted, tried in this order.
/// The last one accepts every line that is not too wide.
const TOLERANCES: [i32; 3] = [3 * ONE, 8 * ONE, i32::MAX];
/// The same for lines that are not justified. Nearly all of them can stay
/// within the first ratio, and a smaller one means fewer lines to compare.
const RAGGED_TOLERANCES: [i32; 3] = [3 * ONE / 2, 8 * ONE, i32::MAX];

/// For a line that ends with a hyphen, and for a tight line next to a loose
/// one. This and the next value were chosen by trying others on real books:
/// they avoid hyphens as far as lines do not become looser for it.
const FLAW_DEMERITS: i64 = 40_000;
/// For a hyphen after another one, and for one before the last line.
const HYPHEN_PAIR_DEMERITS: i64 = 400_000;

/// The number of classes from tight to very loose.
const CLASSES: usize = 4;

/// The best way to reach a point with a last line of one class.
#[derive(Clone, Copy)]
struct Node {
    demerits: i64,
    /// The point and class where the last line starts.
    previous: (usize, usize),
}

impl Shape {
    /// Chooses the points where lines end. The first point is the start of the
    /// paragraph, and the last one its end, which is always chosen.
    pub fn break_lines(&self, points: &[Point]) -> Vec<usize> {
        let tolerances = match self.justify {
            true => TOLERANCES,
            false => RAGGED_TOLERANCES,
        };
        tolerances
            .iter()
            .find_map(|&tolerance| self.try_break(points, tolerance))
            .expect("the last tolerance accepts every line")
    }

    fn try_break(&self, points: &[Point], tolerance: i32) -> Option<Vec<usize>> {
        let last = points.len() - 1;
        let mut nodes = vec![[None; CLASSES]; points.len()];
        nodes[0][1] = Some(Node {
            demerits: 0,
            previous: (0, 0),
        });
        // The points from where a line can still reach the next points.
        let mut active = vec![0];
        for (at, end) in points.iter().enumerate().skip(1) {
            let mut best: [Option<Node>; CLASSES] = [None; CLASSES];
            active.retain(|&from| {
                let start: &Point = &points[from];
                let ratio = self.ratio(start, end, at == last);
                // The next point always fits, or there would be no way on.
                if ratio < -ONE && at > from + 1 {
                    return false;
                }
                if ratio <= tolerance {
                    let class = class(ratio);
                    let line = line_demerits(ratio, end.hyphen);
                    for (previous_class, node) in nodes[from].iter().enumerate() {
                        let Some(node) = node else { continue };
                        let mut demerits = node.demerits + line;
                        if start.hyphen && (end.hyphen || at == last) {
                            demerits += HYPHEN_PAIR_DEMERITS;
                        }
                        if class.abs_diff(previous_class) > 1 {
                            demerits += FLAW_DEMERITS;
                        }
                        if best[class].is_none_or(|best| demerits < best.demerits) {
                            best[class] = Some(Node {
                                demerits,
                                previous: (from, previous_class),
                            });
                        }
                    }
                }
                true
            });
            if best.iter().any(Option::is_some) {
                nodes[at] = best;
                active.push(at);
            } else if active.is_empty() {
                return None;
            }
        }
        trace_back(&nodes)
    }

    /// How far the line from `start` to `end` is from its natural width.
    /// Below -1 it is too wide.
    fn ratio(&self, start: &Point, end: &Point, is_last: bool) -> i32 {
        let text = end.end - start.start;
        let spaces = end.spaces_at_end - start.spaces_at_start;
        let missing = self.width - text - spaces;
        if missing < 0 {
            let shrink = if self.justify { spaces / 4 } else { 0 };
            return ratio(missing, shrink);
        }
        if is_last {
            return 0;
        }
        if self.justify {
            let stretch = spaces / 2;
            ratio(missing - letter_spread(missing, text, spaces), stretch)
        } else {
            ratio(missing, self.width / 8)
        }
    }

    pub fn is_too_wide(&self, start: &Point, end: &Point) -> bool {
        self.ratio(start, end, true) < -ONE
    }

    /// How the line from `start` to `end` fills the width.
    pub fn spread(&self, start: &Point, end: &Point, is_last: bool) -> Spread {
        let text = end.end - start.start;
        let spaces = end.spaces_at_end - start.spaces_at_start;
        let missing = self.width - text - spaces;
        if !self.justify || (is_last && missing >= 0) || spaces == 0 {
            return Spread {
                spaces: 0,
                letters: 0,
            };
        }
        let letters = letter_spread(missing, text, spaces);
        Spread {
            spaces: missing - letters,
            letters,
        }
    }
}

fn line_demerits(ratio: i32, hyphen: bool) -> i64 {
    // Beyond 20 times the usual stretch, all lines are equally bad.
    let ratio = i64::from(ratio.abs().min(20 * ONE));
    let badness = 100 * ratio.pow(3) / i64::from(ONE).pow(3);
    let hyphen = if hyphen { FLAW_DEMERITS } else { 0 };
    (10 + badness).pow(2) + hyphen
}

/// `change` divided by the change that is usual, in steps.
fn ratio(change: Unit, usual: Unit) -> i32 {
    // The limits only prevent an overflow.
    let change = change.clamp(-1_000_000, 1_000_000);
    change * ONE / usual.max(1)
}

/// The part of the missing width that letters take over once the spaces are
/// stretched by half: up to 2% of the width of the text.
fn letter_spread(missing: Unit, text: Unit, spaces: Unit) -> Unit {
    (missing - spaces / 2).clamp(0, (text / 50).max(0))
}

/// Tight, normal, loose and very loose lines.
fn class(ratio: i32) -> usize {
    match ratio * 2 / ONE {
        ..0 => 0,
        0 => 1,
        1 => 2,
        _ => 3,
    }
}

/// Follows the best nodes from the end of the paragraph to its start.
fn trace_back(nodes: &[[Option<Node>; CLASSES]]) -> Option<Vec<usize>> {
    let last = nodes.len() - 1;
    let classes = nodes[last].iter().enumerate();
    let (class, _) = classes
        .filter_map(|(class, node)| Some((class, node.as_ref()?)))
        .min_by_key(|(_, node)| node.demerits)?;
    let mut breaks = Vec::new();
    let (mut at, mut class) = (last, class);
    while at > 0 {
        breaks.push(at);
        (at, class) = nodes[at][class]?.previous;
    }
    breaks.reverse();
    Some(breaks)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The points of a text in which every letter is 100 wide and every space
    /// 60. A "|" marks a hyphen that is 50 wide.
    fn points(text: &str) -> Vec<Point> {
        let mut points = vec![Point::default()];
        let (mut width, mut spaces) = (0, 0);
        for c in text.chars() {
            match c {
                ' ' => {
                    points.push(Point {
                        end: width,
                        start: width,
                        spaces_at_end: spaces,
                        spaces_at_start: spaces + 60,
                        hyphen: false,
                    });
                    spaces += 60;
                }
                '|' => points.push(Point {
                    end: width + 50,
                    start: width,
                    spaces_at_end: spaces,
                    spaces_at_start: spaces,
                    hyphen: true,
                }),
                _ => width += 100,
            }
        }
        points.push(Point {
            end: width,
            start: width,
            spaces_at_end: spaces,
            spaces_at_start: spaces,
            hyphen: false,
        });
        points
    }

    /// The text with its breaks as "/", or "-/" at a hyphen.
    fn break_text(text: &str, width: Unit, justify: bool) -> String {
        let points = points(text);
        let breaks = Shape { width, justify }.break_lines(&points);
        let mut at = 0;
        text.chars()
            .filter_map(|c| {
                if !matches!(c, ' ' | '|') {
                    return Some(c.to_string());
                }
                at += 1;
                match (breaks.contains(&at), c) {
                    (true, ' ') => Some("/".to_owned()),
                    (true, _) => Some("-/".to_owned()),
                    (false, ' ') => Some(" ".to_owned()),
                    (false, _) => None,
                }
            })
            .collect()
    }

    /// Fills each line before starting the next one, as simple readers do.
    fn break_greedily(points: &[Point], shape: Shape) -> Vec<usize> {
        let (mut breaks, mut from) = (Vec::new(), 0);
        for at in 1..points.len() {
            let next = (at + 1).min(points.len() - 1);
            let fits = shape.ratio(&points[from], &points[next], true) >= -ONE;
            if at == next || !fits {
                breaks.push(at);
                from = at;
            }
        }
        breaks
    }

    fn worst_ratio(points: &[Point], breaks: &[usize], shape: Shape) -> i32 {
        let last = points.len() - 1;
        let starts = [0].into_iter().chain(breaks.iter().copied());
        starts
            .zip(breaks)
            .map(|(from, &to)| shape.ratio(&points[from], &points[to], to == last))
            .max()
            .unwrap()
    }

    #[test]
    fn a_short_paragraph_is_one_line() {
        assert_eq!(break_text("aa bb", 1000, true), "aa bb");
        assert_eq!(break_text("", 1000, true), "");
    }

    #[test]
    fn fills_lines_with_normal_spaces() {
        assert_eq!(
            break_text("aaa bbb ccc ddd eee fff", 1020, true),
            "aaa bbb ccc/ddd eee fff"
        );
    }

    #[test]
    fn spaces_shrink_by_a_quarter_at_most() {
        // The first three words are 1020 wide, of which 120 are spaces.
        let text = "aaa bbb ccc d";
        assert_eq!(break_text(text, 990, true), "aaa bbb ccc/d");
        assert_eq!(break_text(text, 989, true), "aaa bbb/ccc d");
    }

    #[test]
    fn total_fit_beats_greedy() {
        // Greedy fills the first line and leaves "dd" and "eeeeeee" with a
        // single huge space.
        let text = "aaa bb cc dd eeeeeee ffff gg";
        let points = points(text);
        let shape = Shape {
            width: 1080,
            justify: true,
        };
        let greedy = break_greedily(&points, shape);
        let total_fit = shape.break_lines(&points);
        assert_ne!(greedy, total_fit);
        assert!(worst_ratio(&points, &total_fit, shape) < worst_ratio(&points, &greedy, shape));
    }

    #[test]
    fn hyphenates_only_where_it_helps() {
        assert_eq!(
            break_text("aaaa bbb|bbb cccc dddd", 960, true),
            "aaaa bbb-/bbb cccc/dddd"
        );
        // A hyphen would only fill the first line a little better.
        assert_eq!(break_text("aaaa|aa bb cc d", 760, true), "aaaaaa/bb cc d");
    }

    #[test]
    fn avoids_hyphens_on_consecutive_lines() {
        // Two hyphens would fill the lines better.
        assert_eq!(
            break_text("aaa|aaa bbb|bb c d", 720, true),
            "aaaaaa/bbbbb c/d"
        );
    }

    #[test]
    fn avoids_a_hyphen_before_the_last_line() {
        assert_eq!(
            break_text("aa bbbb cc|ccc dd", 720, true),
            "aa bbbb/ccccc/dd"
        );
    }

    #[test]
    fn avoids_a_loose_line_next_to_one_with_normal_spaces() {
        // With "e" on the last line, the first one would be loose. Now it is
        // tight, which differs less.
        assert_eq!(
            break_text("a bbbb ccc d e f", 1180, true),
            "a bbbb ccc d e/f"
        );
    }

    #[test]
    fn accepts_the_least_bad_lines_when_none_is_good() {
        assert_eq!(break_text("a bbbbbbbbb c", 1000, true), "a/bbbbbbbbb/c");
        assert_eq!(break_text("aaaaaaaaaaaa b", 1000, true), "aaaaaaaaaaaa/b");
    }

    #[test]
    fn ragged_lines_are_similar_in_length_and_not_too_wide() {
        assert_eq!(
            break_text("aaa bbb ccc d eeee ffff", 1080, false),
            "aaa bbb ccc/d eeee ffff"
        );
        assert_eq!(break_text("aaaa bbbb c", 1010, false), "aaaa bbbb/c");
    }

    #[test]
    fn letters_spread_only_in_loose_lines_and_by_two_percent() {
        let shape = Shape {
            width: 1000,
            justify: true,
        };
        let spread = |text| {
            let points = points(text);
            shape.spread(&points[0], points.last().unwrap(), false)
        };
        let expected = |spaces, letters| Spread { spaces, letters };
        assert_eq!(spread("aaaa bbb cc"), expected(-20, 0));
        assert_eq!(spread("aaa bbb cc"), expected(64, 16));
        assert_eq!(spread("aaa bbb"), expected(328, 12));
        assert_eq!(spread("aaa"), expected(0, 0));
    }

    #[test]
    fn the_last_line_is_not_stretched() {
        let points = points("aaa bbb");
        let shape = Shape {
            width: 1000,
            justify: true,
        };
        let spread = shape.spread(&points[0], &points[2], true);
        assert_eq!((spread.spaces, spread.letters), (0, 0));
    }
}
