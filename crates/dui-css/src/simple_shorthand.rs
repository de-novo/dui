//! CSS shorthands of the simple styles.
//!
//! A shorthand writes every longhand it names, so its parts have to join the cascade one by
//! one. The part order and the values of omitted parts are the ones of the cited
//! specifications.

use crate::css_text::css_words;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Shorthands that give every longhand the same value, or one value per longhand where a
/// missing later value repeats an earlier one.
const REPEATED: &[(&str, &[&str])] = &[
    // CSS Gaps 1 §3: the `rule-*` names set both axes.
    ("rule-break", &["column-rule-break", "row-rule-break"]),
    ("rule-color", &["column-rule-color", "row-rule-color"]),
    ("rule-style", &["column-rule-style", "row-rule-style"]),
    (
        "rule-visibility-items",
        &["column-rule-visibility-items", "row-rule-visibility-items"],
    ),
    ("rule-width", &["column-rule-width", "row-rule-width"]),
    (
        "column-rule-inset-start",
        &[
            "column-rule-inset-cap-start",
            "column-rule-inset-junction-start",
        ],
    ),
    (
        "column-rule-inset-end",
        &[
            "column-rule-inset-cap-end",
            "column-rule-inset-junction-end",
        ],
    ),
    (
        "row-rule-inset-start",
        &["row-rule-inset-cap-start", "row-rule-inset-junction-start"],
    ),
    (
        "row-rule-inset-end",
        &["row-rule-inset-cap-end", "row-rule-inset-junction-end"],
    ),
    (
        "rule-inset-start",
        &[
            "column-rule-inset-cap-start",
            "column-rule-inset-junction-start",
            "row-rule-inset-cap-start",
            "row-rule-inset-junction-start",
        ],
    ),
    (
        "rule-inset-end",
        &[
            "column-rule-inset-cap-end",
            "column-rule-inset-junction-end",
            "row-rule-inset-cap-end",
            "row-rule-inset-junction-end",
        ],
    ),
];

const PAIRS: &[(&str, [&str; 2])] = &[
    // CSS Scroll Snap §6. Keep both sides logical until the writing mode is known.
    (
        "scroll-margin-block",
        ["scroll-margin-block-start", "scroll-margin-block-end"],
    ),
    (
        "scroll-margin-inline",
        ["scroll-margin-inline-start", "scroll-margin-inline-end"],
    ),
    (
        "scroll-padding-block",
        ["scroll-padding-block-start", "scroll-padding-block-end"],
    ),
    (
        "scroll-padding-inline",
        ["scroll-padding-inline-start", "scroll-padding-inline-end"],
    ),
    (
        "contain-intrinsic-size",
        ["contain-intrinsic-width", "contain-intrinsic-height"],
    ),
    (
        "corner-bottom-shape",
        ["corner-bottom-left-shape", "corner-bottom-right-shape"],
    ),
    (
        "corner-left-shape",
        ["corner-top-left-shape", "corner-bottom-left-shape"],
    ),
    (
        "corner-right-shape",
        ["corner-top-right-shape", "corner-bottom-right-shape"],
    ),
    (
        "corner-top-shape",
        ["corner-top-left-shape", "corner-top-right-shape"],
    ),
    (
        "corner-block-start-shape",
        ["corner-start-start-shape", "corner-start-end-shape"],
    ),
    (
        "corner-block-end-shape",
        ["corner-end-start-shape", "corner-end-end-shape"],
    ),
    (
        "corner-inline-start-shape",
        ["corner-start-start-shape", "corner-end-start-shape"],
    ),
    (
        "corner-inline-end-shape",
        ["corner-start-end-shape", "corner-end-end-shape"],
    ),
    (
        "column-rule-inset-cap",
        ["column-rule-inset-cap-start", "column-rule-inset-cap-end"],
    ),
    (
        "column-rule-inset-junction",
        [
            "column-rule-inset-junction-start",
            "column-rule-inset-junction-end",
        ],
    ),
    (
        "row-rule-inset-cap",
        ["row-rule-inset-cap-start", "row-rule-inset-cap-end"],
    ),
    (
        "row-rule-inset-junction",
        [
            "row-rule-inset-junction-start",
            "row-rule-inset-junction-end",
        ],
    ),
];

const CORNERS: &[&str] = &[
    "corner-top-left-shape",
    "corner-top-right-shape",
    "corner-bottom-right-shape",
    "corner-bottom-left-shape",
];

