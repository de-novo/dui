//! CSS animation evidence for layout-read scoping.
//!
//! The cascade keeps `animation` as an unmodeled declaration. This module interprets the
//! winning declaration after expansion's per-element custom-property substitution and
//! classifies the possible keyframe effects. Timing is evidence only for finishedness:
//! an unproven or infinite animation never becomes finished, but the property class of
//! its keyframes still bounds what it can change.

use dui_core::source_model as sm;
use dui_css::animation::{
    AnimationDirection, AnimationFillMode, AnimationIterationCount, AnimationPlayState,
    AnimationTimings, SingleAnimationTiming,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// How far an element's applied animations can reach in layout evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AnimationLayoutEffect {
    /// No animation effect (including a proven finished animation whose fill does not
    /// retain a value).
    Inert,
    /// Only paint or non-layout effects. No layout-read guard is needed.
    Paint,
    /// Transform-family effects. Box layout is unchanged, but transformed visual
    /// rectangles and transformed scrollable overflow remain unproven.
    Transform,
    /// A layout or unknown effect. Keep the broad layout guard.
    Layout,
}

fn unprefixed(property: &str) -> &str {
    property.strip_prefix("-webkit-").unwrap_or(property)
}

pub(crate) fn animation_css_property(property: &str) -> bool {
    let property = unprefixed(property);
    property == "animation" || property.starts_with("animation-")
}

fn shorthand_property(property: &str) -> bool {
    unprefixed(property) == "animation"
}

fn recognized_animation_property(property: &str) -> bool {
    matches!(
        unprefixed(property),
        "animation-name"
            | "animation-duration"
            | "animation-delay"
            | "animation-iteration-count"
            | "animation-direction"
            | "animation-fill-mode"
            | "animation-play-state"
            | "animation-timing-function"
            | "animation-timeline"
            | "animation-composition"
    )
}

fn inline_animation_value_matches(declared: &str, actual: &str) -> bool {
    actual == declared
        || (declared.eq_ignore_ascii_case("none") && actual.eq_ignore_ascii_case("none"))
}

