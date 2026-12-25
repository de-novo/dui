//! Final values of finished CSS animations that fill forwards.
//!
//! After its active interval, an animation whose fill mode is `forwards` or `both` keeps
//! applying the value at the end of its last iteration (CSS Animations 1 §4.6, Web
//! Animations 1 §4.6.8). At that point the iteration progress is exactly 0 or 1, so the
//! value is a keyframe value or the underlying value, with no interpolation, provided the
//! easing functions keep that end in place. This module proves those cases from the built
//! cascade and leaves every other case to the existing animation uncertainty.

use super::animation_override::{ANIMATION_UNCERTAINTY, shorthand_or_logical_overlap};
use super::animation_values::{animation_candidate_rule_ids, animation_rule_ranked_values};
use super::cache::{ELEMENT_ANIMATIONS_CACHE, KEYFRAME_PROPERTIES_CACHE};
use super::custom_properties::{Substitution, substitute_vars};
use super::element_ctx::ElementCascadeCtx;
use super::evidence::{Decision, Tri};
use super::property_names::canonical_animation_property;
use super::rule_lookup::rule_index_by_id;
use super::rule_state::rule_state;
use crate::motion::definitions::definition;
use dui_core::motion::easing::{EasingInput, ease};
use dui_core::motion::timing::progress;
use dui_core::source_model as sm;
use dui_core::source_model::animation::{AnimationComposition, AnimationIterations, Easing};
use dui_css::animation_list::{Declared, ListedAnimation, ListedTimeline, listed_animations};
use std::collections::BTreeSet;
use std::rc::Rc;

/// Properties whose keyframe values replace the underlying value one to one in the model.
/// Shorthands, logical properties and properties the model composes from several CSS
/// properties are left out, as are properties CSS Animations ignores in keyframes.
const SETTLED_PROPERTIES: &[&str] = &[
    "opacity",
    "transform",
    "visibility",
    "color",
    "background-color",
    "fill",
    "stroke",
    "fill-opacity",
    "stroke-opacity",
    "stroke-dashoffset",
    "width",
    "height",
    "top",
    "right",
    "bottom",
    "left",
];

/// The settled animation result for one property.
#[derive(Debug, PartialEq)]
pub(super) enum Settled {
    /// No animation changes the value at the capture: the static cascade result applies.
    Base,
    /// A keyframe value applies.
    Value(Box<KeyframeValue>),
}

#[derive(Debug, PartialEq)]
pub(super) struct KeyframeValue {
    value: sm::StyleValue,
    from: sm::StyleSource,
    rule_id: String,
}

/// Whether any keyframe block declares `css_property`, so that a completion pass can ask
/// for a property that no ordinary rule declares.
pub(super) fn may_supply(table: &sm::BuiltCssCascade, table_id: usize, css_property: &str) -> bool {
    SETTLED_PROPERTIES.contains(&css_property) && keyframes_may_set(table, table_id, css_property)
}

/// Whether some keyframes rule may set `css_property`, a shorthand of it, a logical twin
/// or, for `transform`, an individual transform property.
pub(super) fn keyframes_may_set(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    css_property: &str,
) -> bool {
    KEYFRAME_PROPERTIES_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let known = cache.entry(table_id).or_default();
        if let Some(may_set) = known.get(css_property) {
            return *may_set;
        }
        let may_set = table.keyframes.iter().any(|keyframes| {
            keyframes.properties_unknown
                || keyframes
                    .properties
                    .iter()
                    .any(|property| shorthand_or_logical_overlap(property, css_property))
        });
        known.insert(css_property.to_owned(), may_set);
        may_set
    })
}

/// Model properties that only keyframe blocks may declare.
pub(super) fn completion_properties(
    table: &sm::BuiltCssCascade,
    table_id: usize,
) -> impl Iterator<Item = sm::StyleProperty> + '_ {
    SETTLED_PROPERTIES
        .iter()
        .filter(move |css_property| may_supply(table, table_id, css_property))
        .flat_map(|css_property| {
            super::property_names::model_properties_for_css_property(css_property)
        })
}

/// Combine the static cascade `decision` for `css_property` with the settled animation
/// result. `animated` says whether the existing evidence found an animation that may
/// override the winner; when the settled proof fails, such a winner stays unresolved.
pub(super) fn settle_decision(
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
    css_property: &str,
    decision: Decision,
    animated: bool,
    uncertain: impl FnOnce() -> Decision,
) -> Decision {
    let proven = match &decision {
        Decision::Winner { .. } | Decision::Absent => {
            // A property that no other animation overrides has no other value than the base
            // where no animation is proven on the element.
            if animated
                || may_supply(ctx.table, ctx.tree.table_identity, css_property)
                    && element_animations(ctx).is_some()
            {
                final_value(ctx, property, css_property, &decision)
            } else {
                None
            }
        }
        Decision::Unresolved { .. } => None,
    };
    match proven {
        Some(Settled::Value(keyframe)) => Decision::Winner {
            value: keyframe.value,
            from: keyframe.from,
            rule_id: keyframe.rule_id,
            declaration_css_property: css_property.to_owned(),
        },
        Some(Settled::Base) => decision,
        None if animated => uncertain(),
        None => decision,
    }
}

