//! CSS shorthands of the simple styles.
//!
//! A shorthand writes every longhand it names, so its parts have to join the cascade one by
//! one. The part order and the values of omitted parts are the ones of the cited
//! specifications.

use crate::cascade::css_words;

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

const OTHER: &[(&str, &[&str])] = &[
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

/// The longhands a shorthand of the simple styles writes.
pub fn targets(name: &str) -> Option<&'static [&'static str]> {
    if let Some((_, targets)) = REPEATED
        .iter()
        .chain(OTHER)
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
    match name {
        // A list has one divider per gap. Its commas and repeats never parse as one.
        "column-rule" | "row-rule" | "rule" => {
            let parts = crate::cascade::parse_border_parts(value)?;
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
        "contain-intrinsic-size" => {
            let mut sizes: Vec<String> = Vec::new();
            let mut words = words.into_iter();
            while let Some(word) = words.next() {
                sizes.push(if word.eq_ignore_ascii_case("auto") {
                    format!("auto {}", words.next()?)
                } else {
                    word.to_owned()
                });
            }
            let (width, height) = match sizes.as_slice() {
                [both] => (both, both),
                [width, height] => (width, height),
                _ => return None,
            };
            Some(all(&[width, height]))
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
        // CSS Anchor Positioning 1 §5.4: `<'position-try-order'>? <'position-try-fallbacks'>`.
        "position-try" => {
            let value = value.trim();
            let (order, fallbacks) = match value.split_once(char::is_whitespace) {
                Some((first, rest))
                    if matches!(
                        first.to_ascii_lowercase().as_str(),
                        "normal"
                            | "most-width"
                            | "most-height"
                            | "most-block-size"
                            | "most-inline-size"
                    ) =>
                {
                    (Some(first.to_owned()), rest.trim())
                }
                Some(_) | None => (None, value),
            };
            Some(
                targets
                    .iter()
                    .copied()
                    .zip([order, Some(fallbacks.to_owned())])
                    .collect(),
            )
        }
        "font-synthesis" => font_synthesis(targets, &words),
        // CSS Inline 3 §5.3: a value without a trim trims both edges.
        "text-box" => {
            if value.trim().eq_ignore_ascii_case("normal") {
                return Some(all(&["none", "auto"]));
            }
            let (trim, edge): (Vec<&str>, Vec<&str>) = words.into_iter().partition(|word| {
                let lower = word.to_ascii_lowercase();
                lower == "none" || lower.starts_with("trim-")
            });
            let trim = match trim.as_slice() {
                [] if !edge.is_empty() => "trim-both",
                [one] => one,
                _ => return None,
            };
            let edge = edge.join(" ");
            Some(all(&[trim, if edge.is_empty() { "auto" } else { &edge }]))
        }
        "text-emphasis" | "-webkit-text-stroke" => {
            let (color, rest): (Vec<&str>, Vec<&str>) = words
                .into_iter()
                .partition(|word| crate::cascade::color_like(word));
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
        _ => Some(all(&pair(value)?)),
    }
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
                        || crate::simple::logical_corner_shape(target).is_some(),
                    "{name}: {target}"
                );
            }
            assert!(crate::simple::property(name).is_none(), "{name}");
        }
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