const CORNER_RADII: &[&str] = &[
    "border-top-left-radius",
    "border-top-right-radius",
    "border-bottom-right-radius",
    "border-bottom-left-radius",
];

/// CSS Borders 4 `corner-*`: `<radius> || <corner-shape>` for the named corners. The radii come
/// first in the target list, then the shapes, both in the corner order of the value.
const CORNER_SETS: &[(&str, &[&str])] = &[
    (
        "corner",
        &[
            "border-top-left-radius",
            "border-top-right-radius",
            "border-bottom-right-radius",
            "border-bottom-left-radius",
            "corner-top-left-shape",
            "corner-top-right-shape",
            "corner-bottom-right-shape",
            "corner-bottom-left-shape",
        ],
    ),
    (
        "corner-top",
        &[
            "border-top-left-radius",
            "border-top-right-radius",
            "corner-top-left-shape",
            "corner-top-right-shape",
        ],
    ),
    (
        "corner-bottom",
        &[
            "border-bottom-left-radius",
            "border-bottom-right-radius",
            "corner-bottom-left-shape",
            "corner-bottom-right-shape",
        ],
    ),
    (
        "corner-left",
        &[
            "border-top-left-radius",
            "border-bottom-left-radius",
            "corner-top-left-shape",
            "corner-bottom-left-shape",
        ],
    ),
    (
        "corner-right",
        &[
            "border-top-right-radius",
            "border-bottom-right-radius",
            "corner-top-right-shape",
            "corner-bottom-right-shape",
        ],
    ),
    (
        "corner-block-start",
        &[
            "border-start-start-radius",
            "border-start-end-radius",
            "corner-start-start-shape",
            "corner-start-end-shape",
        ],
    ),
    (
        "corner-block-end",
        &[
            "border-end-start-radius",
            "border-end-end-radius",
            "corner-end-start-shape",
            "corner-end-end-shape",
        ],
    ),
    (
        "corner-inline-start",
        &[
            "border-start-start-radius",
            "border-end-start-radius",
            "corner-start-start-shape",
            "corner-end-start-shape",
        ],
    ),
    (
        "corner-inline-end",
        &[
            "border-start-end-radius",
            "border-end-end-radius",
            "corner-start-end-shape",
            "corner-end-end-shape",
        ],
    ),
    (
        "corner-top-left",
        &["border-top-left-radius", "corner-top-left-shape"],
    ),
    (
        "corner-top-right",
        &["border-top-right-radius", "corner-top-right-shape"],
    ),
    (
        "corner-bottom-right",
        &["border-bottom-right-radius", "corner-bottom-right-shape"],
    ),
    (
        "corner-bottom-left",
        &["border-bottom-left-radius", "corner-bottom-left-shape"],
    ),
    (
        "corner-start-start",
        &["border-start-start-radius", "corner-start-start-shape"],
    ),
    (
        "corner-start-end",
        &["border-start-end-radius", "corner-start-end-shape"],
    ),
    (
        "corner-end-start",
        &["border-end-start-radius", "corner-end-start-shape"],
    ),
    (
        "corner-end-end",
        &["border-end-end-radius", "corner-end-end-shape"],
    ),
];