/// Settles the normal inline declarations of `property` on `element`, which an animation
/// may override: the animation origin outranks them (CSS Cascade 5 §6.1). A proven end
/// value replaces them with the keyframe value and its source; an unproven one leaves them
/// unresolved. Returns false when no animation changes the property, so the ordinary
/// inline competition decides.
pub(super) fn settle_inline(
    ctx: ElementCascadeCtx<'_>,
    element: &mut sm::Element,
    (property, css_property): (sm::StyleProperty, &str),
    settled_execution: bool,
) -> bool {
    let is_inline = |declaration: &sm::StyleDeclaration| {
        declaration.property == property
            && declaration.from.syntax == sm::StyleSyntax::Inline
            && declaration.when.is_none()
    };
    let settled = match element.style.iter().rev().find(|d| is_inline(d)) {
        Some(declaration) if settled_execution => {
            inline_value(ctx, property, css_property, declaration)
        }
        Some(_) | None => None,
    };
    let replace = |declaration: &mut sm::StyleDeclaration| match &settled {
        Some(Some((value, from))) => {
            declaration.value = value.clone();
            declaration.from = from.clone();
            declaration.important = None;
        }
        Some(None) | None => {
            declaration.value = sm::StyleValue::Unresolved {
                text: declaration.from.text.clone(),
                reason: ANIMATION_UNCERTAINTY.to_owned(),
                refinement: None,
            };
        }
    };
    if matches!(settled, Some(None)) {
        return false;
    }
    element
        .style
        .iter_mut()
        .filter(|d| is_inline(d))
        .for_each(replace);
    true
}

/// The value a finished forwards-filling animation gives an element whose normal inline
/// declaration of `property` is `declaration`. `Some(None)` means no animation changes it;
/// `None` means the animation is not proven.
fn inline_value(
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
    css_property: &str,
    declaration: &sm::StyleDeclaration,
) -> Option<Option<(sm::StyleValue, sm::StyleSource)>> {
    let base = Decision::Winner {
        value: declaration.value.clone(),
        from: declaration.from.clone(),
        rule_id: String::new(),
        declaration_css_property: css_property.to_owned(),
    };
    match final_value(ctx, property, css_property, &base)? {
        Settled::Base => Some(None),
        Settled::Value(keyframe) => Some(Some((keyframe.value, keyframe.from))),
    }
}

/// The value `css_property` has at the settled capture, or `None` when it is not proven.
fn final_value(
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
    css_property: &str,
    base: &Decision,
) -> Option<Settled> {
    let quiet_ms = ctx.tree.execution_quiet_ms? as f64;
    if !SETTLED_PROPERTIES.contains(&css_property) || !ctx.table.unknown_sheets.is_empty() {
        return None;
    }
    // CSS Cascade 5 §6.1: important declarations outrank the animation origin. The base
    // decision may no longer say so: `transform: none !important` is an absent transform.
    if important_declared(ctx, css_property)? {
        return Some(Settled::Base);
    }
    // The model composes `transform` with the individual transform properties.
    if matches!(css_property, "translate" | "rotate" | "scale")
        || (css_property == "transform" && individual_transforms_declared(ctx.table))
    {
        return None;
    }
    let mut result = Settled::Base;
    for animation in element_animations(ctx).as_ref().as_ref()? {
        let Some(found) = definition(ctx.table, ctx.viewport, &animation.name) else {
            // No keyframes rule: the animation does not run.
            continue;
        };
        if !found.certain {
            return None;
        }
        if !animates(found.rule, css_property)? {
            continue;
        }
        let Some(end) = end_of(animation, quiet_ms)? else {
            // Finished without fill: the animation has no effect.
            continue;
        };
        let Some((value, from)) = value_at_end(found.rule, css_property, &end, base)? else {
            continue;
        };
        if from.text.to_ascii_lowercase().contains("var(") {
            return None;
        }
        let value = if css_property == "transform" && is_none(&value) {
            super::transform::identity_transform_value()
        } else {
            value
        };
        if !value_is_final(property, &value) {
            return None;
        }
        result = Settled::Value(Box::new(KeyframeValue {
            value,
            from,
            rule_id: format!("keyframes:{}", animation.name),
        }));
    }
    Some(result)
}

/// Whether the keyframes set `css_property`. `None` when that is not known, or when they set
/// a logical twin, a shorthand or another transform property that also changes it.
fn animates(keyframes: &sm::BuiltCssKeyframes, css_property: &str) -> Option<bool> {
    let twin = |property: &String| {
        property != css_property && shorthand_or_logical_overlap(property, css_property)
    };
    if keyframes.properties_unknown
        || keyframes.frames.is_empty()
        || keyframes.properties.iter().any(twin)
    {
        return None;
    }
    Some(keyframes.properties.iter().any(|p| p == css_property))
}

/// Where an animation that has ended stands: exactly on a keyframe.
struct End {
    /// 0 or 1.
    offset: f64,
    duration_ms: f64,
}

