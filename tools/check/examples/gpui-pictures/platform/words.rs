//! Whether dui writes the host's own words at their places. The pixels do not tell: a calendar
//! with another number in every day covers about as much of each place, in the same color.
//!
//! The host names the text of a place, and the render report has every line that dui paints with
//! its box. The lines whose middle lies in the place are what dui writes there. A place without
//! a text of the host's is read by the shapes of its glyphs (`shifts`).
use super::{Result, json::Json, pixels::Frame, texts::Place};
use regex::Regex;

/// A line of the render report: the text node it belongs to, its text and its box.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub node: String,
    pub text: String,
    pub frame: Frame,
}

impl Line {
    pub fn node(&self) -> &str {
        &self.node
    }
    pub fn is_in(&self, frame: &Frame) -> bool {
        is_in(&self.frame, frame)
    }
}

fn is_in(one: &Frame, frame: &Frame) -> bool {
    let (across, down) = (one.x + one.width / 2.0, one.y + one.height / 2.0);
    across >= frame.x - 1.0
        && across <= frame.x + frame.width + 1.0
        && down >= frame.y - 1.0
        && down <= frame.y + frame.height + 1.0
}

/// A text without its spaces, since a line that is broken loses the one at its end, and without
/// the marks that show nothing: those for the direction, and the one for a picture in the text.
struct Letters(Regex);
impl Letters {
    fn new() -> Result<Self> {
        // The spaces of JavaScript, by which the recorded verdicts were made.
        let spaces = r"\t\n\x0B\x0C\r \u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}";
        Ok(Letters(Regex::new(&format!(
            r"[{spaces}\p{{Cf}}\u{{fffc}}]+"
        ))?))
    }
    fn of(&self, text: &str) -> String {
        self.0.replace_all(text, "").into_owned()
    }
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Whether a text is the wanted one, or the part of it that an ellipsis leaves.
fn says(text: &str, wanted: &str) -> bool {
    if text == wanted {
        return true;
    }
    let mut parts = text.split('…');
    let (Some(start), Some(end), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let kept = units(start) + units(end);
    kept > 0 && units(wanted) > kept && wanted.starts_with(start) && wanted.ends_with(end)
}

/// Whether lines that follow each other make the wanted text. Texts that lie over each other,
/// such as the hours of two rings, have their lines in the place of both.
fn is_written(lines: &[&Line], says: impl Fn(&str) -> bool) -> bool {
    (0..lines.len()).any(|from| {
        let mut text = String::new();
        lines[from..].iter().any(|line| {
            text.push_str(&line.text);
            says(&text)
        })
    })
}

/// Whether one of the lines goes over several places and has the texts of all of them.
fn is_shared(lines: &[&Line], places: &[&Place], letters: &Letters) -> bool {
    lines.iter().any(|line| {
        let mut inside: Vec<&Place> = places
            .iter()
            .copied()
            .filter(|place| is_in(&place.frame, &line.frame))
            .collect();
        inside.sort_by(|a, b| a.frame.x.total_cmp(&b.frame.x));
        let texts = inside.iter().map(|place| letters.of(&place.text));
        inside.len() > 1 && line.text == texts.collect::<String>()
    })
}

const LONGEST_MARKER: usize = 6;

/// Whether a text has the paragraphs of the wanted one in their order with a marker before each,
/// which is no longer than a few letters.
fn has_markers(text: &str, paragraphs: &[String]) -> bool {
    let mut rest = text;
    let all = paragraphs.iter().all(|one| {
        let Some(at) = rest.find(one.as_str()) else {
            return false;
        };
        let marker = units(&rest[..at]);
        rest = &rest[at + one.len()..];
        (1..=LONGEST_MARKER).contains(&marker)
    });
    all && rest.is_empty()
}

/// The ways in which a model writes a text otherwise than the application gave it, which is what
/// the host records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Marks,
    Uppercase,
    Lowercase,
    Spaces,
    Markers,
}

impl Way {
    /// The property of a model that makes it write its texts in this way.
    fn of(property: &str, value: &Json) -> Option<Way> {
        if value.is("none") {
            return None;
        }
        match property {
            "textMask" | "contentRedaction" => Some(Way::Marks),
            "invisibleCharacterMarks" => Some(Way::Spaces),
            "listMarkerFormat" => Some(Way::Markers),
            "textTransform" => match value.str() {
                Some("uppercase") => Some(Way::Uppercase),
                Some("lowercase") => Some(Way::Lowercase),
                Some(_) | None => None,
            },
            _ => None,
        }
    }

