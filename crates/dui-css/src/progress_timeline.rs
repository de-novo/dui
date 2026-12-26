//! Named scroll and view progress timelines (CSS Scroll-driven Animations 1 §§2–4).
//! A name is a CSS identifier, not a keyword. Keep its case across lookup.

use crate::animation_list::Declared;
use crate::css_text::css_words;
use crate::evaluation::split_top_level;
use crate::syntax::{is_css_ident_with_escapes, unescape_css};
use dui_core::source_model::animation::ScrollAxis;
use std::collections::BTreeSet;

pub const SCROLL: [&str; 2] = ["scroll-timeline-name", "scroll-timeline-axis"];
pub const VIEW: [&str; 3] = [
    "view-timeline-name",
    "view-timeline-axis",
    "view-timeline-inset",
];
pub const SCOPE: &str = "timeline-scope";

pub(crate) fn dashed(raw: &str) -> Option<String> {
    let raw = raw.trim();
    (raw.starts_with("--") && is_css_ident_with_escapes(raw)).then(|| unescape_css(raw))
}

pub(crate) fn axis(raw: &str) -> Option<ScrollAxis> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "block" => Some(ScrollAxis::Block),
        "inline" => Some(ScrollAxis::Inline),
        "x" => Some(ScrollAxis::X),
        "y" => Some(ScrollAxis::Y),
        _ => None,
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Scope {
    all: bool,
    names: BTreeSet<String>,
}

impl Scope {
    pub fn contains(&self, name: &str) -> bool {
        self.all || self.names.contains(name)
    }
}

pub fn scope(raw: &str) -> Option<Scope> {
    if initial(raw) || raw.trim().eq_ignore_ascii_case("none") {
        return Some(Scope::default());
    }
    if raw.trim().eq_ignore_ascii_case("all") {
        return Some(Scope {
            all: true,
            ..Scope::default()
        });
    }
    Some(Scope {
        all: false,
        names: split_top_level(raw, ',')?
            .into_iter()
            .map(dashed)
            .collect::<Option<_>>()?,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub name: String,
    pub axis: ScrollAxis,
    /// A non-default view inset needs box geometry absent from AnimationTimeline.
    /// Keep the name so a less local definition cannot leak through.
    pub automatic_inset: bool,
}

fn initial(raw: &str) -> bool {
    matches!(
        crate::css_text::css_wide_keyword(raw),
        Some("initial" | "unset")
    )
}

fn name(raw: &str) -> Option<Option<String>> {
    if raw.trim().eq_ignore_ascii_case("none") {
        Some(None)
    } else {
        dashed(raw).map(Some)
    }
}

fn automatic(words: &[&str]) -> Option<bool> {
    if !(1..=2).contains(&words.len()) {
        return None;
    }
    Some(words.iter().all(|word| word.eq_ignore_ascii_case("auto")))
}

type Item = (Option<String>, ScrollAxis, bool);

fn item(raw: &str, view: bool) -> Option<Item> {
    let words = css_words(raw);
    let (first, rest) = words.split_first()?;
    let mut direction = None;
    let mut inset = Vec::new();
    for word in rest {
        if let Some(value) = axis(word) {
            if direction.replace(value).is_some() {
                return None;
            }
        } else if view {
            inset.push(*word);
        } else {
            return None;
        }
    }
    Some((
        name(first)?,
        direction.unwrap_or(ScrollAxis::Block),
        inset.is_empty() || automatic(&inset)?,
    ))
}

fn column<T>(
    raw: Option<&&str>,
    default: T,
    parse: impl Fn(&str) -> Option<T>,
    fallback: impl FnOnce() -> Vec<T>,
) -> Option<Vec<T>> {
    let Some(raw) = raw else {
        return Some(fallback());
    };
    if initial(raw) {
        return Some(vec![default]);
    }
    let values: Vec<_> = split_top_level(raw, ',')?
        .into_iter()
        .map(parse)
        .collect::<Option<_>>()?;
    (!values.is_empty()).then_some(values)
}

/// Names determine the list length. Shorter axis and inset lists repeat, including
/// positions occupied by `none`. A later duplicate wins on the same element.
pub fn definitions(declared: &Declared<'_>, view: bool) -> Option<Vec<Definition>> {
    let (shorthand, longhands) = if view {
        ("view-timeline", VIEW.as_slice())
    } else {
        ("scroll-timeline", SCROLL.as_slice())
    };
    let items = column(
        declared.get(shorthand),
        (None, ScrollAxis::Block, true),
        |raw| item(raw, view),
        || vec![(None, ScrollAxis::Block, true)],
    )?;
    let names = column(declared.get(longhands[0]), None, name, || {
        items.iter().map(|i| i.0.clone()).collect()
    })?;
    let axes = column(declared.get(longhands[1]), ScrollAxis::Block, axis, || {
        items.iter().map(|i| i.1).collect()
    })?;
    let insets = column(
        declared.get(VIEW[2]),
        true,
        |raw| automatic(&css_words(raw)),
        || items.iter().map(|i| i.2).collect(),
    )?;
    Some(
        names
            .into_iter()
            .enumerate()
            .filter_map(|(i, name)| {
                Some(Definition {
                    name: name?,
                    axis: axes[i % axes.len()],
                    automatic_inset: insets[i % insets.len()],
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_names_preserves_case_and_none_reserves_a_list_position() {
        let list = definitions(
            &Declared::from([
                ("scroll-timeline", "--A x, --b y"),
                ("scroll-timeline-name", "none, --a, --A"),
            ]),
            false,
        )
        .expect("scroll list");
        assert_eq!(list[0].name, "--a");
        assert_eq!(list[0].axis, ScrollAxis::Y);
        assert_eq!(list[1].axis, ScrollAxis::X);
        let names = scope("--A, --b").expect("scope");
        assert!(names.contains("--A") && !names.contains("--a"));
        assert!(scope("not-dashed").is_none());
        assert!(
            definitions(&Declared::from([("scroll-timeline", "--x block y")]), false).is_none()
        );
    }

    #[test]
    fn only_auto_insets_can_be_expressed_by_the_existing_view_timeline() {
        let list = definitions(
            &Declared::from([
                (
                    "view-timeline",
                    "--a auto auto inline, --b block 10%, --c y",
                ),
                ("view-timeline-axis", "initial"),
            ]),
            true,
        )
        .expect("view list");
        assert!(list.iter().all(|d| d.axis == ScrollAxis::Block));
        assert_eq!(
            list.iter().map(|d| d.automatic_inset).collect::<Vec<_>>(),
            [true, false, true]
        );
    }
}
