//! CSS shorthands of the simple styles.
//!
//! A shorthand writes every longhand it names, so its parts have to join the cascade one by
//! one. The part order and the values of omitted parts are the ones of the cited
//! specifications.

use crate::css_text::css_words;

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
    if let Some((_, targets)) = REPEATED
        .iter()
        .chain(OTHER)
        .chain(CORNER_SETS)
        .find(|(shorthand, _)| *shorthand == name)
    {
        return Some(targets);
    }
    PAIRS
        .iter()
        .find(|(shorthand, _)| *shorthand == name)
        .map(|(_, targets)| targets.as_slice())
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
mod tests {
    use super::*;

    fn parts(name: &str, value: &str) -> Vec<String> {
        expand(name, value)
            .unwrap_or_default()
            .into_iter()
            .map(|(name, value)| format!("{name}: {}", value.as_deref().unwrap_or("initial")))
            .collect()
    }

    #[test]
    fn every_target_is_a_simple_longhand_of_the_same_spec_shorthand() {
        for name in REPEATED
            .iter()
            .chain(OTHER)
            .map(|(name, _)| *name)
            .chain(PAIRS.iter().map(|(name, _)| *name))
        {
            for target in targets(name).unwrap() {
                assert!(
                    crate::simple::property(target).is_some()
                        || crate::corner_radius::vertical(target).is_some()
                        || crate::simple::logical_corner_shape(target).is_some()
                        || crate::motion::CSS_PROPERTIES.contains(target),
                    "{name}: {target}"
                );
            }
            assert!(crate::simple::property(name).is_none(), "{name}");
        }
    }

    // CSS UI 4 §5.5.
    #[test]
    fn caret_splits_into_its_color_and_shape() {
        let split = |value: &str| {
            expand("caret", value).map(|parts| {
                parts
                    .into_iter()
                    .map(|(_, part)| part.unwrap_or_else(|| "-".into()))
                    .collect::<Vec<_>>()
            })
        };
        let words = |a: &str, b: &str| Some(vec![a.to_owned(), b.to_owned()]);
        assert_eq!(split("red"), words("red", "-"));
        assert_eq!(split("block rgb(1 2 3)"), words("rgb(1 2 3)", "block"));
        assert_eq!(split("auto underscore manual"), words("-", "underscore"));
        assert_eq!(split("auto"), words("-", "-"));
        assert_eq!(split("bar block"), None);
    }

    // Specified values of Chromium 161.
    #[test]
    fn offset_splits_as_the_browser_does() {
        let path = "path(\"M 0 0 L 200 0\")";
        let split = |value: &str| {
            expand("offset", value).map(|parts| {
                parts
                    .into_iter()
                    .map(|(_, part)| part.unwrap_or_else(|| "-".into()))
                    .collect::<Vec<_>>()
                    .join(" ; ")
            })
        };
        for (value, expected) in [
            ("none", "- ; none ; - ; - ; -"),
            (path, "- ; PATH ; - ; - ; -"),
            ("PATH 50%", "- ; PATH ; 50% ; - ; -"),
            ("PATH 50% 45deg", "- ; PATH ; 50% ; 45deg ; -"),
            (
                "PATH reverse 45deg 20px",
                "- ; PATH ; 20px ; reverse 45deg ; -",
            ),
            ("PATH auto 0", "- ; PATH ; 0 ; auto ; -"),
            (
                "PATH calc(10px + 5%) calc(1turn / 4)",
                "- ; PATH ; calc(10px + 5%) ; calc(1turn / 4) ; -",
            ),
            ("PATH 50%/center", "- ; PATH ; 50% ; - ; center"),
            ("10px 20px", "10px 20px ; - ; - ; - ; -"),
            ("10px 20px / 5px 6px", "10px 20px ; - ; - ; - ; 5px 6px"),
            ("auto none", "auto ; none ; - ; - ; -"),
            (
                "left bottom ray(45deg) 10%",
                "left bottom ; ray(45deg) ; 10% ; - ; -",
            ),
            (
                "padding-box circle(50px) 10%",
                "- ; padding-box circle(50px) ; 10% ; - ; -",
            ),
            (
                "5px url(#a) 5px reverse",
                "5px ; url(#a) ; 5px ; reverse ; -",
            ),
        ] {
            assert_eq!(
                split(&value.replace("PATH", path)),
                Some(expected.replace("PATH", path)),
                "{value}"
            );
        }
        for invalid in [
            "PATH 45deg 45deg",
            "PATH 1px 2px",
            "PATH reverse 5px 45deg",
            "/ 5px",
            "path(\"\")",
            "path(evenodd, \"M 0 0\")",
            "50% 45deg",
        ] {
            assert!(split(&invalid.replace("PATH", path)).is_none(), "{invalid}");
        }
        assert_eq!(
            longhand_text("offset", "10px 20px", "offset-anchor").as_deref(),
            Some("auto")
        );
        assert_eq!(
            longhand_text("offset", "inherit", "offset-path").as_deref(),
            Some("inherit")
        );
        assert!(longhand_text("offset", "var(--o)", "offset-path").is_none());
    }