const OTHER: &[(&str, &[&str])] = &[
    ("border-radius", CORNER_RADII),
    ("caret", &["caret-color", "caret-shape"]),
    ("column-rule", COLUMN_RULE),
    ("row-rule", ROW_RULE),
    (
        "rule",
        &[
            "column-rule-width",
            "column-rule-style",
            "column-rule-color",
            "row-rule-width",
            "row-rule-style",
            "row-rule-color",
        ],
    ),
    ("column-rule-inset", COLUMN_INSET),
    ("row-rule-inset", ROW_INSET),
    (
        "rule-inset",
        &[
            "column-rule-inset-cap-start",
            "column-rule-inset-cap-end",
            "column-rule-inset-junction-start",
            "column-rule-inset-junction-end",
            "row-rule-inset-cap-start",
            "row-rule-inset-cap-end",
            "row-rule-inset-junction-start",
            "row-rule-inset-junction-end",
        ],
    ),
    (
        "rule-inset-cap",
        &[
            "column-rule-inset-cap-start",
            "column-rule-inset-cap-end",
            "row-rule-inset-cap-start",
            "row-rule-inset-cap-end",
        ],
    ),
    (
        "rule-inset-junction",
        &[
            "column-rule-inset-junction-start",
            "column-rule-inset-junction-end",
            "row-rule-inset-junction-start",
            "row-rule-inset-junction-end",
        ],
    ),
    ("corner-shape", CORNERS),
    (
        "scroll-padding",
        &[
            "scroll-padding-top",
            "scroll-padding-right",
            "scroll-padding-bottom",
            "scroll-padding-left",
        ],
    ),
    (
        "scroll-margin",
        &[
            "scroll-margin-top",
            "scroll-margin-right",
            "scroll-margin-bottom",
            "scroll-margin-left",
        ],
    ),
    (
        "position-try",
        &["position-try-order", "position-try-fallbacks"],
    ),
    ("font-synthesis", FONT_SYNTHESIS),
    ("offset", OFFSET),
    ("text-box", &["text-box-trim", "text-box-edge"]),
    (
        "text-emphasis",
        &["text-emphasis-style", "text-emphasis-color"],
    ),
    (
        "-webkit-text-stroke",
        &["-webkit-text-stroke-width", "-webkit-text-stroke-color"],
    ),
];

const COLUMN_RULE: &[&str] = &[
    "column-rule-width",
    "column-rule-style",
    "column-rule-color",
];
const ROW_RULE: &[&str] = &["row-rule-width", "row-rule-style", "row-rule-color"];
const COLUMN_INSET: &[&str] = &[
    "column-rule-inset-cap-start",
    "column-rule-inset-cap-end",
    "column-rule-inset-junction-start",
    "column-rule-inset-junction-end",
];
const ROW_INSET: &[&str] = &[
    "row-rule-inset-cap-start",
    "row-rule-inset-cap-end",
    "row-rule-inset-junction-start",
    "row-rule-inset-junction-end",
];
const FONT_SYNTHESIS: &[&str] = &[
    "font-synthesis-weight",
    "font-synthesis-style",
    "font-synthesis-small-caps",
    "font-synthesis-position",
];

const OFFSET: &[&str] = &[
    "offset-position",
    "offset-path",
    "offset-distance",
    "offset-rotate",
    "offset-anchor",
];

/// The longhands a shorthand of the simple styles writes.
pub fn targets(name: &str) -> Option<&'static [&'static str]> {
    static TARGETS: LazyLock<HashMap<&str, &[&str]>> = LazyLock::new(|| {
        let pairs = PAIRS
            .iter()
            .map(|(name, targets)| (*name, targets.as_slice()));
        let lists = REPEATED.iter().chain(OTHER).chain(CORNER_SETS).copied();
        pairs.chain(lists).collect()
    });
    TARGETS.get(name).copied()
}