    fn writes(self, text: &str, wanted: &str, paragraphs: &[String]) -> bool {
        match self {
            Way::Marks => {
                let mut marks = text.chars();
                let first = marks.next();
                text.chars().count() == wanted.chars().count()
                    && first.is_some_and(|first| marks.all(|one| one == first))
            }
            Way::Uppercase => says(text, &wanted.to_uppercase()),
            Way::Lowercase => says(text, &wanted.to_lowercase()),
            Way::Spaces => says(&text.replace('\u{2423}', ""), wanted),
            Way::Markers => has_markers(text, paragraphs),
        }
    }
}

/// How a model writes its texts: with a mark for each letter or space, a marker before each
/// paragraph, or in another case.
pub fn ways_to_write(root: &Json) -> Vec<Way> {
    fn visit(node: &Json, ways: &mut Vec<Way>) {
        for one in node["style"].items() {
            let property = one["property"].str().unwrap_or_default();
            if let Some(way) = Way::of(property, &one["value"]["value"])
                && !ways.contains(&way)
            {
                ways.push(way);
            }
        }
        for child in node["children"].items() {
            visit(child, ways);
        }
    }
    let mut ways = Vec::new();
    visit(root, &mut ways);
    ways
}

/// Another text than the host's, with what dui writes in its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Wrong<'a> {
    pub place: &'a Place,
    pub ours: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words<'a> {
    pub wrong: Vec<Wrong<'a>>,
    /// The places where dui paints no line, whose ink alone can be compared.
    pub unread: Vec<&'a Place>,
}

/// The places at which dui writes another text than the host. `painted` are the texts of the
/// render report, in pixels of the picture as the places are. `written` are the ways in which the
/// model writes its texts.
pub fn compare_words<'a>(
    places: &[&'a Place],
    painted: &[Line],
    written: &[Way],
) -> Result<Words<'a>> {
    let letters = Letters::new()?;
    let mut found = Words::default();
    let lines: Vec<Line> = painted
        .iter()
        .map(|line| Line {
            text: letters.of(&line.text),
            ..line.clone()
        })
        .filter(|line| !line.text.is_empty())
        .collect();
    for &place in places {
        let wanted = letters.of(&place.text);
        if wanted.is_empty() {
            continue;
        }
        let paragraphs: Vec<String> = place
            .text
            .split('\n')
            .map(|one| letters.of(one))
            .filter(|one| !one.is_empty())
            .collect();
        let inside: Vec<&Line> = lines.iter().filter(|one| one.is_in(&place.frame)).collect();
        if inside.is_empty() {
            found.unread.push(place);
            continue;
        }
        let is_right = |text: &str| {
            says(text, &wanted)
                || written
                    .iter()
                    .any(|way| way.writes(text, &wanted, &paragraphs))
        };
        // A text that is longer than its place goes on outside of it.
        let is_of_node = |line: &&Line| inside.iter().any(|one| one.node == line.node);
        let whole: Vec<&Line> = lines.iter().filter(is_of_node).collect();
        if !is_written(&inside, is_right)
            && !is_written(&whole, is_right)
            && !is_shared(&inside, places, &letters)
        {
            let ours: Vec<&str> = inside.iter().map(|line| line.text.as_str()).collect();
            found.wrong.push(Wrong {
                place,
                ours: ours.join(" "),
            });
        }
    }
    Ok(found)
}