    #[test]
    fn omitted_parts_follow_the_specifications() {
        assert_eq!(
            parts("column-rule", "solid red"),
            [
                "column-rule-width: initial",
                "column-rule-style: solid",
                "column-rule-color: red"
            ]
        );
        assert!(expand("column-rule", "1px solid red, 2px dotted blue").is_none());
        assert_eq!(
            parts("column-rule-inset", "1px 2px / 3px"),
            [
                "column-rule-inset-cap-start: 1px",
                "column-rule-inset-cap-end: 2px",
                "column-rule-inset-junction-start: 3px",
                "column-rule-inset-junction-end: 3px"
            ]
        );
        assert_eq!(
            parts("text-box", "cap alphabetic"),
            ["text-box-trim: trim-both", "text-box-edge: cap alphabetic"]
        );
        assert_eq!(
            parts("text-box", "trim-start"),
            ["text-box-trim: trim-start", "text-box-edge: auto"]
        );
        assert_eq!(
            parts("font-synthesis", "style small-caps"),
            [
                "font-synthesis-weight: none",
                "font-synthesis-style: auto",
                "font-synthesis-small-caps: auto",
                "font-synthesis-position: none"
            ]
        );
        assert_eq!(
            parts("contain-intrinsic-size", "auto 10px 20px"),
            [
                "contain-intrinsic-width: auto 10px",
                "contain-intrinsic-height: 20px"
            ]
        );
        assert_eq!(
            parts("-webkit-text-stroke", "2px"),
            [
                "-webkit-text-stroke-width: 2px",
                "-webkit-text-stroke-color: initial"
            ]
        );
        assert_eq!(
            parts("corner-shape", "round bevel")[3],
            "corner-bottom-left-shape: bevel"
        );
        assert!(expand("font-synthesis", "style oblique-only").is_none());
        assert_eq!(
            parts("position-try", "most-width flip-block, top"),
            [
                "position-try-order: most-width",
                "position-try-fallbacks: flip-block, top"
            ]
        );
        assert_eq!(
            parts("position-try", "flip-inline"),
            [
                "position-try-order: initial",
                "position-try-fallbacks: flip-inline"
            ]
        );
        assert_eq!(
            parts("corner-inline-start-shape", "bevel scoop"),
            [
                "corner-start-start-shape: bevel",
                "corner-end-start-shape: scoop"
            ]
        );
    }

    /// The longhands that Chrome for Testing 161.0.8219.4 lists for each declaration.
    #[test]
    fn corner_shorthands_write_radii_and_shapes() {
        assert_eq!(
            parts("corner", "10px 20px / 5px bevel round"),
            [
                "border-top-left-radius: 10px 5px",
                "border-top-right-radius: 20px 5px",
                "border-bottom-right-radius: 10px 5px",
                "border-bottom-left-radius: 20px 5px",
                "corner-top-left-shape: bevel",
                "corner-top-right-shape: round",
                "corner-bottom-right-shape: bevel",
                "corner-bottom-left-shape: round"
            ]
        );
        assert_eq!(
            parts("corner-top-left", "squircle 10px 20px"),
            [
                "border-top-left-radius: 10px 20px",
                "corner-top-left-shape: squircle"
            ]
        );
        assert_eq!(
            parts("corner-top", "10px"),
            [
                "border-top-left-radius: 10px",
                "border-top-right-radius: 10px",
                "corner-top-left-shape: initial",
                "corner-top-right-shape: initial"
            ]
        );
        assert_eq!(
            parts("corner-inline-end", "4px 8px bevel round"),
            [
                "border-start-end-radius: 4px",
                "border-end-end-radius: 8px",
                "corner-start-end-shape: bevel",
                "corner-end-end-shape: round"
            ]
        );
        for (name, value) in [
            ("corner", "10px bevel 20px"),
            ("corner-top", "1px 2px 3px"),
            ("corner", "/ 2px"),
        ] {
            assert!(expand(name, value).is_none(), "{name}: {value}");
        }
    }

    #[test]
    fn a_compiled_corner_rule_reaches_the_cascade() {
        let css = ".card{corner-top:8px bevel}.tag{corner-block-gap:1px}".to_owned();
        let file = crate::StylesheetFile::parse("dist/site.css", css).expect("stylesheet");
        let table = crate::cascade::parse_file(&file).model;
        let written: Vec<_> = table
            .rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .flat_map(|declaration| &declaration.longhands)
            .map(|longhand| longhand.css_property.as_str())
            .collect();
        assert_eq!(
            written,
            [
                "border-top-left-radius",
                "border-top-right-radius",
                "corner-top-left-shape",
                "corner-top-right-shape"
            ]
        );
    }

    #[test]
    fn logical_corner_shapes_share_the_physical_grammar() {
        assert_eq!(
            crate::cascade::typed_value("corner-end-end-shape", "superellipse(3)"),
            dui_core::source_model::StyleValue::Number { value: 3.0 }
        );
        assert_eq!(
            crate::simple::logical_corner_shape("corner-start-end-shape"),
            Some("corner-top-right-shape")
        );
        assert_eq!(
            crate::simple::logical_corner_shape("corner-top-shape"),
            None
        );
    }
}
