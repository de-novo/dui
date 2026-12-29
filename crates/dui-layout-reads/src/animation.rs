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

pub(super) fn unprefixed(property: &str) -> &str {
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
            | "animation-range"
            | "animation-range-start"
            | "animation-range-end"
    )
}

fn interpolation_only_animation_property(canonical: &str) -> bool {
    matches!(
        canonical,
        "animation-timing-function" | "animation-composition"
    )
}

fn range_animation_property(canonical: &str) -> bool {
    matches!(
        canonical,
        "animation-range" | "animation-range-start" | "animation-range-end"
    )
}

fn name_bearing_animation_property(canonical: &str) -> bool {
    matches!(canonical, "animation" | "animation-name")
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
/// exactly one inline animation declaration, matching the one inline unmodeled winner
/// being evaluated (while permitting stylesheet animation winners to coexist); richer
/// inline animation evidence stays conservative rather than reconstructing a second
/// cascade here.
fn inline_animation_evidence_valid(element: &sm::Element, entries: &[&sm::UnmodeledStyle]) -> bool {
    let inline_entries: Vec<&sm::UnmodeledStyle> = entries
        .iter()
        .copied()
        .filter(|entry| entry.syntax == sm::StyleSyntax::Inline)
        .collect();
    let [winner] = inline_entries.as_slice() else {
        return false;
    };
    let Some(sm::Expr::Literal {
        value: Value::String(raw),
    }) = element.props.get("data-dui-execution-inline-style")
    else {
        return false;
    };
    if raw.contains("/*") || raw.contains('\\') {
        return false;
    }
    let declared = super::unmodeled_values::declaration_value_text(&winner.text);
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
    let raw = super::unmodeled_values::declaration_value_text(&entry.text);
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
pub(super) enum KeyframeClass {
    Paint,
    Transform,
    Layout,
}

pub(super) fn is_animation_property(property: &str) -> bool {
    matches!(
        property,
        "animation"
            | "animation-name"
            | "animation-duration"
            | "animation-timing-function"
            | "animation-delay"
            | "animation-iteration-count"
            | "animation-direction"
            | "animation-fill-mode"
            | "animation-play-state"
            | "animation-composition"
            | "animation-timeline"
            | "animation-range"
            | "animation-range-start"
            | "animation-range-end"
            | "-webkit-animation"
            | "-webkit-animation-name"
            | "-webkit-animation-duration"
            | "-webkit-animation-timing-function"
            | "-webkit-animation-delay"
            | "-webkit-animation-iteration-count"
            | "-webkit-animation-direction"
            | "-webkit-animation-fill-mode"
            | "-webkit-animation-play-state"
    )
}

pub(super) fn keyframe_property_class(property: &str) -> KeyframeClass {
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
    let mut any_property = false;
    let mut class = KeyframeClass::Paint;
    for frames in table.keyframes.iter().filter(|frames| frames.name == name) {
        seen = true;
        if frames.properties_unknown {
            return KeyframesLookup::Class(KeyframeClass::Layout);
        }
        for property in &frames.properties {
            any_property = true;
            class = class.max(keyframe_property_class(property));
        }
    }
    if seen && any_property {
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
    // Parse every contested longhand lane once. An unparseable `animation-name` makes
    // keyframe reach unknown (`Layout`), whereas an unparseable non-name timing lane only
    // makes finishedness unproven while still bounding keyframe properties.
    let mut longhands: BTreeMap<&str, Lane> = BTreeMap::new();
    let mut lane_timing_unproven = false;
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
        match parsed {
            Some(words) if !words.is_empty() => {
                longhands.insert(lane, words);
            }
            _ if lane == "animation-name" => return AnimationLayoutEffect::Layout,
            _ => {
                lane_timing_unproven = true;
            }
        }
    }
    let effective_quiet_ms = (!lane_timing_unproven).then_some(quiet_ms).flatten();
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
            .map(|_| longhands["animation-name"].clone());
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
                let words = &longhands[lane];
                let Some(word) = words.get(index % words.len()).and_then(Clone::clone) else {
                    proven = false;
                    continue;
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
                    effective_quiet_ms,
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

/// The one `@keyframes` rule of this name, if it does nothing but move and fade.
fn moving_keyframes<'t>(
    table: &'t sm::BuiltCssCascade,
    name: &str,
) -> Option<&'t sm::BuiltCssKeyframes> {
    let mut definitions = table.keyframes.iter().filter(|k| k.name == name);
    let frame = definitions.next()?;
    let plain = definitions.next().is_none()
        && !frame.properties_unknown
        && frame.properties.iter().any(|p| p == "transform")
        && (frame.properties.iter()).all(|p| matches!(p.as_str(), "transform" | "opacity"));
    plain.then_some(frame)
}

/// Whether another declaration than `transform` and `animation` can move the element.
fn moved_otherwise(element: &sm::Element, untransitioned: bool) -> bool {
    element.unmodeled_style.iter().any(|d| {
        let property = unprefixed(&d.css_property);
        matches!(
            property,
            "all" | "transform" | "translate" | "rotate" | "scale"
        ) || property.starts_with("transition") && !untransitioned && !no_transition(d)
    })
}

/// Whether a declaration alone starts no transition. One starts only when its duration and
/// delay together are above zero (CSS Transitions 1 §3), and the initial duration is zero.
fn no_transition(declaration: &sm::UnmodeledStyle) -> bool {
    unprefixed(&declaration.css_property) == "transition-delay"
        && winner_value(declaration)
            .and_then(|value| dui_css::animation::animation_delay_values(&value))
            .is_some_and(|delays| delays.iter().all(|delay| *delay <= 0.0))
}

/// The rules that decide about an element's own `transform`, collected once for a table.
pub(super) struct TransformRules<'t> {
    /// An important declaration stands above every animation (CSS Cascade 5 §6.1). An important
    /// `none` leaves no trace in an element's style, so one anywhere counts.
    important: bool,
    declared: Vec<&'t sm::BuiltCssDeclaration>,
    /// No transition of a property that places a box can have started in the document.
    untransitioned: bool,
}

impl<'t> TransformRules<'t> {
    pub(super) fn of(
        table: &'t sm::BuiltCssCascade,
        changes: Option<&super::DocumentChanges>,
    ) -> Self {
        let mut rules = Self {
            important: false,
            declared: Vec::new(),
            untransitioned: changes.is_some_and(|changes| changes.start_no_transition(table)),
        };
        for declaration in table.rules.iter().flat_map(|rule| &rule.declarations) {
            let property = unprefixed(&declaration.css_property);
            rules.important |= declaration.important && matches!(property, "all" | "transform");
            if declaration.css_property == "transform" {
                rules.declared.push(declaration);
            }
        }
        rules
    }
}

fn animation_entries(element: &sm::Element) -> Vec<&sm::UnmodeledStyle> {
    (element.unmodeled_style.iter())
        .filter(|d| animation_css_property(&d.css_property))
        .collect()
}

/// At zero duration and zero delay, even the first document-clock
/// sample is in the after phase. Never use a later settle time here.
pub(super) fn sampled_translation(
    element: &sm::Element,
    table: &sm::BuiltCssCascade,
) -> Option<(f64, f64)> {
    let has_own = (element.style.iter()).any(|d| d.property == sm::StyleProperty::Transform);
    if !table.unknown_sheets.is_empty() || has_own || moved_otherwise(element, false) {
        return None;
    }
    let entries = animation_entries(element);
    let shorthand = (entries.iter().copied()).find(|d| d.css_property == "animation")?;
    if shorthand.syntax != sm::StyleSyntax::Stylesheet {
        return None;
    }
    let timing = dui_css::animation::retained_translation_timing(&winner_value(shorthand)?)?;
    match entries.len() {
        1 if timing.duration_ms == 0.0 => {}
        2 if inline_animation_evidence_valid(element, &entries) => {
            // Inline normal beats a normal stylesheet shorthand only.
            let duration = entries.iter().find(|d| {
                d.syntax == sm::StyleSyntax::Inline && d.css_property == "animation-duration"
            })?;
            if dui_css::animation::animation_duration_values(&winner_value(duration)?)?.as_slice()
                != [0.0]
            {
                return None;
            }
            let mut rules = table
                .rules
                .iter()
                .flat_map(|r| &r.declarations)
                .filter(|d| d.css_property == "animation" && d.from.location == shorthand.location);
            if rules.next()?.important || rules.any(|d| d.important) {
                return None;
            }
        }
        _ => return None,
    }
    let end = moving_keyframes(table, &timing.name?)?
        .unconditional_end_translation
        .as_ref()
        .filter(|end| end.z.is_none())?;
    [&end.x, &end.y]
        .iter()
        .all(|axis| axis.unit == sm::LengthUnit::Px && axis.value.is_finite())
        .then_some((end.x.value, end.y.value))
}

fn plain_offset(translation: &sm::TranslateAxes, rem: f64) -> Option<(f64, f64)> {
    let resolve = |axis: &sm::Length| {
        let value = if axis.unit == sm::LengthUnit::Px {
            axis.value
        } else if axis.unit == sm::LengthUnit::Rem {
            axis.value * rem
        } else {
            return None;
        };
        value.is_finite().then_some(value)
    };
    (translation.z.is_none()).then_some(())?;
    Some((resolve(&translation.x)?, resolve(&translation.y)?))
}

/// The move by the element's own `transform` where no animation applies. A keyframe value may
/// stand in the element's style by now, so only the rule that declares it can tell.
fn own_offset(element: &sm::Element, rules: &TransformRules<'_>, rem: f64) -> Option<(f64, f64)> {
    let mut own = (element.style.iter()).filter(|d| d.property == sm::StyleProperty::Transform);
    let Some(transform) = own.next() else {
        return Some((0.0, 0.0));
    };
    let waits = matches!(&transform.value, sm::StyleValue::Unresolved { reason, .. }
        if reason == dui_css::animation::KEYFRAME_UNCERTAINTY);
    if !waits || own.next().is_some() || transform.when.is_some() {
        return None;
    }
    let mut declared = (rules.declared.iter()).filter(|d| d.from == transform.from);
    let value = match declared.next()?.longhands.as_slice() {
        [only] => &only.value,
        _ => return None,
    };
    if declared.any(|d| !matches!(d.longhands.as_slice(), [only] if only.value == *value)) {
        return None;
    }
    let sm::StyleValue::Transforms { operations } = value else {
        return None;
    };
    match operations.as_slice() {
        [] => Some((0.0, 0.0)),
        [sm::TransformOperation::Translate(operation)] => plain_offset(&operation.translate, rem),
        _ => None,
    }
}

fn inline_transform(element: &sm::Element) -> bool {
    (element.style.iter()).any(|d| {
        d.property == sm::StyleProperty::Transform && d.from.syntax != sm::StyleSyntax::Stylesheet
    })
}

/// Only the document-clock origin proves zero progress. A paused animation is there as well.
/// During a delay the first keyframe applies only with a backwards fill, otherwise the
/// element is where its own `transform` puts it. The cascade order of a shorthand and of
/// separate or inline delays is not known here, so each of them has to give the same place.
pub(super) fn first_frame(
    element: &sm::Element,
    table: &sm::BuiltCssCascade,
    rules: &TransformRules<'_>,
    rem: f64,
) -> Option<(f64, f64)> {
    if !table.unknown_sheets.is_empty()
        || moved_otherwise(element, rules.untransitioned)
        || rules.important
        || inline_transform(element)
        || !(rem.is_finite() && rem > 0.0)
    {
        return None;
    }
    let mut shorthand = None;
    let mut delays = Vec::new();
    let entries = animation_entries(element);
    for entry in &entries {
        let inline_delay = entry.syntax == sm::StyleSyntax::Inline
            && entry.css_property == "animation-delay"
            && inline_animation_evidence_valid(element, &entries);
        if entry.syntax != sm::StyleSyntax::Stylesheet && !inline_delay {
            return None;
        }
        let value = winner_value(entry)?;
        match entry.css_property.as_str() {
            "animation" => shorthand = Some(dui_css::animation::first_keyframe_timing(&value)?),
            "animation-delay" => {
                let values = dui_css::animation::animation_delay_values(&value)?;
                let [delay] = values.as_slice() else {
                    return None;
                };
                delays.push(*delay);
            }
            // Paused or running, the progress is zero.
            "animation-play-state" => {
                dui_css::animation::animation_play_state_values(&value)?;
            }
            _ => return None,
        }
    }
    let timing = shorthand?;
    let start = moving_keyframes(table, timing.name.as_deref()?)?
        .unconditional_start_translation
        .as_ref()
        .and_then(|start| plain_offset(start, rem))?;
    let fills = matches!(
        timing.fill_mode,
        AnimationFillMode::Both | AnimationFillMode::Backwards
    );
    let place = |delay: f64| match delay {
        delay if delay.is_nan() || delay < 0.0 => None,
        delay if delay == 0.0 || fills => Some(start),
        _ => own_offset(element, rules, rem),
    };
    let first = place(timing.delay_ms)?;
    (delays.into_iter().all(|delay| place(delay) == Some(first))).then_some(first)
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
    let mut timing_unproven = false;
    for entry in entries {
        let canonical = unprefixed(&entry.css_property);
        if !shorthand_property(canonical) && !recognized_animation_property(canonical) {
            return AnimationLayoutEffect::Layout;
        }
        if interpolation_only_animation_property(canonical) {
            continue;
        }
        if range_animation_property(canonical) {
            timing_unproven = true;
            continue;
        }
        let lane = if shorthand_property(canonical) {
            "animation"
        } else {
            canonical
        };
        let Some(value) = winner_value(entry) else {
            if name_bearing_animation_property(lane) {
                return AnimationLayoutEffect::Layout;
            }
            timing_unproven = true;
            continue;
        };
        lanes.entry(lane).or_default().push(value);
    }
    // Vendor-prefixed winners alias the unprefixed property in every current engine
    // (WHATWG Compatibility Standard §3.4), so the same lane can win more than once.
    // Identical values resolve the same way under either winner; distinct name values
    // stay unproven (`Layout`), while distinct timing-longhand values only prevent
    // document-clock finishedness so paint-only and transform-only keyframes still scope.
    let mut values: BTreeMap<&str, String> = BTreeMap::new();
    let mut shorthand_raws: Vec<String> = Vec::new();
    for (lane, mut raws) in lanes {
        raws.sort();
        raws.dedup();
        if raws.len() == 1 {
            values.insert(lane, raws.into_iter().next().unwrap_or_default());
        } else if lane == "animation" {
            shorthand_raws = raws;
        } else if lane == "animation-name" {
            return AnimationLayoutEffect::Layout;
        } else {
            timing_unproven = true;
        }
    }
    if shorthand_raws.is_empty()
        && !values.contains_key("animation")
        && !values.contains_key("animation-name")
    {
        return AnimationLayoutEffect::Inert;
    }
    let quiet_ms = (!timing_unproven)
        .then(|| execution_quiet_ms(time))
        .flatten();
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
