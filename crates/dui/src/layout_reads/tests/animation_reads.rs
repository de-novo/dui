//! Reads next to animated elements.

use super::*;
use crate::layout_reads::animation;

#[test]
fn animation_scoping_discharges_inert_timing_and_preserves_layout_guards() {
    let make_keyframes =
        |name: &str, properties: &[&str], properties_unknown: bool, source_order: u32| {
            sm::BuiltCssKeyframes {
                name: name.to_owned(),
                properties: properties.iter().map(|p| (*p).to_owned()).collect(),
                properties_unknown,
                unconditional_start_translation: None,
                unconditional_end_translation: None,
                frames: Vec::new(),
                webkit_prefixed: false,
                layer: None,
                when: Vec::new(),
                source_order,
                location: location(),
            }
        };
    let cascade = sm::BuiltCssCascade {
        version: 1,
        support_baseline: None,
        layers: Vec::new(),
        rules: Vec::new(),
        registered_properties: Vec::new(),
        keyframes: vec![
            make_keyframes("fade", &["opacity"], false, 0),
            make_keyframes("slide", &["transform"], false, 1),
            make_keyframes("grow", &["width"], false, 2),
            make_keyframes("noop", &[], false, 3),
            make_keyframes("opaque", &[], true, 4),
        ],
        candidate_sets: Vec::new(),
        match_limits: Vec::new(),
        unknown_sheets: Vec::new(),
    };
    let settled = sm::ExecutionTimeEvidence {
        selection: Some(sm::ExecutionTimeState {
            id: "t1".to_owned(),
            kind: "settled".to_owned(),
            time_ms: 5_000,
            after_settle_ms: 5_000,
            quiet_ms: Some(5_000),
            provenance: "test".to_owned(),
        }),
        offered: Vec::new(),
        max_states: 1,
        horizon_ms: 10_000,
        capped: false,
        beyond_horizon: false,
    };
    let settled_time = Some(&settled);

    // Paint-only and transform-only keyframes keep their bounded class even when a
    // non-name timing longhand (e.g. `animation-delay: var(--delay)`) is unresolved.
    let mut paint_var_delay = element("p1", "div", vec![]);
    add_unmodeled(
        &mut paint_var_delay,
        "animation",
        "animation: fade 200ms;",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    add_unmodeled(
        &mut paint_var_delay,
        "animation-delay",
        "animation-delay: var(--delay);",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    assert_eq!(
        animation::animation_effect(&paint_var_delay, Some(&cascade), settled_time),
        animation::AnimationLayoutEffect::Paint
    );

    let mut transform_var_delay = element("p2", "div", vec![]);
    add_unmodeled(
        &mut transform_var_delay,
        "animation",
        "animation: slide 200ms;",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    add_unmodeled(
        &mut transform_var_delay,
        "animation-delay",
        "animation-delay: var(--delay);",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    assert_eq!(
        animation::animation_effect(&transform_var_delay, Some(&cascade), settled_time),
        animation::AnimationLayoutEffect::Transform
    );

    // Layout-affecting keyframes with unresolved delay stay Layout even after quiet time.
    let mut layout_var_delay = element("p3", "div", vec![]);
    add_unmodeled(
        &mut layout_var_delay,
        "animation",
        "animation: grow 200ms;",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    add_unmodeled(
        &mut layout_var_delay,
        "animation-delay",
        "animation-delay: var(--delay);",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    assert_eq!(
        animation::animation_effect(&layout_var_delay, Some(&cascade), settled_time),
        animation::AnimationLayoutEffect::Layout
    );

    // Interpolation-only properties (`animation-timing-function`, `animation-composition`)
    // never invalidate finishedness or keyframe class.
    let mut layout_finished_with_ease = element("p4", "div", vec![]);
    add_unmodeled(
        &mut layout_finished_with_ease,
        "animation",
        "animation: grow 200ms;",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    add_unmodeled(
        &mut layout_finished_with_ease,
        "animation-timing-function",
        "animation-timing-function: var(--ease);",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    add_unmodeled(
        &mut layout_finished_with_ease,
        "animation-composition",
        "animation-composition: add;",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    assert_eq!(
        animation::animation_effect(&layout_finished_with_ease, Some(&cascade), settled_time),
        animation::AnimationLayoutEffect::Inert
    );

    // Scroll-driven animation-range keeps layout keyframes blocking while paint keyframes stay Paint.
    let mut paint_range = element("p5", "div", vec![]);
    add_unmodeled(
        &mut paint_range,
        "animation",
        "animation: fade 200ms;",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    add_unmodeled(
        &mut paint_range,
        "animation-range",
        "animation-range: entry 0% cover 50%;",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    assert_eq!(
        animation::animation_effect(&paint_range, Some(&cascade), settled_time),
        animation::AnimationLayoutEffect::Paint
    );

    let mut layout_range = element("p6", "div", vec![]);
    add_unmodeled(
        &mut layout_range,
        "animation",
        "animation: grow 200ms;",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    add_unmodeled(
        &mut layout_range,
        "animation-range",
        "animation-range: entry 0% cover 50%;",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    assert_eq!(
        animation::animation_effect(&layout_range, Some(&cascade), settled_time),
        animation::AnimationLayoutEffect::Layout
    );

    // Stylesheet animation combined with a single inline animation-delay declaration.
    let mut inline_delay = element("p7", "div", vec![]);
    inline_delay.props.insert(
        "data-dui-execution-inline-style".to_owned(),
        literal("animation-delay: 150ms"),
    );
    add_unmodeled(
        &mut inline_delay,
        "animation",
        "animation: fade 200ms;",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    add_unmodeled(
        &mut inline_delay,
        "animation-delay",
        "animation-delay: 150ms;",
        sm::StyleSyntax::Inline,
        None,
    );
    assert_eq!(
        animation::animation_effect(&inline_delay, Some(&cascade), None),
        animation::AnimationLayoutEffect::Paint
    );
    assert_eq!(
        animation::animation_effect(&inline_delay, Some(&cascade), settled_time),
        animation::AnimationLayoutEffect::Inert
    );

    // Empty parsed `@keyframes noop {}` is inert; opaque `@keyframes` with unknown properties stays Layout.
    let mut noop_anim = element("p8", "div", vec![]);
    add_unmodeled(
        &mut noop_anim,
        "animation",
        "animation: noop 200ms;",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    assert_eq!(
        animation::animation_effect(&noop_anim, Some(&cascade), None),
        animation::AnimationLayoutEffect::Inert
    );

    let mut opaque_anim = element("p9", "div", vec![]);
    add_unmodeled(
        &mut opaque_anim,
        "animation",
        "animation: opaque 200ms;",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    assert_eq!(
        animation::animation_effect(&opaque_anim, Some(&cascade), None),
        animation::AnimationLayoutEffect::Layout
    );

    // Standalone timing longhand without any `animation` or `animation-name` has no active animation.
    let mut delay_only = element("p10", "div", vec![]);
    add_unmodeled(
        &mut delay_only,
        "animation-delay",
        "animation-delay: var(--delay);",
        sm::StyleSyntax::Stylesheet,
        None,
    );
    assert_eq!(
        animation::animation_effect(&delay_only, Some(&cascade), None),
        animation::AnimationLayoutEffect::Inert
    );
}