fn strip_inline_importance(value: &str) -> &str {
    let trimmed = value.trim();
    let suffix = "!important";
    if trimmed.len() >= suffix.len()
        && trimmed[trimmed.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
    {
        trimmed[..trimmed.len() - suffix.len()].trim_end()
    } else {
        trimmed
    }
}

/// Check the original inline declaration list before trusting the executed style object.
/// The object representation loses duplicate declarations and importance order. Accept
/// exactly one animation declaration, matching the one unmodeled winner being evaluated;
/// richer inline animation evidence stays conservative rather than reconstructing a
/// second cascade here.
fn inline_animation_evidence_valid(element: &sm::Element, entries: &[&sm::UnmodeledStyle]) -> bool {
    let [winner] = entries else {
        return false;
    };
    if winner.syntax != sm::StyleSyntax::Inline {
        return true;
    }
    let Some(sm::Expr::Literal {
        value: Value::String(raw),
    }) = element.props.get("data-dui-execution-inline-style")
    else {
        return false;
    };
    if raw.contains("/*") || raw.contains('\\') {
        return false;
    }
    let declared = super::declaration_value_text(&winner.text);
    let mut matching = false;
    for part in dui_css::split_declarations(raw) {
        let Some((key, value)) = part.split_once(':') else {
            return false;
        };
        let key = key.trim().to_ascii_lowercase();
        if animation_css_property(&key) || key == "all" {
            if matching
                || key != winner.css_property.as_str()
                || !inline_animation_value_matches(declared, strip_inline_importance(value))
            {
                return false;
            }
            matching = true;
        }
    }
    matching
}

fn winner_value(entry: &sm::UnmodeledStyle) -> Option<String> {
    let (name, _) = entry.text.split_once(':')?;
    if !name.trim().eq_ignore_ascii_case(&entry.css_property) {
        return None;
    }
    let raw = super::declaration_value_text(&entry.text);
    if raw.to_ascii_lowercase().contains("var(") && entry.substituted_value.is_none() {
        return None;
    }
    Some(
        entry
            .substituted_value
            .clone()
            .unwrap_or_else(|| raw.to_owned()),
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord)]
enum KeyframeClass {
    Paint,
    Transform,
    Layout,
}

fn keyframe_property_class(property: &str) -> KeyframeClass {
    if property == "all" || property.starts_with("--") {
        return KeyframeClass::Layout;
    }
    let effect = dui_css::property_effects::classify(property);
    if effect.transform_family {
        KeyframeClass::Transform
    } else if effect.affects_layout {
        KeyframeClass::Layout
    } else {
        KeyframeClass::Paint
    }
}

enum KeyframesLookup {
    /// No rule with the name exists in a complete cascade: CSS Animations 1 §4.1 then
    /// gives no animation at all, so there is nothing to guard against.
    NoMatchingRule,
    Class(KeyframeClass),
    /// The cascade is incomplete, or extraction could not bound the rule's properties.
    Unknown,
}

/// Union the possible effects of every keyframes rule with a name. Duplicate rules are
/// cascading definitions, but without resolving which one wins here the union is the
/// conservative bound: one layout or unknown property anywhere keeps the broad guard.
fn keyframes_effect(cascade: Option<&sm::BuiltCssCascade>, name: &str) -> KeyframesLookup {
    let Some(table) = cascade.filter(|table| table.unknown_sheets.is_empty()) else {
        return KeyframesLookup::Unknown;
    };
    let mut seen = false;
    let mut class = KeyframeClass::Paint;
    for frames in table.keyframes.iter().filter(|frames| frames.name == name) {
        seen = true;
        if frames.properties_unknown || frames.properties.is_empty() {
            return KeyframesLookup::Class(KeyframeClass::Layout);
        }
        for property in &frames.properties {
            class = class.max(keyframe_property_class(property));
        }
    }
    if seen {
        KeyframesLookup::Class(class)
    } else {
        KeyframesLookup::NoMatchingRule
    }
}

struct TimedAnimation {
    timing: SingleAnimationTiming,
    timing_proven: bool,
}

fn coordinated<T: Clone>(values: Option<Vec<T>>, default: T, len: usize) -> Option<Vec<T>> {
    match values {
        None => Some(vec![default; len]),
        Some(values) if !values.is_empty() => Some(
            (0..len)
                .map(|index| values[index % values.len()].clone())
                .collect(),
        ),
        Some(_) => None,
    }
}

fn longhand_timings(values: &BTreeMap<&str, String>) -> Option<Vec<TimedAnimation>> {
    let names = values
        .get("animation-name")
        .and_then(|raw| dui_css::animation::animation_name_values(raw))?;
    let len = names.len();
    let mut out = Vec::new();
    for (index, name) in names.into_iter().enumerate() {
        let mut timing = SingleAnimationTiming {
            name,
            ..SingleAnimationTiming::default()
        };
        let mut proven = true;
        if let Some(raw) = values.get("animation-duration") {
            match dui_css::animation::animation_duration_values(raw)
                .and_then(|items| coordinated(Some(items), 0.0, len))
            {
                Some(items) => timing.duration_ms = items[index],
                None => proven = false,
            }
        }
        if let Some(raw) = values.get("animation-delay") {
            match dui_css::animation::animation_delay_values(raw)
                .and_then(|items| coordinated(Some(items), 0.0, len))
            {
                Some(items) => timing.delay_ms = items[index],
                None => proven = false,
            }
        }
        if let Some(raw) = values.get("animation-iteration-count") {
            match dui_css::animation::animation_iteration_count_values(raw).and_then(|items| {
                coordinated(Some(items), AnimationIterationCount::Finite(1.0), len)
            }) {
                Some(items) => timing.iteration_count = items[index],
                None => proven = false,
            }
        }
        if let Some(raw) = values.get("animation-direction") {
            match dui_css::animation::animation_direction_values(raw)
                .and_then(|items| coordinated(Some(items), AnimationDirection::Normal, len))
            {
                Some(items) => timing.direction = items[index],
                None => proven = false,
            }
        }
        if let Some(raw) = values.get("animation-fill-mode") {
            match dui_css::animation::animation_fill_mode_values(raw)
                .and_then(|items| coordinated(Some(items), AnimationFillMode::None, len))
            {
                Some(items) => timing.fill_mode = items[index],
                None => proven = false,
            }
        }
        if let Some(raw) = values.get("animation-play-state") {
            match dui_css::animation::animation_play_state_values(raw)
                .and_then(|items| coordinated(Some(items), AnimationPlayState::Running, len))
            {
                Some(items) => timing.play_state = items[index],
                None => proven = false,
            }
        }
        if let Some(raw) = values.get("animation-timeline") {
            match dui_css::animation::animation_document_timeline_values(raw)
                .and_then(|items| coordinated(Some(items), true, len))
            {
                Some(items) => timing.document_timeline = items[index],
                None => proven = false,
            }
        }
        out.push(TimedAnimation {
            timing,
            timing_proven: proven,
        });
    }
    Some(out)
}

fn element_timings(values: &BTreeMap<&str, String>) -> Option<Vec<TimedAnimation>> {
    if let Some(raw) = values.get("animation") {
        let AnimationTimings::Items(items) = dui_css::animation::animation_shorthand_timings(raw)
        else {
            return None;
        };
        return Some(
            items
                .into_iter()
                .map(|timing| {
                    let proven = timing.document_timeline;
                    TimedAnimation {
                        timing,
                        timing_proven: proven,
                    }
                })
                .collect(),
        );
    }
    longhand_timings(values)
}

/// The proven minimum age of every animation visible in the measured state. Effects start
/// or change only when an input the style system reads changes — a document mutation, a
/// form-control IDL state change or a CSSOM write — so the quiet window ending at the
/// capture — not the absolute document clock — bounds how long any animation can have run.
/// An exact selected state carries its measured window; combined execution describes the
/// settled document, whose offered settle state carries the quiet window by construction.
fn execution_quiet_ms(time: Option<&sm::ExecutionTimeEvidence>) -> Option<u64> {
    if let Some(selection) = time.and_then(|time| time.selection.as_ref()) {
        return selection.quiet_ms;
    }
    time.and_then(|time| time.offered.first())
        .filter(|state| state.kind == "settle")
        .and_then(|state| state.quiet_ms)
}

/// CSS Animations 1 §4.4/§4.7/§4.8: active duration is duration times iteration count,
/// shifted by delay. Paused animations and non-document timelines never count as finished
/// here.
fn finished_on_document_clock(animation: &TimedAnimation, quiet_ms: Option<u64>) -> bool {
    let Some(quiet_ms) = quiet_ms else {
        return false;
    };
    if !animation.timing_proven
        || !animation.timing.document_timeline
        || animation.timing.play_state == AnimationPlayState::Paused
    {
        return false;
    }
    let AnimationIterationCount::Finite(count) = animation.timing.iteration_count else {
        return false;
    };
    let end_ms = animation.timing.delay_ms + animation.timing.duration_ms * count;
    end_ms <= quiet_ms as f64 + 1e-6
}

fn item_effect(
    animation: &TimedAnimation,
    cascade: Option<&sm::BuiltCssCascade>,
    quiet_ms: Option<u64>,
) -> AnimationLayoutEffect {
    let Some(name) = animation.timing.name.as_deref() else {
        return AnimationLayoutEffect::Inert;
    };
    let class = match keyframes_effect(cascade, name) {
        // The animation does not exist, so no fill mode can retain anything either.
        KeyframesLookup::NoMatchingRule => return AnimationLayoutEffect::Inert,
        KeyframesLookup::Unknown => KeyframeClass::Layout,
        KeyframesLookup::Class(class) => class,
    };
    if finished_on_document_clock(animation, quiet_ms)
        && matches!(
            animation.timing.fill_mode,
            AnimationFillMode::None | AnimationFillMode::Backwards
        )
    {
        return AnimationLayoutEffect::Inert;
    }
    match class {
        KeyframeClass::Paint => AnimationLayoutEffect::Paint,
        KeyframeClass::Transform => AnimationLayoutEffect::Transform,
        KeyframeClass::Layout => AnimationLayoutEffect::Layout,
    }
}

fn combine_effect(
    current: AnimationLayoutEffect,
    next: AnimationLayoutEffect,
) -> AnimationLayoutEffect {
    use AnimationLayoutEffect as E;
    match (current, next) {
        (E::Layout, _) | (_, E::Layout) => E::Layout,
        (E::Transform, _) | (_, E::Transform) => E::Transform,
        (E::Paint, _) | (_, E::Paint) => E::Paint,
        _ => E::Inert,
    }
}

/// The timing lanes the shorthand participates in. `animation-timing-function` and
/// `animation-composition` change interpolation, never the reach of the keyframes, so
/// they are not lanes here.
const CONTESTED_LANES: [&str; 8] = [
    "animation-name",
    "animation-duration",
    "animation-delay",
    "animation-iteration-count",
    "animation-direction",
    "animation-fill-mode",
    "animation-play-state",
    "animation-timeline",
];

/// Shorthand/longhand competition without recovered cascade order. The shorthand resets
/// every lane at its own position, so each contested lane independently takes either the
/// shorthand-implied or the longhand value. Enumerating every combination is exact for
/// effect purposes: the union over all of them never misses the resolution the cascade
/// actually picked, and agreement across combinations needs no order at all. The lane
/// set is fixed, so the enumeration is bounded at 2^8 combinations.
fn contested_shorthand_effect(
    shorthand_raw: &str,
    values: &BTreeMap<&str, String>,
    cascade: Option<&sm::BuiltCssCascade>,
    quiet_ms: Option<u64>,
) -> AnimationLayoutEffect {
    let AnimationTimings::Items(items) =
        dui_css::animation::animation_shorthand_timings(shorthand_raw)
    else {
        return AnimationLayoutEffect::Layout;
    };
    if items.is_empty() {
        return AnimationLayoutEffect::Layout;
    }
    type Lane = Vec<Option<String>>;
    let shorthand_lane = |pick: fn(&SingleAnimationTiming) -> Option<String>| -> Lane {
        items.iter().map(pick).collect()
    };
    // Parse every contested longhand lane once. A lane that cannot be parsed makes the
    // combinations choosing it unproven, which the union turns into the broad guard.
    let mut longhands: BTreeMap<&str, Option<Lane>> = BTreeMap::new();
    for lane in CONTESTED_LANES {
        let Some(raw) = values.get(lane) else {
            continue;
        };
        let parsed = match lane {
            "animation-name" => dui_css::animation::animation_name_values(raw),
            _ => {
                // Non-name lanes are numeric or enumerated; represent them as strings
                // losslessly and reparse per item below.
                lane_words(raw)
            }
        };
        longhands.insert(lane, parsed);
    }
    if longhands
        .values()
        .any(|lane| lane.as_ref().is_none_or(|words| words.is_empty()))
    {
        return AnimationLayoutEffect::Layout;
    }
    let contested: Vec<&str> = longhands.keys().copied().collect();
    let combinations = 1u32.checked_shl(contested.len() as u32);
    let Some(combinations) = combinations else {
        return AnimationLayoutEffect::Layout;
    };
    let shorthand_names: Lane = shorthand_lane(|timing| timing.name.clone());
    let mut effect = AnimationLayoutEffect::Inert;
    for combination in 0..combinations {
        let mut combo_effect = AnimationLayoutEffect::Inert;
        let longhand_names = contested
            .iter()
            .position(|lane| *lane == "animation-name")
            .filter(|bit| combination & (1 << bit) != 0)
            .and_then(|_| longhands["animation-name"].clone());
        let pick_names = longhand_names.unwrap_or_else(|| shorthand_names.clone());
        if pick_names.is_empty() {
            return AnimationLayoutEffect::Layout;
        }
        let len = pick_names.len();
        for index in 0..len {
            let base = &items[index % items.len()];
            let mut timing = SingleAnimationTiming {
                name: pick_names[index].clone(),
                ..base.clone()
            };
            // Inside one combination every lane value is determined, so the timing is
            // proven unless a chosen longhand entry fails to parse. A non-document
            // timeline already excludes finishedness on its own.
            let mut proven = true;
            for (bit, lane) in contested.iter().enumerate() {
                if *lane == "animation-name" {
                    continue;
                }
                if combination & (1 << bit) == 0 {
                    continue;
                }
                let Some(words) = &longhands[lane] else {
                    return AnimationLayoutEffect::Layout;
                };
                let Some(word) = words.get(index % words.len()).and_then(Clone::clone) else {
                    return AnimationLayoutEffect::Layout;
                };
                if !apply_lane_word(&mut timing, lane, &word) {
                    proven = false;
                }
            }
            combo_effect = combine_effect(
                combo_effect,
                item_effect(
                    &TimedAnimation {
                        timing,
                        timing_proven: proven,
                    },
                    cascade,
                    quiet_ms,
                ),
            );
        }
        effect = combine_effect(effect, combo_effect);
    }
    effect
}

fn lane_words(raw: &str) -> Option<Vec<Option<String>>> {
    dui_css::evaluation::split_top_level(raw, ',').map(|parts| {
        parts
            .into_iter()
            .map(|part| {
                let part = part.trim();
                (!part.is_empty()).then(|| part.to_owned())
            })
            .collect()
    })
}

/// Reparse one coordinated longhand list entry into the timing lane. Mirrors the
/// lane parsers in `longhand_timings`; a word that does not parse leaves the lane at
/// the shorthand value and marks the combination unproven instead of guessing.
fn apply_lane_word(timing: &mut SingleAnimationTiming, lane: &str, word: &str) -> bool {
    match lane {
        "animation-duration" => dui_css::animation::animation_duration_values(word)
            .and_then(|items| items.first().copied())
            .map(|value| timing.duration_ms = value)
            .is_some(),
        "animation-delay" => dui_css::animation::animation_delay_values(word)
            .and_then(|items| items.first().copied())
            .map(|value| timing.delay_ms = value)
            .is_some(),
        "animation-iteration-count" => dui_css::animation::animation_iteration_count_values(word)
            .and_then(|items| items.first().copied())
            .map(|value| timing.iteration_count = value)
            .is_some(),
        "animation-direction" => dui_css::animation::animation_direction_values(word)
            .and_then(|items| items.first().copied())
            .map(|value| timing.direction = value)
            .is_some(),
        "animation-fill-mode" => dui_css::animation::animation_fill_mode_values(word)
            .and_then(|items| items.first().copied())
            .map(|value| timing.fill_mode = value)
            .is_some(),
        "animation-play-state" => dui_css::animation::animation_play_state_values(word)
            .and_then(|items| items.first().copied())
            .map(|value| timing.play_state = value)
            .is_some(),
        "animation-timeline" => dui_css::animation::animation_document_timeline_values(word)
            .and_then(|items| items.first().copied())
            .map(|value| timing.document_timeline = value)
            .is_some(),
        _ => false,
    }
}

/// Evaluate the element's winning animation declarations. The input values are the
/// per-element substituted values exposed in `unmodeledStyle`; an unresolved `var()`
/// therefore remains a broad guard instead of being parsed as raw text.
pub(crate) fn animation_effect(
    element: &sm::Element,
    cascade: Option<&sm::BuiltCssCascade>,
    time: Option<&sm::ExecutionTimeEvidence>,
) -> AnimationLayoutEffect {
    if element
        .unmodeled_style
        .iter()
        .any(|entry| entry.css_property == "all")
    {
        return AnimationLayoutEffect::Layout;
    }
    let entries: Vec<&sm::UnmodeledStyle> = element
        .unmodeled_style
        .iter()
        .filter(|entry| animation_css_property(&entry.css_property))
        .collect();
    if entries.is_empty() {
        return AnimationLayoutEffect::Inert;
    }
    if entries
        .iter()
        .any(|entry| entry.syntax == sm::StyleSyntax::Inline)
        && !inline_animation_evidence_valid(element, &entries)
    {
        return AnimationLayoutEffect::Layout;
    }
    if entries.iter().any(|entry| {
        !matches!(
            entry.syntax,
            sm::StyleSyntax::Inline | sm::StyleSyntax::Stylesheet
        )
    }) {
        return AnimationLayoutEffect::Layout;
    }
    let mut lanes: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for entry in entries {
        let canonical = unprefixed(&entry.css_property);
        if !shorthand_property(canonical) && !recognized_animation_property(canonical) {
            return AnimationLayoutEffect::Layout;
        }
        let lane = if shorthand_property(canonical) {
            "animation"
        } else {
            canonical
        };
        let Some(value) = winner_value(entry) else {
            return AnimationLayoutEffect::Layout;
        };
        lanes.entry(lane).or_default().push(value);
    }
    // Vendor-prefixed winners alias the unprefixed property in every current engine
    // (WHATWG Compatibility Standard §3.4), so the same lane can win more than once.
    // Identical values resolve the same way under either winner; distinct longhand
    // values cannot be ordered locally and stay unproven.
    let mut values: BTreeMap<&str, String> = BTreeMap::new();
    let mut shorthand_raws: Vec<String> = Vec::new();
    for (lane, mut raws) in lanes {
        raws.sort();
        raws.dedup();
        if raws.len() == 1 {
            values.insert(lane, raws.into_iter().next().unwrap_or_default());
        } else if lane == "animation" {
            shorthand_raws = raws;
        } else {
            return AnimationLayoutEffect::Layout;
        }
    }
    let quiet_ms = execution_quiet_ms(time);
    if !shorthand_raws.is_empty() {
        if values.contains_key("animation") {
            return AnimationLayoutEffect::Layout;
        }
        return shorthand_raws
            .iter()
            .map(|raw| contested_shorthand_effect(raw, &values, cascade, quiet_ms))
            .fold(AnimationLayoutEffect::Inert, combine_effect);
    }
    let contested = values.contains_key("animation") && values.len() != 1;
    if contested {
        return contested_shorthand_effect(&values["animation"], &values, cascade, quiet_ms);
    }
    let Some(items) = element_timings(&values) else {
        return AnimationLayoutEffect::Layout;
    };
    items
        .iter()
        .map(|item| item_effect(item, cascade, quiet_ms))
        .fold(AnimationLayoutEffect::Inert, combine_effect)
}

/// All animation declaration property names on the element, used only to discharge the
/// unmodeled layout guard after `animation_effect` has bounded their effect.
pub(crate) fn animation_declaration_properties(element: &sm::Element) -> BTreeSet<String> {
    element
        .unmodeled_style
        .iter()
        .filter(|entry| animation_css_property(&entry.css_property))
        .map(|entry| entry.css_property.clone())
        .collect()
}