impl End {
    /// Whether the curve ends where the segment ends, so that the keyframe's value applies
    /// without interpolation.
    fn is_kept_by(&self, curve: &Easing) -> bool {
        let input = EasingInput {
            progress: self.offset,
            duration_ms: self.duration_ms,
            before: false,
        };
        (ease(curve, input) - self.offset).abs() < 1e-9
    }
}

/// Where the animation stands at the capture. The inner `None` is an animation without an
/// effect by then, the outer one an animation whose end is not proven to lie on a keyframe.
fn end_of(animation: &ListedAnimation, quiet_ms: f64) -> Option<Option<End>> {
    let timing = &animation.timing;
    let count = match timing.iterations {
        None => 1.0,
        Some(AnimationIterations::Count(count)) => count,
        Some(AnimationIterations::Endless(_)) => return None,
    };
    let duration_ms = timing.duration_ms?;
    let ends_ms = timing.delay_ms.unwrap_or_default() + duration_ms * count;
    if animation.timeline != ListedTimeline::Clock
        || animation.composition != AnimationComposition::Replace
        || timing.paused
        || ends_ms > quiet_ms + 1e-6
    {
        return None;
    }
    let Some(progress) = progress(timing, quiet_ms.max(ends_ms)).ok()? else {
        return Some(None);
    };
    let end = End {
        offset: progress.value,
        duration_ms,
    };
    let on_keyframe = end.offset == 0.0 || end.offset == 1.0;
    (on_keyframe && end.is_kept_by(&animation.easing)).then_some(Some(end))
}

/// The value the keyframes give `css_property` at the end, and where it is declared. The
/// inner `None` is the underlying value.
fn value_at_end(
    keyframes: &sm::BuiltCssKeyframes,
    css_property: &str,
    end: &End,
    base: &Decision,
) -> Option<Option<(sm::StyleValue, sm::StyleSource)>> {
    let mut found = None;
    for frame in &keyframes.frames {
        for declaration in &frame.declarations {
            match canonical_animation_property(&declaration.css_property) {
                "animation-timing-function" => {
                    let curve = dui_css::easing::easing(declaration_value_text(declaration)?)?;
                    if !end.is_kept_by(&curve) {
                        return None;
                    }
                    continue;
                }
                "animation-composition" => return None,
                _ => {}
            }
            // CSS Animations 1 §3: keyframe declarations marked important are ignored.
            if declaration.important || !frame.offsets.contains(&end.offset) {
                continue;
            }
            let longhands = declaration.longhands.iter();
            for longhand in longhands.chain(&declaration.omitted_longhand_resets) {
                if longhand.css_property == css_property {
                    found = Some((longhand.value.clone(), declaration.from.clone()));
                }
            }
        }
    }
    // Without a keyframe at the end, the neutral keyframe holds the underlying value. A
    // filling transform effect is a transform even when it is the identity: the box keeps a
    // containing block and a stacking context (CSS Transforms 1 §2).
    if found.is_none() && css_property == "transform" && matches!(base, Decision::Absent) {
        found = Some((
            sm::StyleValue::Keyword {
                value: "none".into(),
            },
            sm::StyleSource {
                syntax: sm::StyleSyntax::Stylesheet,
                text: format!("@keyframes {}", keyframes.name),
                location: keyframes.location.clone(),
            },
        ));
    }
    Some(found)
}

/// Whether a rule that matches the element declares `css_property`, a shorthand or a
/// logical twin of it as important. `None` when such a rule may match.
fn important_declared(ctx: ElementCascadeCtx<'_>, css_property: &str) -> Option<bool> {
    let mut important = false;
    for (index, rule) in ctx.table.rules.iter().enumerate() {
        let declares = rule.declarations.iter().any(|declaration| {
            declaration.important
                && (shorthand_or_logical_overlap(&declaration.css_property, css_property)
                    || declaration.css_property.eq_ignore_ascii_case("all")
                    || declaration
                        .longhands
                        .iter()
                        .chain(&declaration.omitted_longhand_resets)
                        .any(|longhand| {
                            shorthand_or_logical_overlap(&longhand.css_property, css_property)
                        }))
        });
        if !declares || dui_css::rule_targets_pseudo_element(rule) {
            continue;
        }
        match rule_state(rule, index, ctx).0 {
            Tri::No => {}
            Tri::Maybe => return None,
            Tri::Yes => important = true,
        }
    }
    Some(important)
}

fn is_none(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Keyword { value } => value.eq_ignore_ascii_case("none"),
        sm::StyleValue::Unresolved { text, .. } => text.trim().eq_ignore_ascii_case("none"),
        _ => false,
    }
}

fn declaration_value_text(declaration: &sm::BuiltCssDeclaration) -> Option<&str> {
    let (_, value) = declaration.from.text.split_once(':')?;
    Some(value.trim().trim_end_matches(';').trim())
}

/// A keyframe value the model can hold as the property's specified value.
fn value_is_final(property: sm::StyleProperty, value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Unresolved { .. } | sm::StyleValue::Token { .. } => false,
        sm::StyleValue::Keyword { value }
            if matches!(
                value.as_str(),
                "inherit" | "initial" | "unset" | "revert" | "revert-layer"
            ) =>
        {
            false
        }
        _ => sm::accepts_style_value(property, value),
    }
}

