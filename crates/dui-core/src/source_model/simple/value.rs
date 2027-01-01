//! The values a simple style can hold.

use super::super::clip_shape::ClipShape;
use super::super::value::StyleValue;

/// The value space of one simple style property. `Unresolved` and the explicit keyword
/// `inherit` are accepted for every property and are not repeated here.
#[derive(Clone, Copy, Debug)]
pub enum SimpleValue {
    /// One keyword of a closed set.
    Keywords(&'static [&'static str]),
    /// A color, or one of the listed keywords.
    Color(&'static [&'static str]),
    /// A finite number within inclusive bounds, or one of the listed keywords.
    Number {
        min: f64,
        max: f64,
        integer: bool,
        keywords: &'static [&'static str],
    },
    /// A length or length expression, or one of the listed keywords.
    Length {
        negative: bool,
        percent: bool,
        keywords: &'static [&'static str],
    },
    /// One of the `single` keywords, or at most one keyword of each group, at least one in
    /// all, separated by single spaces and in group order.
    Groups {
        single: &'static [&'static str],
        groups: &'static [&'static [&'static str]],
    },
    /// One of the listed keywords, or a list of tab stops in the grammar of
    /// [`super::parse_tab_stops`].
    TabStops(&'static [&'static str]),
    /// One of the listed keywords, or a text in double quotes. The quotes keep a text such
    /// as `"none"` apart from the keyword.
    Text(&'static [&'static str]),
    /// One of the listed keywords, or a same-document element reference written `#id`. The
    /// leading `#` keeps a reference apart from every keyword.
    Reference(&'static [&'static str]),
    /// One of the listed keywords, or author-chosen names that each start with `--`. With
    /// `list`, several names may be separated by `, `.
    Names {
        keywords: &'static [&'static str],
        list: bool,
    },
    /// One of the `single` keywords, or entries separated by `, `. Each entry matches one of
    /// the `entries` group sets as [`SimpleValue::Groups`] does.
    Sequence {
        single: &'static [&'static str],
        entries: &'static [&'static [&'static [&'static str]]],
    },
    /// A whole number, a step from the inherited number written `add(<whole number>)`, or one
    /// of the listed keywords.
    Level(&'static [&'static str]),
    /// Up to this many whole numbers above zero, each of which may be `auto`, separated by
    /// single spaces.
    Counts(usize),
    /// One shape of the listed kind in user units, as a clip shape list of one entry with
    /// no reference box, or one of the listed keywords.
    Shape {
        kind: ShapeKind,
        keywords: &'static [&'static str],
    },
}

/// The kind of shape a [`SimpleValue::Shape`] holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    /// `path()`: an outline.
    Path,
    /// `xywh()` without rounded corners: a rectangle.
    Rectangle,
}

impl ShapeKind {
    pub(super) fn holds(self, value: &StyleValue) -> bool {
        let StyleValue::ClipShape { clips } = value else {
            return false;
        };
        let [clip] = clips.as_slice() else {
            return false;
        };
        clip.reference_box.is_none()
            && match (self, &clip.shape) {
                (ShapeKind::Path, ClipShape::Path(_)) => true,
                (ShapeKind::Rectangle, ClipShape::Xywh(rect)) => rect.xywh.round.is_none(),
                (
                    ShapeKind::Path | ShapeKind::Rectangle,
                    ClipShape::Inset(_)
                    | ClipShape::Xywh(_)
                    | ClipShape::Rect(_)
                    | ClipShape::Circle(_)
                    | ClipShape::Ellipse(_)
                    | ClipShape::Polygon(_)
                    | ClipShape::Box(_)
                    | ClipShape::Path(_)
                    | ClipShape::BoxPath(_)
                    | ClipShape::Ray(_),
                ) => false,
            }
    }
}

/// The longest quoted text a simple style keeps.
const MAX_TEXT_BYTES: usize = 256;