/// One longhand of a shorthand: the written value, or `None` for the longhand's initial
/// value, which the shorthand resets.
pub type Part = (&'static str, Option<String>);

/// Splits a shorthand value without `var()` or a CSS-wide keyword. `None` when the value
/// does not match the shorthand's grammar.
pub fn expand(name: &str, value: &str) -> Option<Vec<Part>> {
    let targets = targets(name)?;
    let words = css_words(value);
    let all = |values: &[&str]| -> Vec<Part> {
        targets
            .iter()
            .zip(values)
            .map(|(target, value)| (*target, Some((*value).to_owned())))
            .collect()
    };
    if REPEATED.iter().any(|(shorthand, _)| *shorthand == name) {
        let same = vec![value; targets.len()];
        return Some(all(&same));
    }
    if CORNER_SETS.iter().any(|(shorthand, _)| *shorthand == name) {
        return corner_set(targets, value);
    }
    match name {
        // A list has one divider per gap. Its commas and repeats never parse as one.
        "column-rule" | "row-rule" | "rule" => {
            let parts = crate::border_parts::parse_border_parts(value)?;
            Some(
                targets
                    .iter()
                    .zip([parts.width, parts.style, parts.color].into_iter().cycle())
                    .map(|(target, part)| (*target, part.map(str::to_owned)))
                    .collect(),
            )
        }
        // CSS Gaps 1: a missing junction copies the cap, a missing end copies its start.
        "column-rule-inset" | "row-rule-inset" | "rule-inset" => {
            let (cap, junction) = match value.split_once('/') {
                Some((cap, junction)) => (pair(cap)?, pair(junction)?),
                None => (pair(value)?, pair(value)?),
            };
            let values = [cap[0], cap[1], junction[0], junction[1]].repeat(2);
            Some(all(&values))
        }
        "rule-inset-cap" | "rule-inset-junction" => Some(all(&pair(value)?.repeat(2))),
        "caret" => caret(targets, &words),
        "contain-intrinsic-size" => {
            let sizes = contained_sizes(&words)?;
            let (width, height) = match sizes.as_slice() {
                [both] => (both, both),
                [width, height] => (width, height),
                _ => return None,
            };
            Some(all(&[width, height]))
        }
        "border-radius" => {
            let spaced = value.replace('/', " / ");
            let corners = corner_radii(&css_words(&spaced), targets.len())?;
            Some(
                targets
                    .iter()
                    .copied()
                    .zip(corners.into_iter().map(Some))
                    .collect(),
            )
        }
        // The value order and repetition are those of `border-radius`, and of `padding` for
        // the scroll insets (CSS Scroll Snap 1 §6.1 and §6.2).
        "corner-shape" | "scroll-padding" | "scroll-margin" => {
            let [a, b, c, d] = match words.as_slice() {
                [a] => [a, a, a, a],
                [a, b] => [a, b, a, b],
                [a, b, c] => [a, b, c, b],
                [a, b, c, d] => [a, b, c, d],
                _ => return None,
            };
            Some(all(&[a, b, c, d]))
        }
        "position-try" => Some(position_try(targets, value)),
        "font-synthesis" => font_synthesis(targets, &words),
        "offset" => offset(targets, value),
        "text-box" => {
            let (trim, edge) = text_box(value, &words)?;
            Some(all(&[&trim, &edge]))
        }
        "text-emphasis" | "-webkit-text-stroke" => text_and_color(targets, &words),
        _ => Some(all(&pair(value)?)),
    }
}

/// CSS UI 4 §5.5: the parts in any order. The blinking is not in a picture at rest.
fn caret(targets: &[&'static str], words: &[&str]) -> Option<Vec<Part>> {
    let (mut color, mut shape, mut animation) = (None, None, None);
    for word in words {
        let part = match word.to_ascii_lowercase().as_str() {
            // Each part has its own `auto`, and it is the initial value of each.
            "auto" => continue,
            "bar" | "block" | "underscore" => &mut shape,
            "manual" => &mut animation,
            _ => &mut color,
        };
        if part.replace((*word).to_owned()).is_some() {
            return None;
        }
    }
    Some(targets.iter().copied().zip([color, shape]).collect())
}

/// The sizes of `contain-intrinsic-size`, each with the `auto` before it.
fn contained_sizes(words: &[&str]) -> Option<Vec<String>> {
    let mut sizes = Vec::new();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        sizes.push(if word.eq_ignore_ascii_case("auto") {
            format!("auto {}", words.next()?)
        } else {
            (*word).to_owned()
        });
    }
    Some(sizes)
}

/// CSS Anchor Positioning 1 §5.4: `<'position-try-order'>? <'position-try-fallbacks'>`.
fn position_try(targets: &[&'static str], value: &str) -> Vec<Part> {
    let value = value.trim();
    let (order, fallbacks) = match value.split_once(char::is_whitespace) {
        Some((first, rest))
            if matches!(
                first.to_ascii_lowercase().as_str(),
                "normal" | "most-width" | "most-height" | "most-block-size" | "most-inline-size"
            ) =>
        {
            (Some(first.to_owned()), rest.trim())
        }
        Some(_) | None => (None, value),
    };
    targets
        .iter()
        .copied()
        .zip([order, Some(fallbacks.to_owned())])
        .collect()
}

/// The trim and the edge of `text-box`. CSS Inline 3 §5.3: a value without a trim trims both
/// edges.
fn text_box(value: &str, words: &[&str]) -> Option<(String, String)> {
    if value.trim().eq_ignore_ascii_case("normal") {
        return Some(("none".to_owned(), "auto".to_owned()));
    }
    let (trim, edge): (Vec<&str>, Vec<&str>) = words.iter().partition(|word| {
        let lower = word.to_ascii_lowercase();
        lower == "none" || lower.starts_with("trim-")
    });
    let trim = match trim.as_slice() {
        [] if !edge.is_empty() => "trim-both",
        [one] => one,
        _ => return None,
    };
    let edge = if edge.is_empty() {
        "auto".to_owned()
    } else {
        edge.join(" ")
    };
    Some((trim.to_owned(), edge))
}

/// The color in any place, and the other words together.
fn text_and_color(targets: &[&'static str], words: &[&str]) -> Option<Vec<Part>> {
    let (color, rest): (Vec<&str>, Vec<&str>) = words
        .iter()
        .partition(|word| crate::value::color_like(word));
    if color.len() > 1 || (color.is_empty() && rest.is_empty()) {
        return None;
    }
    let rest = (!rest.is_empty()).then(|| rest.join(" "));
    Some(
        targets
            .iter()
            .copied()
            .zip([rest, color.first().map(|color| (*color).to_owned())])
            .collect(),
    )
}

/// Splits `<radius>{1,n} [ / <radius>{1,n} ]? || <corner-shape>{1,n}` for `n` corners. Chrome
/// for Testing 161 resets an omitted part, and reads two radii of a single corner as its
/// horizontal and vertical radius.
fn corner_set(targets: &[&'static str], value: &str) -> Option<Vec<Part>> {
    let count = targets.len() / 2;
    let spaced = value.replace('/', " / ");
    let words = css_words(&spaced);
    let first = words.iter().position(|word| !is_corner_shape(word));
    let (shapes, radii): (Vec<&str>, Vec<&str>) = words
        .iter()
        .copied()
        .partition(|word| is_corner_shape(word));
    // The radii are one run of words, before or after the shapes.
    if let Some(start) = first
        && words[start..start + radii.len()]
            .iter()
            .any(|word| is_corner_shape(word))
    {
        return None;
    }
    let mut parts: Vec<Option<String>> = vec![None; targets.len()];
    if !radii.is_empty() {
        for (part, radius) in parts.iter_mut().zip(corner_radii(&radii, count)?) {
            *part = Some(radius);
        }
    }
    if !shapes.is_empty() {
        for (corner, shape) in repeated(&shapes, count)?.into_iter().enumerate() {
            parts[count + corner] = Some(shape.to_owned());
        }
    }
    Some(targets.iter().copied().zip(parts).collect())
}

/// `<radius>{1,n} [ / <radius>{1,n} ]?` for `n` corners: the text of each corner, with a
/// second radius where the vertical one differs.
fn corner_radii(words: &[&str], count: usize) -> Option<Vec<String>> {
    let (horizontal, vertical) = match words.iter().position(|word| *word == "/") {
        Some(at) => (&words[..at], repeated(&words[at + 1..], count)?),
        None if count == 1 && words.len() == 2 => (&words[..1], vec![words[1]]),
        None => (words, repeated(words, count)?),
    };
    let corners = repeated(horizontal, count)?.into_iter().zip(vertical);
    let text = |(x, y): (&str, &str)| {
        if x == y {
            x.to_owned()
        } else {
            format!("{x} {y}")
        }
    };
    Some(corners.map(text).collect())
}

fn is_corner_shape(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "round" | "scoop" | "bevel" | "notch" | "square" | "squircle"
    ) || lower.starts_with("superellipse(")
}

/// One value for each of one, two or four corners, repeated as `border-radius` repeats them.
fn repeated<'a>(words: &[&'a str], count: usize) -> Option<Vec<&'a str>> {
    if words.is_empty() || words.len() > count || words.contains(&"/") {
        return None;
    }
    (0..count)
        .map(|corner| {
            let opposite = corner.checked_sub(2).and_then(|index| words.get(index));
            words.get(corner).or(opposite).or(words.first()).copied()
        })
        .collect()
}

