//! CSS animation-name evidence parsing. The result is data only: callers decide how
//! conservative an unknown value must be in their cascade proof.

use crate::syntax::is_css_ident_with_escapes;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AnimationNames {
    /// Every animation list entry is proven to be `none` (or a shorthand entry that
    /// resets its name to the initial `none`).
    None,
    /// Every enumerable animation name in the value. Duplicate names are stored once.
    Names(BTreeSet<String>),
    /// The value cannot be enumerated locally (for example `var()`, a CSS-wide keyword
    /// whose computed value depends on the cascade, malformed input, or unsupported syntax).
    Unknown,
}

fn css_words(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if c.is_whitespace() && depth == 0 => {
                if let Some(from) = start.take() {
                    out.push(&raw[from..index]);
                }
            }
            _ => {}
        }
        if !c.is_whitespace() && start.is_none() {
            start = Some(index);
        }
    }
    if let Some(from) = start {
        out.push(&raw[from..]);
    }
    out
}

fn css_unescape(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let mut hex = String::new();
        while hex.len() < 6 && chars.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
            hex.push(chars.next().expect("peeked hex digit"));
        }
        if hex.is_empty() {
            if let Some(next) = chars.next()
                && next != '\n'
                && next != '\r'
                && next != '\x0c'
            {
                out.push(next);
            }
            continue;
        }
        if let Ok(code) = u32::from_str_radix(&hex, 16)
            && let Some(decoded) = char::from_u32(if code == 0 { 0xfffd } else { code })
        {
            out.push(decoded);
        }
        if chars.peek() == Some(&'\r') {
            chars.next();
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
        } else if chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
    }
    out
}

fn string_name(raw: &str) -> Option<String> {
    let quote = raw.chars().next()?;
    if !matches!(quote, '"' | '\'') || raw.len() < 2 || !raw.ends_with(quote) {
        return None;
    }
    Some(css_unescape(&raw[1..raw.len() - 1]))
}

fn name_token(raw: &str) -> Option<String> {
    if let Some(name) = string_name(raw) {
        return (!name.is_empty()).then_some(name);
    }
    is_css_ident_with_escapes(raw).then(|| css_unescape(raw))
}

fn time_token(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    for suffix in ["ms", "s"] {
        if let Some(number) = lower.strip_suffix(suffix)
            && number.parse::<f64>().is_ok()
        {
            return true;
        }
    }
    false
}

fn timing_function_keyword(lower: &str) -> bool {
    matches!(
        lower,
        "linear" | "ease" | "ease-in" | "ease-out" | "ease-in-out" | "step-start" | "step-end"
    )
}

fn timing_function_token(lower: &str) -> bool {
    timing_function_keyword(lower)
        || lower.starts_with("cubic-bezier(")
        || lower.starts_with("steps(")
        || lower.starts_with("linear(")
}

fn animation_name_list(raw: &str, shorthand: bool) -> AnimationNames {
    if raw.trim().is_empty() || raw.to_ascii_lowercase().contains("var(") {
        return AnimationNames::Unknown;
    }
    let Some(items) = crate::evaluation::split_top_level(raw, ',') else {
        return AnimationNames::Unknown;
    };
    let mut names = BTreeSet::new();
    for item in items.into_iter().map(str::trim) {
        if item.is_empty() {
            return AnimationNames::Unknown;
        }
        if !shorthand {
            let lower = item.to_ascii_lowercase();
            if lower == "none" {
                continue;
            }
            if matches!(
                lower.as_str(),
                "initial" | "inherit" | "unset" | "revert" | "revert-layer" | "default"
            ) {
                return AnimationNames::Unknown;
            }
            let Some(name) = name_token(item) else {
                return AnimationNames::Unknown;
            };
            names.insert(name);
            continue;
        }

        let mut duration = false;
        let mut delay = false;
        let mut timing = false;
        let mut iteration = false;
        let mut direction = false;
        let mut fill = false;
        let mut play = false;
        let mut timeline = false;
        let mut item_name: Option<String> = None;
        let mut none = false;
        let mut invalid = false;
        let claim_name =
            |name: String, item_name: &mut Option<String>, none: bool, invalid: &mut bool| {
                if item_name.is_some() || none {
                    *invalid = true;
                } else {
                    *item_name = Some(name);
                }
            };
        for word in css_words(item) {
            let lower = word.to_ascii_lowercase();
            if lower == "none" {
                if !fill {
                    // `none` is also the initial animation-fill-mode keyword. Greedy
                    // shorthand parsing gives unfulfilled non-name productions priority.
                    fill = true;
                } else if item_name.is_some() || none {
                    invalid = true;
                } else {
                    none = true;
                }
                continue;
            }
            if matches!(
                lower.as_str(),
                "initial" | "inherit" | "unset" | "revert" | "revert-layer" | "default"
            ) {
                invalid = true;
                break;
            }
            if time_token(word) {
                if !duration {
                    duration = true;
                } else if !delay {
                    delay = true;
                } else {
                    invalid = true;
                }
                continue;
            }
            if timing_function_token(&lower) {
                if !timing {
                    timing = true;
                } else if timing_function_keyword(&lower) {
                    if item_name.is_some() || none {
                        invalid = true;
                    } else {
                        item_name = Some(css_unescape(word));
                    }
                } else {
                    // Timing functions such as steps() and cubic-bezier() cannot be
                    // keyframes names, so a second one cannot be reassigned to the name.
                    invalid = true;
                }
                continue;
            }
            if lower == "infinite" || lower.parse::<f64>().is_ok() {
                if !iteration {
                    iteration = true;
                } else if lower == "infinite" {
                    claim_name(css_unescape(word), &mut item_name, none, &mut invalid);
                } else {
                    invalid = true;
                }
                continue;
            }
            if matches!(
                lower.as_str(),
                "normal" | "reverse" | "alternate" | "alternate-reverse"
            ) {
                if !direction {
                    direction = true;
                } else {
                    claim_name(css_unescape(word), &mut item_name, none, &mut invalid);
                }
                continue;
            }
            if matches!(lower.as_str(), "forwards" | "backwards" | "both") {
                if !fill {
                    fill = true;
                } else {
                    claim_name(css_unescape(word), &mut item_name, none, &mut invalid);
                }
                continue;
            }
            if matches!(lower.as_str(), "running" | "paused") {
                if !play {
                    play = true;
                } else {
                    claim_name(css_unescape(word), &mut item_name, none, &mut invalid);
                }
                continue;
            }
            if lower == "auto" || lower.starts_with("scroll(") || lower.starts_with("view(") {
                if !timeline {
                    timeline = true;
                } else if lower == "auto" {
                    claim_name(css_unescape(word), &mut item_name, none, &mut invalid);
                } else {
                    invalid = true;
                }
                continue;
            }
            if word.starts_with("--") {
                // A dashed ident can denote either a scroll-timeline name or (at least
                // syntactically) an animation name in the shorthand. Keep that ambiguity
                // unknown instead of choosing the wrong longhand.
                invalid = true;
                break;
            }
            let Some(name) = name_token(word) else {
                invalid = true;
                break;
            };
            claim_name(name, &mut item_name, none, &mut invalid);
            if invalid {
                break;
            }
        }
        if invalid {
            return AnimationNames::Unknown;
        }
        if let Some(name) = item_name {
            names.insert(name);
        }
    }
    if names.is_empty() {
        AnimationNames::None
    } else {
        AnimationNames::Names(names)
    }
}

