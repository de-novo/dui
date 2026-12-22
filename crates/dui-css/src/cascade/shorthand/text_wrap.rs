//! `text-wrap`.

use super::expansion::Expansion;
use crate::css_text::css_words;
use dui_core::source_model as m;

/// The mode and the style that a value names, each at most once.
fn parse_text_wrap(raw: &str) -> Option<(Option<String>, Option<String>)> {
    let mut mode: Option<String> = None;
    let mut style: Option<String> = None;
    for word in css_words(raw) {
        let keyword = word.to_ascii_lowercase();
        let part = match keyword.as_str() {
            "wrap" | "nowrap" => &mut mode,
            "auto" | "balance" | "stable" | "pretty" | "avoid-short-last-line" => &mut style,
            _ => return None,
        };
        if part.replace(keyword).is_some() {
            return None;
        }
    }
    (mode.is_some() || style.is_some()).then_some((mode, style))
}

pub(super) fn expand_text_wrap(name: &str, expansion: &mut Expansion<'_>) {
    let Some((mode, style)) = parse_text_wrap(expansion.value) else {
        return expansion.fail_shorthand(name);
    };
    match mode {
        Some(mode) => expansion.set("text-wrap-mode", &mode),
        None => expansion.reset_value(
            "text-wrap-mode",
            m::StyleValue::Keyword {
                value: "wrap".into(),
            },
        ),
    }
    match style {
        Some(style) if style == "avoid-short-last-line" => expansion.set_value(
            "text-wrap-style",
            m::StyleValue::Unresolved {
                text: style,
                reason: "text-wrap-style line selection is not representable".into(),
                refinement: None,
            },
        ),
        Some(style) => expansion.set("text-wrap-style", &style),
        None => expansion.reset_value(
            "text-wrap-style",
            m::StyleValue::Keyword {
                value: "greedy".into(),
            },
        ),
    }
}