fn pair(value: &str) -> Option<[&str; 2]> {
    match css_words(value).as_slice() {
        [both] => Some([both, both]),
        [start, end] => Some([start, end]),
        _ => None,
    }
}

/// CSS Fonts 4 §5.6: the listed parts are `auto` and the others `none`.
fn font_synthesis(targets: &'static [&'static str], words: &[&str]) -> Option<Vec<Part>> {
    let mut values = ["none"; 4];
    let lower: Vec<String> = words.iter().map(|word| word.to_ascii_lowercase()).collect();
    if lower.is_empty() {
        return None;
    }
    if lower != ["none"] {
        for word in &lower {
            let (index, value) = match word.as_str() {
                "weight" => (0, "auto"),
                "style" => (1, "auto"),
                "oblique-only" => (1, "oblique-only"),
                "small-caps" => (2, "auto"),
                "position" => (3, "auto"),
                _ => return None,
            };
            if values[index] != "none" {
                return None;
            }
            values[index] = value;
        }
    }
    Some(
        targets
            .iter()
            .zip(values)
            .map(|(target, value)| (*target, Some(value.to_owned())))
            .collect(),
    )
}

/// The text a shorthand of this module gives one of its longhands. `None` while the value
/// holds a `var()` or does not match the grammar.
pub fn longhand_text(shorthand: &str, value: &str, css_property: &str) -> Option<String> {
    let covered = targets(shorthand)?.contains(&css_property);
    if !covered || value.to_ascii_lowercase().contains("var(") {
        return None;
    }
    if let Some(keyword) = crate::css_text::css_wide_keyword(value) {
        return Some(keyword.to_owned());
    }
    let (_, part) = expand(shorthand, value)?
        .into_iter()
        .find(|(longhand, _)| *longhand == css_property)?;
    part.or_else(|| Some(crate::property_values::facts(css_property)?.initial.clone()))
}

