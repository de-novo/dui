//! CSS animation-name evidence parsing. The result is data only: callers decide how
//! conservative an unknown value must be in their cascade proof.

use crate::css_text::css_words;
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

/// Why a property that a running or waiting animation changes has no settled value.
pub const KEYFRAME_UNCERTAINTY: &str =
    "CSS animation keyframe effects are not part of the cascade proof";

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
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum AnimationTimings {
    Items(Vec<SingleAnimationTiming>),
    Unknown,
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

pub(crate) fn timing_function_token(lower: &str) -> bool {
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

/// The parts of one shorthand item, and which productions a word has filled already.
#[derive(Default)]
struct AnimationItem {
    timing: SingleAnimationTiming,
    duration: bool,
    delay: bool,
    timing_function: bool,
    iteration: bool,
    direction: bool,
    fill: bool,
    play: bool,
    timeline: bool,
    none: bool,
}

/// Parse one shorthand item using CSS Animations' unfulfilled-longhand priority. Keyword
/// tokens that can fill a non-name production do so first; only an otherwise unconsumed
/// keyword can become the keyframes name.
fn parse_single_animation_item(item: &str) -> Option<SingleAnimationTiming> {
    let mut parts = AnimationItem::default();
    for word in css_words(item) {
        parts.read(word)?;
    }
    Some(parts.timing)
}

/// Whether this is the first word for a production. It is filled afterwards.
fn first(filled: &mut bool) -> bool {
    !std::mem::replace(filled, true)
}

impl AnimationItem {
    /// `None` when the word makes the item invalid or its meaning unknown.
    fn read(&mut self, word: &str) -> Option<()> {
        let lower = word.to_ascii_lowercase();
        if lower == "none" {
            // `none` is also the initial animation-fill-mode keyword. Greedy shorthand
            // parsing gives unfulfilled non-name productions priority.
            if first(&mut self.fill) {
                return Some(());
            }
            self.name_is_free().then(|| self.none = true)
        } else if css_wide_keyword(&lower) {
            None
        } else if let Some(time_ms) = parse_time_ms(word) {
            self.read_time(time_ms)
        } else if timing_function_token(&lower) {
            if first(&mut self.timing_function) {
                return Some(());
            }
            // steps() and cubic-bezier() cannot be keyframes names, so a second one
            // cannot be reassigned to the name.
            timing_function_keyword(&lower).then(|| self.claim_name(css_unescape(word)))?
        } else if lower == "infinite" || lower.parse::<f64>().is_ok() {
            self.read_iteration_count(word, &lower)
        } else if let Some(direction) = direction_keyword(&lower) {
            if first(&mut self.direction) {
                self.timing.direction = direction;
                return Some(());
            }
            self.claim_name(css_unescape(word))
        } else if let Some(fill_mode) = fill_mode_keyword(&lower) {
            if first(&mut self.fill) {
                self.timing.fill_mode = fill_mode;
                return Some(());
            }
            self.claim_name(css_unescape(word))
        } else if let Some(play_state) = play_state_keyword(&lower) {
            if first(&mut self.play) {
                self.timing.play_state = play_state;
                return Some(());
            }
            self.claim_name(css_unescape(word))
        } else if lower == "auto" || lower.starts_with("scroll(") || lower.starts_with("view(") {
            if first(&mut self.timeline) {
                self.timing.document_timeline = lower == "auto";
                return Some(());
            }
            (lower == "auto").then(|| self.claim_name(css_unescape(word)))?
        } else if word.starts_with("--") {
            // A dashed ident can denote either a scroll-timeline name or (at least
            // syntactically) an animation name in the shorthand. Keep that ambiguity
            // unknown instead of choosing the wrong longhand.
            None
        } else {
            self.claim_name(name_token(word)?)
        }
    }

    fn name_is_free(&self) -> bool {
        self.timing.name.is_none() && !self.none
    }

    fn claim_name(&mut self, name: String) -> Option<()> {
        self.name_is_free().then(|| self.timing.name = Some(name))
    }

    /// The first time is the duration, the second the delay.
    fn read_time(&mut self, time_ms: f64) -> Option<()> {
        if first(&mut self.duration) {
            if time_ms < 0.0 {
                return None;
            }
            self.timing.duration_ms = time_ms;
            return Some(());
        }
        first(&mut self.delay).then(|| self.timing.delay_ms = time_ms)
    }

    fn read_iteration_count(&mut self, word: &str, lower: &str) -> Option<()> {
        if !first(&mut self.iteration) {
            return (lower == "infinite").then(|| self.claim_name(css_unescape(word)))?;
        }
        self.timing.iteration_count = if lower == "infinite" {
            AnimationIterationCount::Infinite
        } else {
            let count = lower.parse::<f64>().ok()?;
            if !count.is_finite() || count < 0.0 {
                return None;
            }
            AnimationIterationCount::Finite(count)
        };
        Some(())
    }
}

fn direction_keyword(lower: &str) -> Option<AnimationDirection> {
    match lower {
        "normal" => Some(AnimationDirection::Normal),
        "reverse" => Some(AnimationDirection::Reverse),
        "alternate" => Some(AnimationDirection::Alternate),
        "alternate-reverse" => Some(AnimationDirection::AlternateReverse),
        _ => None,
    }
}

fn fill_mode_keyword(lower: &str) -> Option<AnimationFillMode> {
    match lower {
        "forwards" => Some(AnimationFillMode::Forwards),
        "backwards" => Some(AnimationFillMode::Backwards),
        "both" => Some(AnimationFillMode::Both),
        _ => None,
    }
}

fn play_state_keyword(lower: &str) -> Option<AnimationPlayState> {
    match lower {
        "running" => Some(AnimationPlayState::Running),
        "paused" => Some(AnimationPlayState::Paused),
        _ => None,
    }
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

/// The timing of one animation that starts with its first keyframe at progress zero.
/// Every `cubic-bezier()` gives zero there. A custom linear() function and steps() can give
/// another progress, so they stay unproven.
pub fn first_keyframe_timing(raw: &str) -> Option<SingleAnimationTiming> {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("step-start") || lower.contains('\\') {
        return None;
    }
    let mut functions = lower.split('(');
    let mut before = functions.next()?;
    for function in functions {
        if !before.ends_with("cubic-bezier") {
            return None;
        }
        let (points, rest) = function.split_once(')')?;
        let points: Vec<f64> = (points.split(','))
            .map(|point| point.trim().parse().ok().filter(|n: &f64| n.is_finite()))
            .collect::<Option<_>>()?;
        let [x1, _, x2, _] = points.as_slice() else {
            return None;
        };
        if ![x1, x2].iter().all(|x| (0.0..=1.0).contains(*x)) {
            return None;
        }
        before = rest;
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
        && timing.duration_ms > 0.0)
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
    fn only_an_easing_that_starts_at_zero_shows_the_first_keyframe() {
        let known = |raw| super::first_keyframe_timing(raw).is_some();
        assert!(known("up 1s forwards paused"));
        assert!(known("up .8s cubic-bezier(.4, 0, .2, 1) 100ms both"));
        for raw in [
            "up 1s steps(2, jump-start)",
            "up 1s step-start",
            "up 1s linear(.5, 1)",
            "up 1s cubic-bezier(2, 0, .2, 1)",
            "up 1s cubic-bezier(.4, 0, .2)",
            "up 1s reverse",
            "up 1s infinite",
            "up 0s both",
            "up 1s, down 1s",
        ] {
            assert!(!known(raw), "{raw}");
        }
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