fn individual_transforms_declared(table: &sm::BuiltCssCascade) -> bool {
    table.rules.iter().any(|rule| {
        rule.declarations
            .iter()
            .flat_map(|declaration| &declaration.longhands)
            .any(|longhand| {
                matches!(
                    longhand.css_property.as_str(),
                    "translate" | "rotate" | "scale"
                )
            })
    })
}

/// The element's computed animation list, when one `animation` shorthand provably wins
/// every animation longhand. Any uncertain rule, element-attached animation input, longhand
/// that outranks the shorthand, or property the shorthand does not reset leaves it unproven.
pub(super) fn element_animations(ctx: ElementCascadeCtx<'_>) -> Rc<Option<Vec<ListedAnimation>>> {
    let key = (
        ctx.tree.evaluation_scope,
        ctx.tree.table_identity,
        ctx.element,
        ctx.tree
            .environment_number((ctx.viewport, ctx.color_scheme)),
    );
    if let Some(known) = ELEMENT_ANIMATIONS_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return known;
    }
    let animations = Rc::new(element_animations_uncached(ctx));
    ELEMENT_ANIMATIONS_CACHE.with(|cache| cache.borrow_mut().insert(key, animations.clone()));
    animations
}

fn element_animations_uncached(ctx: ElementCascadeCtx<'_>) -> Option<Vec<ListedAnimation>> {
    let record = ctx.tree.element(ctx.element);
    if record.inline_possible.animation || !record.inline_animation_declarations.is_empty() {
        return None;
    }
    let mut entries = Vec::new();
    for rule_id in animation_candidate_rule_ids(ctx.table, ctx.tree.table_identity).iter() {
        let index = rule_index_by_id(ctx.table, ctx.tree.table_identity, rule_id)?;
        let rule = &ctx.table.rules[index];
        if dui_css::rule_targets_pseudo_element(rule) {
            continue;
        }
        let state = rule_state(rule, index, ctx).0;
        if state == Tri::No {
            continue;
        }
        let values = animation_rule_ranked_values(ctx.table, rule);
        if state == Tri::Maybe && !values.is_empty() {
            return None;
        }
        entries.extend(values);
    }
    let (_, raw, rank) = entries
        .iter()
        .filter(|(property, ..)| canonical_animation_property(property) == "animation")
        .max_by_key(|(.., rank)| *rank)?;
    if entries.iter().any(|(property, _, other)| {
        let canonical = canonical_animation_property(property);
        canonical != "animation"
            && (other > rank
                || !super::animation_values::animation_shorthand_reset_longhand(canonical))
    }) {
        return None;
    }
    let raw = raw.as_deref()?;
    let text = if raw.to_ascii_lowercase().contains("var(") {
        let Substitution::Value { text, .. } = substitute_vars(raw, ctx, &mut BTreeSet::new(), 0)
        else {
            return None;
        };
        text
    } else {
        raw.to_owned()
    };
    listed_animations(&Declared::from([("animation", text.as_str())])).ok()
}

#[cfg(test)]
mod tests {
    use dui_core::source_model as sm;
    use serde_json::json;

    fn location() -> serde_json::Value {
        json!({"file":"src/test.html","line":1,"column":1,"start":0,"end":1})
    }

    fn element(id: &str, class: &str, children: Vec<serde_json::Value>) -> serde_json::Value {
        json!({
            "kind": "element",
            "id": id,
            "tag": "div",
            "props": {"id": {"kind": "literal", "value": id}, "className": {"kind": "literal", "value": class}},
            "style": [],
            "children": children,
            "location": location()
        })
    }

