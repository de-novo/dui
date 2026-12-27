//! Legacy property spellings that a CSS engine parses as a standard property.
//!
//! Names come from the `legacyAliasOf` facts in `css-property-values.v1.json` and from
//! Chromium 161: each spelling here was assigned through `CSSStyleDeclaration` and
//! serialized (or, for the writing-mode family, computed) as the standard property on the
//! right. Such a declaration takes part in the cascade as the standard property, in the
//! same declaration order.
//!
//! A few spellings keep an older value space. [`standard_declaration`] rewrites those
//! values, because the same text would mean something else under the standard name.

use std::borrow::Cow;

pub const LEGACY_NAME_ALIASES: &[(&str, &str)] = &[
    ("-webkit-align-content", "align-content"),
    ("-webkit-align-items", "align-items"),
    ("-webkit-align-self", "align-self"),
    ("-webkit-animation", "animation"),
    ("-webkit-animation-delay", "animation-delay"),
    ("-webkit-animation-direction", "animation-direction"),
    ("-webkit-animation-duration", "animation-duration"),
    ("-webkit-animation-fill-mode", "animation-fill-mode"),
    (
        "-webkit-animation-iteration-count",
        "animation-iteration-count",
    ),
    ("-webkit-animation-name", "animation-name"),
    ("-webkit-animation-play-state", "animation-play-state"),
    (
        "-webkit-animation-timing-function",
        "animation-timing-function",
    ),
    ("-webkit-appearance", "appearance"),
    ("-webkit-backface-visibility", "backface-visibility"),
    ("-webkit-background-clip", "background-clip"),
    ("-webkit-background-origin", "background-origin"),
    ("-webkit-background-size", "background-size"),
    ("-webkit-border-after", "border-block-end"),
    ("-webkit-border-after-color", "border-block-end-color"),
    ("-webkit-border-after-style", "border-block-end-style"),
    ("-webkit-border-after-width", "border-block-end-width"),
    ("-webkit-border-before", "border-block-start"),
    ("-webkit-border-before-color", "border-block-start-color"),
    ("-webkit-border-before-style", "border-block-start-style"),
    ("-webkit-border-before-width", "border-block-start-width"),
    (
        "-webkit-border-bottom-left-radius",
        "border-bottom-left-radius",
    ),
    (
        "-webkit-border-bottom-right-radius",
        "border-bottom-right-radius",
    ),
    ("-webkit-border-end", "border-inline-end"),
    ("-webkit-border-end-color", "border-inline-end-color"),
    ("-webkit-border-end-style", "border-inline-end-style"),
    ("-webkit-border-end-width", "border-inline-end-width"),
    ("-webkit-border-image", "border-image"),
    ("-webkit-border-radius", "border-radius"),
    ("-webkit-border-start", "border-inline-start"),
    ("-webkit-border-start-color", "border-inline-start-color"),
    ("-webkit-border-start-style", "border-inline-start-style"),
    ("-webkit-border-start-width", "border-inline-start-width"),
    ("-webkit-border-top-left-radius", "border-top-left-radius"),
    ("-webkit-border-top-right-radius", "border-top-right-radius"),
    ("-webkit-box-decoration-break", "box-decoration-break"),
    ("-webkit-box-shadow", "box-shadow"),
    ("-webkit-box-sizing", "box-sizing"),
    ("-webkit-clip-path", "clip-path"),
    ("-webkit-column-break-after", "break-after"),
    ("-webkit-column-break-before", "break-before"),
    ("-webkit-column-count", "column-count"),
    ("-webkit-column-gap", "column-gap"),
    ("-webkit-column-rule", "column-rule"),
    ("-webkit-column-rule-color", "column-rule-color"),
    ("-webkit-column-rule-style", "column-rule-style"),
    ("-webkit-column-rule-width", "column-rule-width"),
    ("-webkit-column-span", "column-span"),
    ("-webkit-column-width", "column-width"),
    ("-webkit-columns", "columns"),
    ("-webkit-filter", "filter"),
    ("-webkit-flex", "flex"),
    ("-webkit-flex-basis", "flex-basis"),
    ("-webkit-flex-direction", "flex-direction"),
    ("-webkit-flex-flow", "flex-flow"),
    ("-webkit-flex-grow", "flex-grow"),
    ("-webkit-flex-shrink", "flex-shrink"),
    ("-webkit-flex-wrap", "flex-wrap"),
    ("-webkit-font-feature-settings", "font-feature-settings"),
    ("-webkit-hyphenate-character", "hyphenate-character"),
    ("-webkit-justify-content", "justify-content"),
    ("-webkit-line-break", "line-break"),
    ("-webkit-logical-height", "block-size"),
    ("-webkit-logical-width", "inline-size"),
    ("-webkit-margin-after", "margin-block-end"),
    ("-webkit-margin-before", "margin-block-start"),
    ("-webkit-margin-end", "margin-inline-end"),
    ("-webkit-margin-start", "margin-inline-start"),
    ("-webkit-mask", "mask"),
    ("-webkit-mask-clip", "mask-clip"),
    ("-webkit-mask-composite", "mask-composite"),
    ("-webkit-mask-image", "mask-image"),
    ("-webkit-mask-origin", "mask-origin"),
    ("-webkit-mask-position", "mask-position"),
    ("-webkit-mask-repeat", "mask-repeat"),
    ("-webkit-mask-size", "mask-size"),
    ("-webkit-max-logical-height", "max-block-size"),
    ("-webkit-max-logical-width", "max-inline-size"),
    ("-webkit-min-logical-height", "min-block-size"),
    ("-webkit-min-logical-width", "min-inline-size"),
    ("-webkit-opacity", "opacity"),
    ("-webkit-order", "order"),
    ("-webkit-padding-after", "padding-block-end"),
    ("-webkit-padding-before", "padding-block-start"),
    ("-webkit-padding-end", "padding-inline-end"),
    ("-webkit-padding-start", "padding-inline-start"),
    ("-webkit-perspective", "perspective"),
    ("-webkit-perspective-origin", "perspective-origin"),
    ("-webkit-print-color-adjust", "print-color-adjust"),
    ("-webkit-ruby-position", "ruby-position"),
    ("-webkit-shape-image-threshold", "shape-image-threshold"),
    ("-webkit-shape-margin", "shape-margin"),
    ("-webkit-shape-outside", "shape-outside"),
    ("-webkit-text-combine", "text-combine-upright"),
    ("-webkit-text-emphasis", "text-emphasis"),
    ("-webkit-text-emphasis-color", "text-emphasis-color"),
    ("-webkit-text-emphasis-position", "text-emphasis-position"),
    ("-webkit-text-emphasis-style", "text-emphasis-style"),
    ("-webkit-text-orientation", "text-orientation"),
    ("-webkit-text-size-adjust", "text-size-adjust"),
    ("-webkit-transform", "transform"),
    ("-webkit-transform-origin", "transform-origin"),
    ("-webkit-transform-style", "transform-style"),
    ("-webkit-transition", "transition"),
    ("-webkit-transition-delay", "transition-delay"),
    ("-webkit-transition-duration", "transition-duration"),
    ("-webkit-transition-property", "transition-property"),
    (
        "-webkit-transition-timing-function",
        "transition-timing-function",
    ),
    ("-webkit-user-select", "user-select"),
    ("-webkit-writing-mode", "writing-mode"),
    ("font-stretch", "font-width"),
    // CSS Gaps 1 §2.4. Use the canonical names before testing the
    // shorthand and selecting the longhand winners.
    ("grid-column-gap", "column-gap"),
    ("grid-gap", "gap"),
    ("grid-row-gap", "row-gap"),
    ("page-break-after", "break-after"),
    ("page-break-before", "break-before"),
];