impl SimpleValue {
    /// The keywords accepted as a whole value.
    pub fn keywords(&self) -> &'static [&'static str] {
        match *self {
            SimpleValue::Keywords(keywords)
            | SimpleValue::Color(keywords)
            | SimpleValue::Number { keywords, .. }
            | SimpleValue::Length { keywords, .. }
            | SimpleValue::Text(keywords)
            | SimpleValue::TabStops(keywords)
            | SimpleValue::Level(keywords)
            | SimpleValue::Reference(keywords)
            | SimpleValue::Shape { keywords, .. }
            | SimpleValue::Names { keywords, .. }
            | SimpleValue::Groups {
                single: keywords, ..
            }
            | SimpleValue::Sequence {
                single: keywords, ..
            } => keywords,
            SimpleValue::Counts(_) => &["auto"],
        }
    }

    /// The keyword groups that values of several words are made of.
    pub fn groups(&self) -> impl Iterator<Item = &'static [&'static str]> {
        let (groups, entries): (&[&[&str]], &[&[&[&str]]]) = match *self {
            SimpleValue::Groups { groups, .. } => (groups, &[]),
            SimpleValue::Sequence { entries, .. } => (&[], entries),
            SimpleValue::Keywords(_)
            | SimpleValue::Color(_)
            | SimpleValue::Number { .. }
            | SimpleValue::Length { .. }
            | SimpleValue::TabStops(_)
            | SimpleValue::Text(_)
            | SimpleValue::Reference(_)
            | SimpleValue::Names { .. }
            | SimpleValue::Level(_)
            | SimpleValue::Counts(_)
            | SimpleValue::Shape { .. } => (&[], &[]),
        };
        groups
            .iter()
            .chain(entries.iter().copied().flatten())
            .copied()
    }
}

pub(super) fn accepts_counts(value: &str, most: usize) -> bool {
    let digits = |part: &str| part.len() < 5 && part.bytes().all(|byte| byte.is_ascii_digit());
    let count = |part: &str| part == "auto" || digits(part) && !part.starts_with('0');
    !value.is_empty()
        && value.split(' ').count() <= most
        && value.split(' ').all(|part| !part.is_empty() && count(part))
}

/// The step of a level `add(<whole number>)` ([`SimpleValue::Level`]).
pub(super) fn level_step(value: &str) -> Option<i32> {
    let step = value.strip_prefix("add(")?.strip_suffix(')')?;
    step.parse()
        .ok()
        .filter(|number: &i32| number.to_string() == step)
}

pub(super) fn accepts_groups(value: &str, groups: &[&[&str]]) -> bool {
    let mut groups = groups.iter();
    value
        .split(' ')
        .all(|word| groups.any(|group| group.contains(&word)))
}

/// A same-document element reference `#id`. The id is one token: no white space, quotes
/// or parentheses, so it can be written back as `url(#id)` unchanged.
pub fn element_reference_id(value: &str) -> Option<&str> {
    value.strip_prefix('#').filter(|id| {
        !id.is_empty()
            && id.len() <= MAX_TEXT_BYTES
            && !id.contains(|c: char| {
                c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '(' | ')' | '\\')
            })
    })
}

pub(super) fn accepts_names(value: &str, list: bool) -> bool {
    let mut names = value.split(", ");
    let valid = |name: &str| {
        name.strip_prefix("--").is_some_and(|rest| {
            !rest.is_empty()
                && rest
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_' || !c.is_ascii())
        })
    };
    let first = names.next().is_some_and(valid);
    first && (list || names.next().is_none()) && names.all(valid) && value.len() <= MAX_TEXT_BYTES
}

pub(super) fn accepts_text(value: &str) -> bool {
    value.len() <= MAX_TEXT_BYTES
        && value
            .strip_prefix('"')
            .and_then(|value| value.strip_suffix('"'))
            .is_some_and(|text| {
                !text.is_empty() && !text.contains(|c: char| c == '"' || c.is_control())
            })
}