/// Extract the enumerable keyframes names from one `animation` shorthand or
/// `animation-name` longhand value. Vendor-prefixed aliases are accepted by callers;
/// this parser treats them by their unprefixed grammar.
pub fn animation_names(css_property: &str, raw: &str) -> AnimationNames {
    let shorthand = matches!(
        css_property
            .strip_prefix("-webkit-")
            .unwrap_or(css_property),
        "animation"
    );
    if shorthand
        || matches!(
            css_property
                .strip_prefix("-webkit-")
                .unwrap_or(css_property),
            "animation-name"
        )
    {
        animation_name_list(raw, shorthand)
    } else {
        AnimationNames::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animation_shorthand_extracts_only_keyframes_names() {
        let AnimationNames::Names(names) = animation_names("animation", "fade 300ms ease-out both")
        else {
            panic!("fade must be enumerable")
        };
        assert_eq!(names.iter().next().map(String::as_str), Some("fade"));

        let AnimationNames::Names(names) =
            animation_names("animation", "fade 1s, none, 200ms spin linear infinite")
        else {
            panic!("comma list must be enumerable")
        };
        assert_eq!(
            names.iter().map(String::as_str).collect::<Vec<_>>(),
            vec!["fade", "spin"]
        );
        assert_eq!(animation_names("animation", "none"), AnimationNames::None);
        assert_eq!(
            animation_names("animation", "200ms ease-in"),
            AnimationNames::None
        );
    }

    #[test]
    fn animation_name_unknown_forms_stay_unknown() {
        for (property, raw) in [
            ("animation", "var(--animate)"),
            ("animation", "inherit"),
            ("animation", "fade spin 1s"),
            ("animation", "--timeline fade 1s"),
            ("animation-name", "var(--name)"),
            ("animation-name", "initial"),
        ] {
            assert_eq!(
                animation_names(property, raw),
                AnimationNames::Unknown,
                "{property}: {raw}"
            );
        }
        assert_eq!(
            animation_names("animation-name", "fade, none"),
            AnimationNames::Names(BTreeSet::from(["fade".into()]))
        );
    }

    #[test]
    fn shorthand_keywords_claim_unfulfilled_longhands_before_names() {
        // CSS Values' positionally-ambiguous keyword rule: ease-in fills the timing
        // function slot, so ease-out is the keyframes name.
        assert_eq!(
            animation_names("animation", "ease-in ease-out"),
            AnimationNames::Names(BTreeSet::from(["ease-out".into()]))
        );
        assert_eq!(
            animation_names("animation", "ease-in 1s"),
            AnimationNames::None
        );
        assert_eq!(
            animation_names("animation", "linear linear"),
            AnimationNames::Names(BTreeSet::from(["linear".into()]))
        );
        assert_eq!(
            animation_names("animation", "steps(2) ease"),
            AnimationNames::Names(BTreeSet::from(["ease".into()]))
        );
        assert_eq!(
            animation_names("animation", "fade 1s none"),
            AnimationNames::Names(BTreeSet::from(["fade".into()]))
        );
        assert_eq!(
            animation_names("animation", "none fade 1s"),
            AnimationNames::Names(BTreeSet::from(["fade".into()]))
        );
        assert_eq!(
            animation_names("animation", "none none"),
            AnimationNames::None
        );
        assert_eq!(
            animation_names("animation", "auto 1s"),
            AnimationNames::None
        );
        assert_eq!(
            animation_names("animation", "auto fade 1s"),
            AnimationNames::Names(BTreeSet::from(["fade".into()]))
        );
    }
}