/// Motion Path 1 §2.6:
/// `[ <offset-position>? [ <offset-path> [ <offset-distance> || <offset-rotate> ]? ]? ]!
/// [ / <offset-anchor> ]?`.
fn offset(targets: &[&'static str], value: &str) -> Option<Vec<Part>> {
    let accepts = |property: &str, value: &str| {
        crate::grammar::validate_value(property, value) == crate::grammar::GrammarVerdict::Valid
    };
    let (main, anchor) = split_slash(value)?;
    if anchor.is_some_and(|anchor| !accepts("offset-anchor", anchor)) {
        return None;
    }
    // The path is one word, or a shape and its box as two.
    let words = css_words(main);
    let path = (0..words.len()).find_map(|start| {
        [2, 1].into_iter().find_map(|count| {
            let text = words.get(start..start + count)?.join(" ");
            accepts("offset-path", &text).then_some((start, start + count, text))
        })
    });
    let (position, path, rest) = match path {
        Some((start, end, path)) => (&words[..start], Some(path), &words[end..]),
        None => (words.as_slice(), None, [].as_slice()),
    };
    let position = (!position.is_empty()).then(|| position.join(" "));
    if position
        .as_deref()
        .is_some_and(|position| !accepts("offset-position", position))
        || position.is_none() && path.is_none()
    {
        return None;
    }
    let mut distance = None;
    let mut rotate: Vec<&str> = Vec::new();
    for (index, word) in rest.iter().enumerate() {
        if accepts("offset-distance", word) && !math_angle(word) {
            if word.ends_with(')') && crate::value::length(word).is_none() {
                return None;
            }
            // The two words of a rotation stay together.
            let between = index > 0 && index + 1 < rest.len();
            if between || distance.replace((*word).to_owned()).is_some() {
                return None;
            }
        } else {
            rotate.push(word);
        }
    }
    let rotate = (!rotate.is_empty()).then(|| rotate.join(" "));
    if rotate
        .as_deref()
        .is_some_and(|rotate| !accepts("offset-rotate", rotate))
    {
        return None;
    }
    let parts = [position, path, distance, rotate, anchor.map(str::to_owned)];
    Some(targets.iter().copied().zip(parts).collect())
}

/// The grammar matcher does not tell the type of a math function.
fn math_angle(word: &str) -> bool {
    crate::value::angle_degrees_public(word).is_some()
}

/// The text before and after a top-level `/`. `None` when there is more than one, or when a
/// side is empty.
fn split_slash(value: &str) -> Option<(&str, Option<&str>)> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut slash = None;
    for (index, c) in value.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
        } else {
            match c {
                '"' | '\'' => quote = Some(c),
                '(' => depth += 1,
                ')' => depth = depth.checked_sub(1)?,
                '/' if depth == 0 && slash.replace(index).is_some() => return None,
                _ => {}
            }
        }
    }
    let Some(slash) = slash else {
        return Some((value.trim(), None));
    };
    let (before, after) = (value[..slash].trim(), value[slash + 1..].trim());
    (!before.is_empty() && !after.is_empty()).then_some((before, Some(after)))
}

#[cfg(test)]
mod tests;
