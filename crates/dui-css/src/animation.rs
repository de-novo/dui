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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnimationIterationCount {
    Finite(f64),
    Infinite,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnimationDirection {
    Normal,
    Reverse,
    Alternate,
    AlternateReverse,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnimationFillMode {
    None,
    Forwards,
    Backwards,
    Both,
}

/// What an easing function proves at the two ends of an iteration (CSS Easing 1 §2).
/// Every cubic Bézier and the `linear` keyword map 0 to 0 and 1 to 1. A step function
/// maps 1 to 1, but one that jumps at the start maps 0 to its first step. A `linear()`
/// function may map either end anywhere.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EasingEndpoints {
    Both,
    EndOnly,
    Unknown,
}

impl EasingEndpoints {
    /// Whether the output equals the input at `progress`, which is 0 or 1.
    pub fn keeps(self, progress: f64) -> bool {
        match self {
            EasingEndpoints::Both => progress == 0.0 || progress == 1.0,
            EasingEndpoints::EndOnly => progress == 1.0,
            EasingEndpoints::Unknown => false,
        }
    }
}

/// The endpoint evidence of one `<easing-function>` value.
pub fn easing_endpoints(raw: &str) -> EasingEndpoints {
    let lower = raw.trim().to_ascii_lowercase();
    match lower.as_str() {
        "linear" | "ease" | "ease-in" | "ease-out" | "ease-in-out" | "step-end" => {
            return EasingEndpoints::Both;
        }
        "step-start" => return EasingEndpoints::EndOnly,
        _ => {}
    }
    let arguments = |name: &str| {
        lower
            .strip_prefix(name)
            .and_then(|rest| rest.trim_start().strip_prefix('('))
            .and_then(|rest| rest.strip_suffix(')'))
            .map(|inner| inner.split(',').map(str::trim).collect::<Vec<_>>())
    };
    if let Some(parts) = arguments("cubic-bezier") {
        let numbers = parts
            .iter()
            .map(|part| part.parse::<f64>().ok().filter(|value| value.is_finite()))
            .collect::<Option<Vec<_>>>();
        // The x coordinates must lie in [0, 1]; otherwise the function is invalid.
        return match numbers.as_deref() {
            Some([x1, _, x2, _]) if (0.0..=1.0).contains(x1) && (0.0..=1.0).contains(x2) => {
                EasingEndpoints::Both
            }
            _ => EasingEndpoints::Unknown,
        };
    }
    if let Some(parts) = arguments("steps") {
        let count = parts.first().and_then(|count| count.parse::<u32>().ok());
        return match (count, parts.get(1).copied(), parts.len()) {
            (Some(count), None, 1) if count > 0 => EasingEndpoints::Both,
            (Some(count), Some("end" | "jump-end"), 2) if count > 0 => EasingEndpoints::Both,
            (Some(count), Some("jump-none"), 2) if count > 1 => EasingEndpoints::Both,
            (Some(count), Some("start" | "jump-start" | "jump-both"), 2) if count > 0 => {
                EasingEndpoints::EndOnly
            }
            _ => EasingEndpoints::Unknown,
        };
    }
    EasingEndpoints::Unknown
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnimationPlayState {
    Running,
    Paused,
}

/// The document-clock timing of one shorthand animation list entry. Values omitted
/// from the shorthand carry their initial values (CSS Animations 1 §4.9). A scroll or
/// view timeline is syntactically recognized but is not document-clock evidence.
#[derive(Clone, Debug, PartialEq)]
pub struct SingleAnimationTiming {
    pub name: Option<String>,
    pub duration_ms: f64,
    pub delay_ms: f64,
    pub iteration_count: AnimationIterationCount,
    pub direction: AnimationDirection,
    pub fill_mode: AnimationFillMode,
    pub play_state: AnimationPlayState,
    pub document_timeline: bool,
    /// The endpoint evidence of the item's easing function; `ease` when it is omitted.
    pub easing: EasingEndpoints,
}

impl Default for SingleAnimationTiming {
    fn default() -> Self {
        Self {
            name: None,
            duration_ms: 0.0,
            delay_ms: 0.0,
            iteration_count: AnimationIterationCount::Finite(1.0),
            direction: AnimationDirection::Normal,
            fill_mode: AnimationFillMode::None,
            play_state: AnimationPlayState::Running,
            document_timeline: true,
            easing: EasingEndpoints::Both,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum AnimationTimings {
    Items(Vec<SingleAnimationTiming>),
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

fn parse_time_ms(raw: &str) -> Option<f64> {
    let lower = raw.to_ascii_lowercase();
    for (suffix, scale) in [("ms", 1.0), ("s", 1000.0)] {
        if let Some(number) = lower.strip_suffix(suffix)
            && let Ok(value) = number.parse::<f64>()
            && value.is_finite()
        {
            return Some(value * scale);
        }
    }
    None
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

fn css_wide_keyword(lower: &str) -> bool {
    matches!(
        lower,
        "initial" | "inherit" | "unset" | "revert" | "revert-layer" | "default"
    )
}

/// Parse one shorthand item using CSS Animations' unfulfilled-longhand priority. Keyword
/// tokens that can fill a non-name production do so first; only an otherwise unconsumed
/// keyword can become the keyframes name.
fn parse_single_animation_item(item: &str) -> Option<SingleAnimationTiming> {
    let mut timing = SingleAnimationTiming::default();
    let mut duration = false;
    let mut delay = false;
    let mut timing_function = false;
    let mut iteration = false;
    let mut direction = false;
    let mut fill = false;
    let mut play = false;
    let mut timeline = false;
    let mut none = false;
    let mut invalid = false;
    let claim_name =
        |name: String, timing: &mut SingleAnimationTiming, none: bool, invalid: &mut bool| {
            if timing.name.is_some() || none {
                *invalid = true;
            } else {
                timing.name = Some(name);
            }
        };
    for word in css_words(item) {
        let lower = word.to_ascii_lowercase();
        if lower == "none" {
            if !fill {
                // `none` is also the initial animation-fill-mode keyword. Greedy shorthand
                // parsing gives unfulfilled non-name productions priority.
                fill = true;
            } else if timing.name.is_some() || none {
                invalid = true;
            } else {
                none = true;
            }
            continue;
        }
        if css_wide_keyword(&lower) {
            invalid = true;
            break;
        }
        if let Some(time_ms) = parse_time_ms(word) {
            if !duration {
                if time_ms < 0.0 {
                    invalid = true;
                    break;
                }
                timing.duration_ms = time_ms;
                duration = true;
            } else if !delay {
                timing.delay_ms = time_ms;
                delay = true;
            } else {
                invalid = true;
            }
            continue;
        }
        if timing_function_token(&lower) {
            if !timing_function {
                timing_function = true;
                timing.easing = easing_endpoints(&lower);
            } else if timing_function_keyword(&lower) {
                claim_name(css_unescape(word), &mut timing, none, &mut invalid);
            } else {
                // steps() and cubic-bezier() cannot be keyframes names, so a second one
                // cannot be reassigned to the name.
                invalid = true;
            }
            continue;
        }
        if lower == "infinite" || lower.parse::<f64>().is_ok() {
            if !iteration {
                timing.iteration_count = if lower == "infinite" {
                    AnimationIterationCount::Infinite
                } else {
                    let count = lower.parse::<f64>().ok()?;
                    if !count.is_finite() || count < 0.0 {
                        invalid = true;
                        break;
                    }
                    AnimationIterationCount::Finite(count)
                };
                iteration = true;
            } else if lower == "infinite" {
                claim_name(css_unescape(word), &mut timing, none, &mut invalid);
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
                timing.direction = match lower.as_str() {
                    "reverse" => AnimationDirection::Reverse,
                    "alternate" => AnimationDirection::Alternate,
                    "alternate-reverse" => AnimationDirection::AlternateReverse,
                    _ => AnimationDirection::Normal,
                };
                direction = true;
            } else {
                claim_name(css_unescape(word), &mut timing, none, &mut invalid);
            }
            continue;
        }
        if matches!(lower.as_str(), "forwards" | "backwards" | "both") {
            if !fill {
                timing.fill_mode = match lower.as_str() {
                    "forwards" => AnimationFillMode::Forwards,
                    "backwards" => AnimationFillMode::Backwards,
                    _ => AnimationFillMode::Both,
                };
                fill = true;
            } else {
                claim_name(css_unescape(word), &mut timing, none, &mut invalid);
            }
            continue;
        }
        if matches!(lower.as_str(), "running" | "paused") {
            if !play {
                timing.play_state = if lower == "paused" {
                    AnimationPlayState::Paused
                } else {
                    AnimationPlayState::Running
                };
                play = true;
            } else {
                claim_name(css_unescape(word), &mut timing, none, &mut invalid);
            }
            continue;
        }
        if lower == "auto" || lower.starts_with("scroll(") || lower.starts_with("view(") {
            if !timeline {
                timing.document_timeline = lower == "auto";
                timeline = true;
            } else if lower == "auto" {
                claim_name(css_unescape(word), &mut timing, none, &mut invalid);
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
        claim_name(name, &mut timing, none, &mut invalid);
        if invalid {
            break;
        }
    }
    (!invalid).then_some(timing)
}

/// Parse one `animation` shorthand value into per-item document-clock timing evidence.
pub fn animation_shorthand_timings(raw: &str) -> AnimationTimings {
    if raw.trim().is_empty() || raw.to_ascii_lowercase().contains("var(") {
        return AnimationTimings::Unknown;
    }
    let Some(items) = crate::evaluation::split_top_level(raw, ',') else {
        return AnimationTimings::Unknown;
    };
    let mut out = Vec::new();
    for item in items.into_iter().map(str::trim) {
        if item.is_empty() {
            return AnimationTimings::Unknown;
        }
        let Some(timing) = parse_single_animation_item(item) else {
            return AnimationTimings::Unknown;
        };
        out.push(timing);
    }
    AnimationTimings::Items(out)
}

/// Only keyword easing is accepted here. A custom linear() function can
/// change the output even at progress one.
pub fn retained_translation_timing(raw: &str) -> Option<SingleAnimationTiming> {
    if raw.contains(['(', ')', '\\']) {
        return None;
    }
    let AnimationTimings::Items(items) = animation_shorthand_timings(raw) else {
        return None;
    };
    let [timing] = items.as_slice() else {
        return None;
    };
    (timing.document_timeline
        && timing.iteration_count == AnimationIterationCount::Finite(1.0)
        && timing.direction == AnimationDirection::Normal
        && timing.play_state == AnimationPlayState::Running
        && timing.delay_ms == 0.0
        && matches!(
            timing.fill_mode,
            AnimationFillMode::Both | AnimationFillMode::Forwards
        ))
    .then(|| timing.clone())
}

fn simple_animation_list(raw: &str) -> Option<Vec<&str>> {
    if raw.trim().is_empty() || raw.to_ascii_lowercase().contains("var(") {
        return None;
    }
    let items = crate::evaluation::split_top_level(raw, ',')?;
    if items.iter().any(|item| {
        let item = item.trim();
        item.is_empty() || css_wide_keyword(&item.to_ascii_lowercase())
    }) {
        return None;
    }
    Some(items)
}

/// Parse `animation-name` positionally. `None` is one proven no-animation entry.
pub fn animation_name_values(raw: &str) -> Option<Vec<Option<String>>> {
    let items = simple_animation_list(raw)?;
    let mut out = Vec::new();
    for item in items.into_iter().map(str::trim) {
        if item.eq_ignore_ascii_case("none") {
            out.push(None);
            continue;
        }
        out.push(Some(name_token(item)?));
    }
    Some(out)
}

/// Parse `animation-duration` values in milliseconds.
pub fn animation_duration_values(raw: &str) -> Option<Vec<f64>> {
    simple_animation_list(raw)?
        .into_iter()
        .map(|item| parse_time_ms(item.trim()).filter(|value| *value >= 0.0))
        .collect()
}

/// Parse `animation-delay` values in milliseconds.
pub fn animation_delay_values(raw: &str) -> Option<Vec<f64>> {
    simple_animation_list(raw)?
        .into_iter()
        .map(|item| parse_time_ms(item.trim()))
        .collect()
}

/// Parse `animation-iteration-count` values.
pub fn animation_iteration_count_values(raw: &str) -> Option<Vec<AnimationIterationCount>> {
    simple_animation_list(raw)?
        .into_iter()
        .map(|item| {
            let item = item.trim();
            if item.eq_ignore_ascii_case("infinite") {
                return Some(AnimationIterationCount::Infinite);
            }
            item.parse::<f64>()
                .ok()
                .filter(|value| value.is_finite() && *value >= 0.0)
                .map(AnimationIterationCount::Finite)
        })
        .collect()
}

/// Parse `animation-fill-mode` values.
pub fn animation_fill_mode_values(raw: &str) -> Option<Vec<AnimationFillMode>> {
    simple_animation_list(raw)?
        .into_iter()
        .map(|item| match item.trim().to_ascii_lowercase().as_str() {
            "none" => Some(AnimationFillMode::None),
            "forwards" => Some(AnimationFillMode::Forwards),
            "backwards" => Some(AnimationFillMode::Backwards),
            "both" => Some(AnimationFillMode::Both),
            _ => None,
        })
        .collect()
}

/// Parse `animation-play-state` values.
pub fn animation_play_state_values(raw: &str) -> Option<Vec<AnimationPlayState>> {
    simple_animation_list(raw)?
        .into_iter()
        .map(|item| match item.trim().to_ascii_lowercase().as_str() {
            "running" => Some(AnimationPlayState::Running),
            "paused" => Some(AnimationPlayState::Paused),
            _ => None,
        })
        .collect()
}

/// Parse `animation-direction` values.
pub fn animation_direction_values(raw: &str) -> Option<Vec<AnimationDirection>> {
    simple_animation_list(raw)?
        .into_iter()
        .map(|item| match item.trim().to_ascii_lowercase().as_str() {
            "normal" => Some(AnimationDirection::Normal),
            "reverse" => Some(AnimationDirection::Reverse),
            "alternate" => Some(AnimationDirection::Alternate),
            "alternate-reverse" => Some(AnimationDirection::AlternateReverse),
            _ => None,
        })
        .collect()
}

/// Whether each `animation-timeline` entry is the default document timeline. Any other
/// timeline is outside the executor's document-clock finished-state proof.
pub fn animation_document_timeline_values(raw: &str) -> Option<Vec<bool>> {
    simple_animation_list(raw)?
        .into_iter()
        .map(|item| {
            let lower = item.trim().to_ascii_lowercase();
            (!lower.is_empty()).then_some(lower == "auto")
        })
        .collect()
}

fn animation_name_list(raw: &str, shorthand: bool) -> AnimationNames {
    let mut names = BTreeSet::new();
    if shorthand {
        let AnimationTimings::Items(items) = animation_shorthand_timings(raw) else {
            return AnimationNames::Unknown;
        };
        names.extend(items.into_iter().filter_map(|item| item.name));
    } else {
        let Some(items) = animation_name_values(raw) else {
            return AnimationNames::Unknown;
        };
        names.extend(items.into_iter().flatten());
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

    #[test]
    fn easing_endpoints_follow_css_easing() {
        use super::{EasingEndpoints as E, easing_endpoints};
        for (raw, expected) in [
            ("ease", E::Both),
            ("cubic-bezier(0.2, -2, 0.8, 3)", E::Both),
            ("cubic-bezier(1.2, 0, 0.8, 1)", E::Unknown),
            ("steps(3)", E::Both),
            ("steps(3, jump-none)", E::Both),
            ("steps(1, jump-none)", E::Unknown),
            ("steps(2, start)", E::EndOnly),
            ("step-start", E::EndOnly),
            ("linear(0, 0.5, 1)", E::Unknown),
        ] {
            assert_eq!(easing_endpoints(raw), expected, "{raw}");
        }
        assert!(E::EndOnly.keeps(1.0) && !E::EndOnly.keeps(0.0));
        let super::AnimationTimings::Items(items) =
            super::animation_shorthand_timings("a 1s steps(2, jump-both) forwards")
        else {
            panic!("timings");
        };
        assert_eq!(items[0].easing, E::EndOnly);
    }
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