    /// A model of `root` with the built cascade of `css`, captured after `quiet_ms`.
    fn source(root: serde_json::Value, css: &str, quiet_ms: Option<u64>) -> sm::SourceModel {
        let file = dui_css::StylesheetFile::parse("test.css", css.to_owned()).expect("CSS");
        let table = dui_css::parse_file(&file).model;
        let mut source: sm::SourceModel = serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name": "dui-lang-html", "version": "0"},
            "files": [
                {"path": "src/test.html", "language": "html", "sha256": "0".repeat(64)},
                {"path": "test.css", "language": "css", "sha256": "0".repeat(64)}
            ],
            "components": [{"id": "root", "name": "root", "location": location(), "root": root}],
            "executedDocument": {
                "url": "http://127.0.0.1/",
                "servedRoot": "/",
                "time": {
                    "selection": {"id": "settle", "kind": "settle", "timeMs": 5000, "afterSettleMs": 0,
                        "quietMs": quiet_ms, "provenance": "time:test"},
                    "maxStates": 1, "horizonMs": 10000, "capped": false, "beyondHorizon": false
                }
            }
        }))
        .expect("source model");
        source.built_css_cascade = Some(table);
        source
    }

    /// Expand `root` against `css` as the settled result of execution whose capture
    /// follows `quiet_ms` without style input changes.
    fn settled(root: serde_json::Value, css: &str, quiet_ms: Option<u64>) -> sm::Node {
        let source = source(root, css, quiet_ms);
        let expanded = crate::expand_model(
            &source,
            &crate::ExpandOptions {
                component: "root".into(),
                values: crate::InputValues::default(),
                viewport: Some(super::super::Viewport {
                    width: 1440.0,
                    height: Some(900.0),
                    initial_font_size: 16.0,
                    color_scheme: None,
                    media: crate::MediaEnvironment::default(),
                }),
                root_font_size: None,
                settled_execution: true,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expansion");
        expanded
            .model
            .components
            .into_iter()
            .find(|component| component.id == "root")
            .expect("root component")
            .root
    }

    fn style_of(node: &sm::Node, property: sm::StyleProperty) -> Option<sm::StyleValue> {
        let sm::Node::Element(root) = node else {
            return None;
        };
        let sm::Node::Element(target) = root.children.first()? else {
            return None;
        };
        target
            .style
            .iter()
            .rev()
            .find(|declaration| declaration.property == property)
            .map(|declaration| declaration.value.clone())
    }

    fn opacity(css: &str, quiet_ms: u64) -> Option<sm::StyleValue> {
        let root = element("root", "root", vec![element("target", "in", vec![])]);
        style_of(
            &settled(root, css, Some(quiet_ms)),
            sm::StyleProperty::Opacity,
        )
    }

    fn number(value: f64) -> Option<sm::StyleValue> {
        Some(sm::StyleValue::Number { value })
    }

    fn unresolved(value: &Option<sm::StyleValue>) -> bool {
        matches!(value, Some(sm::StyleValue::Unresolved { .. }))
    }

    const FADE: &str = "@keyframes in{from{opacity:.2}50%{opacity:.6}to{opacity:.9}}";

    #[test]
    fn a_finished_forwards_animation_holds_its_last_keyframe() {
        for (animation, expected) in [
            ("in 300ms ease-out forwards", 0.9),
            ("in 300ms both", 0.9),
            ("in 300ms 100ms 2 linear forwards", 0.9),
            // A reversed iteration ends at 0%.
            ("in 300ms reverse forwards", 0.2),
            // Alternating iterations: the second one runs backwards.
            ("in 300ms 2 alternate forwards", 0.2),
            ("in 300ms 3 alternate forwards", 0.9),
            ("in 300ms 2 alternate-reverse forwards", 0.9),
            // Zero iterations hold the start of the first iteration.
            ("in 300ms 0 forwards", 0.2),
            // Steps keep the end of an iteration in place.
            ("in 300ms steps(4) forwards", 0.9),
            ("in 300ms step-start forwards", 0.9),
        ] {
            let css = format!(".in{{opacity:0;animation:{animation}}}{FADE}");
            assert_eq!(opacity(&css, 2000), number(expected), "{animation}");
        }
    }

    #[test]
    fn a_keyframe_value_applies_without_a_base_declaration() {
        let css = format!(".in{{animation:in 300ms forwards}}{FADE}");
        assert_eq!(opacity(&css, 2000), number(0.9));
    }

    #[test]
    fn without_an_end_keyframe_the_underlying_value_applies() {
        let css = ".in{opacity:.4;animation:in 300ms forwards}@keyframes in{from{opacity:0}}";
        assert_eq!(opacity(css, 2000), number(0.4));
        let css = ".in{opacity:.4;animation:in 300ms}@keyframes in{to{opacity:0}}";
        assert_eq!(opacity(css, 2000), number(0.4), "no fill");
    }

    #[test]
    fn the_last_animation_in_the_list_wins() {
        let css = ".in{animation:a 300ms forwards,b 200ms forwards}\
            @keyframes a{to{opacity:.3}}@keyframes b{to{opacity:.7}}";
        assert_eq!(opacity(css, 2000), number(0.7));
        // An earlier animation still applies when the later one ends without fill.
        let css = ".in{animation:a 300ms forwards,b 200ms}\
            @keyframes a{to{opacity:.3}}@keyframes b{to{opacity:.7}}";
        assert_eq!(opacity(css, 2000), number(0.3));
    }

    #[test]
    fn important_declarations_outrank_the_animation() {
        let css = format!(".in{{opacity:.1!important;animation:in 300ms forwards}}{FADE}");
        assert_eq!(opacity(&css, 2000), number(0.1));
    }

    #[test]
    fn running_infinite_or_interpolated_ends_stay_unresolved() {
        for (animation, quiet_ms) in [
            ("in 300ms forwards", 299),
            ("in 300ms 200ms forwards", 400),
            ("in 300ms infinite forwards", 5000),
            ("in 300ms 1.5 forwards", 5000),
            ("in 300ms paused forwards", 5000),
            // At progress 0 a jump at the start moves the output away from 0%.
            ("in 300ms reverse step-start forwards", 5000),
            ("in 300ms linear(0, 0.4) forwards", 5000),
        ] {
            let css = format!(".in{{opacity:0;animation:{animation}}}{FADE}");
            assert!(unresolved(&opacity(&css, quiet_ms)), "{animation}");
        }
        let css = ".in{opacity:0;animation:in 1s forwards}\
            @keyframes in{to{opacity:1;animation-timing-function:linear(0, 0.5)}}";
        assert!(unresolved(&opacity(css, 5000)), "keyframe easing");
        let css = ".in{opacity:0;animation:in 1s forwards;animation-duration:2s}@keyframes in{to{opacity:1}}";
        assert!(
            unresolved(&opacity(css, 5000)),
            "longhand outranks the shorthand"
        );
    }

    fn style(css: &str, property: sm::StyleProperty) -> Option<sm::StyleValue> {
        let root = element("root", "root", vec![element("target", "in", vec![])]);
        style_of(&settled(root, css, Some(2000)), property)
    }

    fn translation(value: &Option<sm::StyleValue>) -> Option<(f64, f64)> {
        let Some(sm::StyleValue::Transforms { operations }) = value else {
            return None;
        };
        match operations.as_slice() {
            [sm::TransformOperation::Translate(op)] => {
                Some((op.translate.x.value, op.translate.y.value))
            }
            _ => None,
        }
    }

    /// Chrome keeps a filled `transform: none` as the identity matrix: the box still holds
    /// its absolute and fixed descendants. The same holds without an end keyframe.
    #[test]
    fn a_filled_transform_none_is_the_identity() {
        let css = ".in{transform:translateY(8px);animation:in 300ms both}\
            @keyframes in{from{transform:translateY(8px)}to{transform:none}}";
        let value = style(css, sm::StyleProperty::Transform);
        assert_eq!(translation(&value), Some((0.0, 0.0)));
        let css = ".in{animation:in 300ms forwards}@keyframes in{from{transform:translateY(8px)}}";
        let value = style(css, sm::StyleProperty::Transform);
        assert_eq!(translation(&value), Some((0.0, 0.0)), "no end keyframe");
        let css = ".in{animation:in 300ms forwards}@keyframes in{to{transform:translateX(12px)}}";
        let value = style(css, sm::StyleProperty::Transform);
        assert_eq!(translation(&value), Some((12.0, 0.0)));
        // Without fill the finished animation has no effect.
        let css = ".in{animation:in 300ms backwards}@keyframes in{to{transform:none}}";
        assert_eq!(style(css, sm::StyleProperty::Transform), None);
        // An individual transform property in the keyframes changes the same model value.
        let css = ".in{transform:translateY(8px);animation:in 300ms forwards}@keyframes in{to{translate:4px}}";
        assert!(unresolved(&style(css, sm::StyleProperty::Transform)));
    }

    /// Chrome: `transform:none!important` and `transform:initial!important` stay `none`
    /// under a filled `translateX(50px)`; without `!important` the matrix is
    /// `matrix(1, 0, 0, 1, 50, 0)`.
    #[test]
    fn an_important_none_outranks_the_animation() {
        for base in ["none!important", "initial!important"] {
            let css = format!(
                ".in{{transform:{base};animation:a 300ms forwards}}\
                @keyframes a{{to{{transform:translateX(50px)}}}}"
            );
            assert_eq!(style(&css, sm::StyleProperty::Transform), None, "{base}");
        }
        let css = ".in{transform:none;animation:a 300ms forwards}\
            @keyframes a{to{transform:translateX(50px)}}";
        let value = style(css, sm::StyleProperty::Transform);
        assert_eq!(translation(&value), Some((50.0, 0.0)));
    }

    /// Chrome animates `width` through `inline-size` keyframes (200px over 100px) and
    /// `left` through `inset-inline-start` (70px over 10px). Without the writing-mode
    /// mapping the result stays unresolved rather than the base value.
    #[test]
    fn a_logical_twin_in_the_keyframes_is_not_ignored() {
        let css = ".in{width:100px;animation:b 300ms forwards}@keyframes b{to{inline-size:200px}}";
        assert!(unresolved(&style(css, sm::StyleProperty::Width)));
        let css = ".in{position:absolute;left:10px;animation:b 300ms forwards}\
            @keyframes b{to{inset-inline-start:70px}}";
        assert!(unresolved(&style(css, sm::StyleProperty::Left)));
    }

    /// Chrome ignores `@-moz-keyframes` and `@-o-keyframes`, prefers `@keyframes` over a
    /// later `@-webkit-keyframes` (opacity 1, not .4) and uses a lone
    /// `@-webkit-keyframes` (.4).
    #[test]
    fn unprefixed_keyframes_win_and_other_vendors_are_ignored() {
        let css = ".in{animation:d 300ms forwards}@keyframes d{to{transform:translateX(50px)}}\
            @-moz-keyframes d{to{-moz-transform:translateX(50px)}}";
        let value = style(css, sm::StyleProperty::Transform);
        assert_eq!(translation(&value), Some((50.0, 0.0)));
        let css = ".in{opacity:0;animation:e 300ms forwards}@keyframes e{to{opacity:1}}\
            @-webkit-keyframes e{to{opacity:.4}}";
        assert_eq!(opacity(css, 2000), number(1.0));
        let css = ".in{opacity:0;animation:e 300ms forwards}@keyframes e{to{opacity:1}}\
            @-o-keyframes e{to{opacity:.4}}";
        assert_eq!(opacity(css, 2000), number(1.0));
        let css = ".in{opacity:0;animation:e 300ms forwards}@-webkit-keyframes e{to{opacity:.4}}";
        assert_eq!(opacity(css, 2000), number(0.4));
        let css = ".in{opacity:0;animation:e 300ms forwards}@-moz-keyframes e{to{opacity:.4}}";
        assert_eq!(opacity(css, 2000), number(0.0));
    }

    /// Chrome computes opacity 0 for the longhand form; the model cannot settle it yet,
    /// so it must say so instead of leaving the initial opacity.
    #[test]
    fn an_animated_property_without_a_base_is_unresolved_when_unproven() {
        let css = ".in{animation-name:h;animation-duration:.1s;animation-fill-mode:forwards}\
            @keyframes h{to{opacity:0}}";
        assert!(unresolved(&opacity(css, 2000)));
        let css = ".in{animation:h 1s infinite}@keyframes h{to{opacity:0}}";
        assert!(unresolved(&opacity(css, 2000)));
    }

    /// A colour mixed from `currentcolor` takes the colour of the element, and on `color`
    /// itself the one of its parent, which may be mixed too.
    #[test]
    fn a_mix_with_currentcolor_takes_the_color_it_stands_for() {
        let inner = element("target", "in", vec![]);
        let root = element("root", "root", vec![inner]);
        let mix = |property: &str| {
            format!("{property}:color-mix(in srgb, currentColor 50%, transparent)")
        };
        let css = |root: &str, own: &str| format!(".root{{{root}}}.in{{{own}}}");
        let value = |css: String, property| style_of(&settled(root.clone(), &css, None), property);
        let hex = |value: Option<sm::StyleValue>| match value {
            Some(sm::StyleValue::Color { value, .. }) => value,
            other => format!("{other:?}"),
        };
        use sm::StyleProperty as P;
        let plain = css("color:#112233", &mix("color"));
        assert_eq!(hex(value(plain, P::Color)), "#11223380");
        let twice = element(
            "root",
            "root",
            vec![element(
                "middle",
                "middle",
                vec![element("target", "in", vec![])],
            )],
        );
        let mixes = format!(
            ".root{{color:#112233}}.middle,.in{{{}}}.in{{{}}}",
            mix("color"),
            mix("background-color")
        );
        let twice = settled(twice, &mixes, None);
        let sm::Node::Element(top) = &twice else {
            panic!("an element");
        };
        assert_eq!(hex(style_of(&twice, P::Color)), "#11223380");
        let middle = &top.children[0];
        assert_eq!(hex(style_of(middle, P::Color)), "#11223340");
        assert_eq!(hex(style_of(middle, P::Background)), "#11223320");
        let own = format!(
            "color:#112233;{};{}",
            mix("background-color"),
            mix("outline-color")
        );
        let own = css("color:#ff0000", &own);
        assert_eq!(hex(value(own.clone(), P::Background)), "#11223380");
        assert_eq!(hex(value(own, P::OutlineColor)), "#11223380");
    }

    /// Chrome: with `color` settled to rgb(0, 0, 255), `currentcolor` backgrounds on the
    /// element and on a child are rgb(0, 0, 255) too.
    #[test]
    fn currentcolor_uses_the_settled_color() {
        let tree = || {
            element(
                "root",
                "root",
                vec![element(
                    "target",
                    "in",
                    vec![element("child", "kid", vec![])],
                )],
            )
        };
        let colors = |css: &str| {
            let node = settled(tree(), css, Some(2000));
            let sm::Node::Element(root) = &node else {
                panic!("root");
            };
            let sm::Node::Element(target) = &root.children[0] else {
                panic!("target");
            };
            let sm::Node::Element(child) = &target.children[0] else {
                panic!("child");
            };
            let background = |element: &sm::Element| {
                element
                    .style
                    .iter()
                    .rev()
                    .find(|d| d.property == sm::StyleProperty::Background)
                    .map(|d| d.value.clone())
            };
            (background(target), background(child))
        };
        let blue = Some(sm::StyleValue::Color {
            value: "#0000ff".into(),
            css: None,
        });
        let css = ".in{color:rgb(255,0,0);background-color:currentColor;animation:c 300ms forwards}\
            .kid{background-color:currentcolor}@keyframes c{to{color:rgb(0,0,255)}}";
        let (target, child) = colors(css);
        assert_eq!(
            target
                .as_ref()
                .map(|v| matches!(v, sm::StyleValue::Color { value, .. } if value == "#0000ff")),
            Some(true),
            "{target:?} {blue:?}"
        );
        assert_eq!(
            child
                .as_ref()
                .map(|v| matches!(v, sm::StyleValue::Color { value, .. } if value == "#0000ff")),
            Some(true),
            "{child:?}"
        );
        // A running animation leaves `currentcolor` unknown instead of the base red.
        let css = ".in{color:rgb(255,0,0);background-color:currentColor;animation:c 300ms infinite}\
            @keyframes c{to{color:rgb(0,0,255)}}";
        let (target, _) = colors(css);
        assert!(
            !matches!(&target, Some(sm::StyleValue::Color { value, .. }) if value == "#ff0000"),
            "{target:?}"
        );
    }

    /// Chrome shows `style="opacity:0"` under a filled fade-in at opacity 1 and keeps
    /// `style="opacity:0!important"` at 0 (CSS Cascade 5 §6.1).
    #[test]
    fn a_normal_inline_value_under_a_filled_animation_takes_the_keyframe() {
        let css = ".in{animation:o 300ms both}@keyframes o{from{opacity:0}to{opacity:1}}";
        for (important, expected) in [(false, 1.0), (true, 0.0)] {
            let mut target = element("target", "in", vec![]);
            target["style"] = json!([{
                "property": "opacity",
                "value": {"kind": "number", "value": 0},
                "important": important,
                "from": {"syntax": "inline", "text": "opacity:0", "location": location()}
            }]);
            let root = element("root", "root", vec![target]);
            let value = style_of(&settled(root, css, Some(2000)), sm::StyleProperty::Opacity);
            assert_eq!(value, number(expected), "{important}");
        }
        // Still running at the capture: the inline value is not proven.
        let mut target = element("target", "in", vec![]);
        target["style"] = json!([{
            "property": "opacity",
            "value": {"kind": "number", "value": 0},
            "from": {"syntax": "inline", "text": "opacity:0", "location": location()}
        }]);
        let root = element("root", "root", vec![target]);
        let value = style_of(&settled(root, css, Some(100)), sm::StyleProperty::Opacity);
        assert!(unresolved(&value), "{value:?}");
        // Without a keyframe for the property the inline value stays.
        let mut target = element("target", "in", vec![]);
        target["style"] = json!([{
            "property": "opacity",
            "value": {"kind": "number", "value": 0.5},
            "from": {"syntax": "inline", "text": "opacity:.5", "location": location()}
        }]);
        let root = element("root", "root", vec![target]);
        let css = ".in{animation:o 300ms both}@keyframes o{to{color:red}}";
        let value = style_of(&settled(root, css, Some(2000)), sm::StyleProperty::Opacity);
        assert_eq!(value, number(0.5));
    }

    #[test]
    fn keyframe_blocks_are_recorded_only_when_proven() {
        let table = |css: &str| {
            let file = dui_css::StylesheetFile::parse("test.css", css.to_owned()).expect("CSS");
            dui_css::parse_file(&file).model.keyframes
        };
        let frames = &table("@keyframes a{from,50%{opacity:0}to{opacity:1}}")[0].frames;
        assert_eq!(
            frames.iter().map(|f| f.offsets.clone()).collect::<Vec<_>>(),
            vec![vec![0.0, 0.5], vec![1.0]]
        );
        // A rule under a condition keeps its blocks; the reader decides the condition.
        let conditional = &table("@media (min-width:1px){@keyframes a{to{opacity:1}}}")[0];
        assert_eq!((conditional.frames.len(), conditional.when.len()), (1, 1));
        let frames =
            &table("@keyframes a{50%{opacity:0;animation-timing-function:ease-in}to{opacity:1}}")
                [0]
            .frames;
        assert_eq!(
            frames[0]
                .declarations
                .iter()
                .map(|d| d.css_property.as_str())
                .collect::<Vec<_>>(),
            vec!["opacity", "animation-timing-function"]
        );
        assert_eq!(frames[1].declarations.len(), 1);
        assert!(table("@-moz-keyframes a{to{opacity:1}}").is_empty());
        assert!(table("@-webkit-keyframes a{to{opacity:1}}")[0].webkit_prefixed);
        // At-keywords are case-insensitive. The grammar reads only the lower-case one, so
        // an upper-case rule defines the name with unknown contents.
        let upper = &table("@KEYFRAMES a{to{opacity:1}}")[0];
        assert_eq!(upper.name, "a");
        assert!(upper.properties_unknown && !upper.webkit_prefixed);
        assert!(table("@-WebKit-Keyframes a{to{opacity:1}}")[0].webkit_prefixed);
        assert!(unresolved(&opacity(
            ".in{animation:a 300ms both}@KEYFRAMES a{to{opacity:1}}",
            2000
        )));
    }

    /// Settled expansion copies keyframe declarations into element styles, so the
    /// validator holds them to the rules of a style rule's declarations.
    #[test]
    fn keyframe_declarations_are_validated_like_rule_declarations() {
        let root = element("root", "root", vec![element("target", "in", vec![])]);
        let mut model = source(root, FADE, Some(2000));
        assert_eq!(sm::validate(&model), Ok(()));
        let table = model.built_css_cascade.as_mut().expect("cascade");
        let declaration = &mut table.keyframes[0].frames[0].declarations[0];
        declaration.from.location.file = "ghost.css".into();
        declaration.from.location.line = 0;
        declaration.longhands.clear();
        let errors = sm::validate(&model).expect_err("invalid keyframe declaration");
        let pointers = errors
            .iter()
            .map(|error| error.pointer.as_str())
            .collect::<Vec<_>>();
        for expected in [
            "/builtCssCascade/keyframes/0/frames/0/declarations/0/longhands",
            "/builtCssCascade/keyframes/0/frames/0/declarations/0/from/location/file",
            "/builtCssCascade/keyframes/0/frames/0/declarations/0/from/location",
        ] {
            assert!(pointers.contains(&expected), "{expected} in {pointers:?}");
        }
    }
}
