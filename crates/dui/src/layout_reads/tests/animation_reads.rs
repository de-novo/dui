//! Reads next to animated elements.

use super::*;
use crate::layout_reads::animation;

/// Keyframes that change only paint, only the transform, the layout, nothing, and something
/// unknown.
fn keyframes_of_every_class() -> sm::BuiltCssCascade {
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
    sm::BuiltCssCascade {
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
    }
}

fn settled_after_five_seconds() -> sm::ExecutionTimeEvidence {
    sm::ExecutionTimeEvidence {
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
    }
}

#[test]
fn animation_scoping_discharges_inert_timing_and_preserves_layout_guards() {
    use animation::AnimationLayoutEffect::{Inert, Layout, Paint, Transform};
    let cascade = keyframes_of_every_class();
    let settled = settled_after_five_seconds();
    let effect = |declarations: &[(&str, &str)], time| {
        let mut animated = element("animated", "div", vec![]);
        for (property, value) in declarations {
            add_unmodeled(
                &mut animated,
                property,
                &format!("{property}: {value};"),
                sm::StyleSyntax::Stylesheet,
                None,
            );
        }
        animation::animation_effect(&animated, Some(&cascade), time)
    };
    let unknown_delay = ("animation-delay", "var(--delay)");
    let range = ("animation-range", "entry 0% cover 50%");
    for (declarations, expected) in [
        // Paint-only and transform-only keyframes keep their bounded class even when a
        // non-name timing longhand (e.g. `animation-delay: var(--delay)`) is unresolved.
        (vec![("animation", "fade 200ms"), unknown_delay], Paint),
        (vec![("animation", "slide 200ms"), unknown_delay], Transform),
        // Layout-affecting keyframes with unresolved delay stay Layout even after quiet time.
        (vec![("animation", "grow 200ms"), unknown_delay], Layout),
        // Interpolation-only properties (`animation-timing-function`, `animation-composition`)
        // never invalidate finishedness or keyframe class.
        (
            vec![
                ("animation", "grow 200ms"),
                ("animation-timing-function", "var(--ease)"),
                ("animation-composition", "add"),
            ],
            Inert,
        ),
        // Scroll-driven animation-range keeps layout keyframes blocking while paint keyframes stay Paint.
        (vec![("animation", "fade 200ms"), range], Paint),
        (vec![("animation", "grow 200ms"), range], Layout),
    ] {
        assert_eq!(
            effect(&declarations, Some(&settled)),
            expected,
            "{declarations:?}"
        );
    }
    for (declaration, expected) in [
        // Empty parsed `@keyframes noop {}` is inert; opaque `@keyframes` with unknown properties stays Layout.
        (("animation", "noop 200ms"), Inert),
        (("animation", "opaque 200ms"), Layout),
        // Standalone timing longhand without any `animation` or `animation-name` has no active animation.
        (unknown_delay, Inert),
    ] {
        assert_eq!(effect(&[declaration], None), expected, "{declaration:?}");
    }

    // Stylesheet animation combined with a single inline animation-delay declaration.
    let mut inline_delay = element("p7", "div", vec![]);
    inline_delay.props.insert(
        "data-dui-execution-inline-style".to_owned(),
        literal("animation-delay: 150ms"),
    );
    for (property, text, syntax) in [
        (
            "animation",
            "animation: fade 200ms;",
            sm::StyleSyntax::Stylesheet,
        ),
        (
            "animation-delay",
            "animation-delay: 150ms;",
            sm::StyleSyntax::Inline,
        ),
    ] {
        add_unmodeled(&mut inline_delay, property, text, syntax, None);
    }
    for (time, expected) in [(None, Paint), (Some(&settled), Inert)] {
        assert_eq!(
            animation::animation_effect(&inline_delay, Some(&cascade), time),
            expected
        );
    }
}