/// Returns the standard property name for a legacy name alias, or `name`.
pub fn canonical_property_name(name: &str) -> &str {
    LEGACY_NAME_ALIASES
        .binary_search_by(|(alias, _)| (*alias).cmp(name))
        .map_or(name, |index| LEGACY_NAME_ALIASES[index].1)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LegacyValue<'a> {
    /// The value under the standard property name.
    Standard(Cow<'a, str>),
    /// Engines accept the value, but no standard value has the same meaning.
    Unsupported(&'static str),
    /// The legacy grammar rejects the value, so the declaration is dropped.
    Invalid,
}

const PENDING: &str = "legacy CSS value depends on var() before it can be read";
const NO_STANDARD: &str = "legacy CSS value has no standard equivalent";

/// Whether a browser drops the declaration (CSS Syntax 3 §5.3). A legacy spelling is
/// checked against its own value space.
pub fn invalid_declaration(name: &str, value: &str) -> bool {
    match standard_declaration(name, value) {
        (name, LegacyValue::Standard(value)) => crate::grammar::invalid_at_parse_time(name, &value),
        (_, LegacyValue::Unsupported(_)) => false,
        (_, LegacyValue::Invalid) => true,
    }
}

/// The standard property and value for one declaration.
pub fn standard_declaration<'n, 'v>(name: &'n str, value: &'v str) -> (&'n str, LegacyValue<'v>) {
    let standard = canonical_property_name(name);
    if standard == name {
        return (name, LegacyValue::Standard(Cow::Borrowed(value)));
    }
    (standard, legacy_value(name, value))
}

fn legacy_value<'a>(name: &str, value: &'a str) -> LegacyValue<'a> {
    use LegacyValue::{Invalid, Standard, Unsupported};
    let same = Standard(Cow::Borrowed(value));
    if crate::css_text::css_wide_keyword(value).is_some() {
        return same;
    }
    let lower = value.trim().to_ascii_lowercase();
    let pending = lower.contains("var(");
    let keywords = |table: &[(&str, &'static str)]| -> LegacyValue<'a> {
        if pending {
            return Unsupported(PENDING);
        }
        table
            .iter()
            .find(|(legacy, _)| *legacy == lower)
            .map_or(Invalid, |(_, standard)| Standard(Cow::Borrowed(*standard)))
    };
    let words = || crate::css_text::css_words(value.trim());
    match name {
        // CSS Compat and Chromium: two radii are the horizontal and the vertical axis of
        // every corner, not two pairs of corners.
        "-webkit-border-radius" => match words().as_slice() {
            _ if pending => Unsupported(PENDING),
            [x, y] if *x != "/" && *y != "/" && !lower.contains('/') => {
                Standard(Cow::Owned(format!("{x} / {y}")))
            }
            _ => same,
        },
        // One length sets both axes. A list keeps the standard `<length> auto`.
        "-webkit-background-size" => match words().as_slice() {
            _ if pending => Unsupported(PENDING),
            [one]
                if !one.contains(',')
                    && !matches!(lower.as_str(), "auto" | "cover" | "contain") =>
            {
                Standard(Cow::Owned(format!("{one} {one}")))
            }
            _ => same,
        },
        "-webkit-background-origin" | "-webkit-mask-origin" | "-webkit-mask-clip" => {
            legacy_boxes(&lower).unwrap_or(same)
        }
        "-webkit-mask-composite" if pending => Unsupported(PENDING),
        "-webkit-mask-composite" => legacy_composite(&lower),
        "-webkit-perspective" if unitless(&lower) => Standard(Cow::Owned(format!("{lower}px"))),
        "-webkit-transform" => match unitless_perspective(value) {
            Some(rewritten) => Standard(Cow::Owned(rewritten)),
            None => same,
        },
        "-webkit-border-image" if pending => Unsupported(PENDING),
        "-webkit-border-image" if lower == "none" => same,
        "-webkit-border-image" => legacy_border_image(words()).unwrap_or(same),
        "-webkit-column-break-after" | "-webkit-column-break-before" => {
            keywords(&[("auto", "auto"), ("always", "column"), ("avoid", "avoid")])
        }
        "page-break-after" | "page-break-before" => keywords(&[
            ("auto", "auto"),
            ("always", "page"),
            ("avoid", "avoid"),
            ("left", "left"),
            ("right", "right"),
        ]),
        "-webkit-ruby-position" => keywords(&[("before", "over"), ("after", "under")]),
        "-webkit-text-combine" => keywords(&[("none", "none"), ("horizontal", "all")]),
        "-webkit-text-orientation" => keywords(&[
            ("vertical-right", "mixed"),
            ("upright", "upright"),
            ("sideways", "sideways"),
            ("sideways-right", "sideways"),
        ]),
        "-webkit-line-break" if lower == "after-white-space" => Unsupported(NO_STANDARD),
        _ => same,
    }
}

/// The box names without the `-box` ending. `None` when the value has none of them.
fn legacy_boxes<'a>(lower: &str) -> Option<LegacyValue<'a>> {
    let mut changed = false;
    let boxes: Vec<&str> = lower
        .split(',')
        .map(|item| {
            let item = item.trim();
            let mapped = match item {
                "border" => "border-box",
                "padding" => "padding-box",
                "content" => "content-box",
                other => other,
            };
            changed |= mapped != item;
            mapped
        })
        .collect();
    // Engines clip a mask to glyphs under the old name only; `mask-clip` has no
    // such keyword.
    if boxes.contains(&"text") {
        return Some(LegacyValue::Unsupported(NO_STANDARD));
    }
    changed.then(|| LegacyValue::Standard(Cow::Owned(boxes.join(", "))))
}

fn legacy_composite<'a>(lower: &str) -> LegacyValue<'a> {
    let mut out = Vec::new();
    for item in lower.split(',') {
        out.push(match item.trim() {
            "source-over" => "add",
            "source-out" => "subtract",
            "source-in" => "intersect",
            "xor" => "exclude",
            "clear" | "copy" | "source-atop" | "destination-over" | "destination-in"
            | "destination-out" | "destination-atop" | "plus-lighter" => {
                return LegacyValue::Unsupported(NO_STANDARD);
            }
            _ => return LegacyValue::Invalid,
        });
    }
    LegacyValue::Standard(Cow::Owned(out.join(", ")))
}

/// The legacy shorthand always paints the middle slice. `None` when the value says so itself.
fn legacy_border_image<'a>(mut words: Vec<&str>) -> Option<LegacyValue<'a>> {
    if words.iter().any(|word| word.eq_ignore_ascii_case("fill")) {
        return None;
    }
    let slice = |word: &&str| unitless(word.strip_suffix('%').unwrap_or(word));
    let Some(first) = words.iter().position(slice) else {
        return Some(LegacyValue::Unsupported(NO_STANDARD));
    };
    let count = words[first..].iter().take_while(|word| slice(word)).count();
    words.insert(first + count, "fill");
    Some(LegacyValue::Standard(Cow::Owned(words.join(" "))))
}

fn unitless(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'+' | b'-'))
        && token.parse::<f64>().is_ok_and(f64::is_finite)
}

fn unitless_perspective(value: &str) -> Option<String> {
    let lower = value.to_ascii_lowercase();
    let start = lower.find("perspective(")? + "perspective(".len();
    let end = start + lower[start..].find(')')?;
    let token = lower[start..end].trim();
    unitless(token).then(|| format!("{}{token}px{}", &value[..start], &value[end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standard(name: &str, value: &str) -> (String, String) {
        match standard_declaration(name, value) {
            (name, LegacyValue::Standard(value)) => (name.into(), value.into_owned()),
            other => panic!("{name}: {value} gave {other:?}"),
        }
    }

    #[test]
    fn engine_only_old_values_keep_their_measured_meaning() {
        assert_eq!(
            standard("-webkit-text-orientation", "sideways-right"),
            ("text-orientation".into(), "sideways".into())
        );
        // Chromium paints this clip, but `mask-clip` has no such keyword.
        assert!(matches!(
            standard_declaration("-webkit-mask-clip", "text"),
            ("mask-clip", LegacyValue::Unsupported(_))
        ));
    }

    #[test]
    fn aliases_are_sorted_and_never_chain() {
        assert!(
            LEGACY_NAME_ALIASES
                .windows(2)
                .all(|pair| pair[0].0 < pair[1].0)
        );
        for (alias, target) in LEGACY_NAME_ALIASES {
            assert_eq!(canonical_property_name(alias), *target);
            assert_eq!(canonical_property_name(target), *target, "{alias}");
            assert!(crate::property_values::facts(target).is_some(), "{target}");
        }
        assert_eq!(
            canonical_property_name("-webkit-box-align"),
            "-webkit-box-align"
        );
        assert_eq!(canonical_property_name("--webkit-order"), "--webkit-order");
    }

    #[test]
    fn values_with_an_older_meaning_are_rewritten() {
        for (name, value, css, expected) in [
            (
                "-webkit-box-shadow",
                "1px 1px red",
                "box-shadow",
                "1px 1px red",
            ),
            (
                "-webkit-border-radius",
                "1px 2px",
                "border-radius",
                "1px / 2px",
            ),
            (
                "-webkit-border-radius",
                "1px / 2px",
                "border-radius",
                "1px / 2px",
            ),
            ("-webkit-border-radius", "4px", "border-radius", "4px"),
            (
                "-webkit-border-radius",
                "INHERIT",
                "border-radius",
                "INHERIT",
            ),
            (
                "-webkit-background-size",
                "10px",
                "background-size",
                "10px 10px",
            ),
            (
                "-webkit-background-size",
                "calc(1px + 2px)",
                "background-size",
                "calc(1px + 2px) calc(1px + 2px)",
            ),
            (
                "-webkit-background-size",
                "10px, 20px 30px",
                "background-size",
                "10px, 20px 30px",
            ),
            (
                "-webkit-background-size",
                "cover",
                "background-size",
                "cover",
            ),
            (
                "-webkit-background-origin",
                "padding, content",
                "background-origin",
                "padding-box, content-box",
            ),
            (
                "-webkit-mask-composite",
                "source-in, xor",
                "mask-composite",
                "intersect, exclude",
            ),
            ("-webkit-perspective", "100", "perspective", "100px"),
            (
                "-webkit-transform",
                "perspective(5) rotate(1deg)",
                "transform",
                "perspective(5px) rotate(1deg)",
            ),
            (
                "-webkit-border-image",
                "url(a.png) 3 2 / 4px round",
                "border-image",
                "url(a.png) 3 2 fill / 4px round",
            ),
            (
                "-webkit-column-break-after",
                "always",
                "break-after",
                "column",
            ),
            ("page-break-after", "always", "break-after", "page"),
            (
                "-webkit-text-combine",
                "horizontal",
                "text-combine-upright",
                "all",
            ),
            ("-webkit-ruby-position", "after", "ruby-position", "under"),
        ] {
            assert_eq!(standard(name, value), (css.into(), expected.into()));
        }
    }

    #[test]
    fn values_without_a_proven_meaning_are_not_guessed() {
        for (name, value) in [
            ("-webkit-border-radius", "var(--r)"),
            ("-webkit-background-size", "var(--s)"),
            ("-webkit-mask-composite", "destination-out"),
            ("-webkit-line-break", "after-white-space"),
        ] {
            assert!(matches!(
                standard_declaration(name, value).1,
                LegacyValue::Unsupported(_)
            ));
        }
        for (name, value) in [
            ("-webkit-mask-composite", "add"),
            ("-webkit-text-combine", "all"),
            ("page-break-after", "column"),
        ] {
            assert_eq!(standard_declaration(name, value).1, LegacyValue::Invalid);
        }
    }
}
