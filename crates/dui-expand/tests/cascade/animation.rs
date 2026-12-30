//! Animations that take the proof from the values they may change.

use crate::support::cases::{
    compiled_variable_case, expand, expand_with_execution, expand_with_media,
};
use crate::support::model::{
    class, declaration, element, keyframe_var_panel, location, model, model_with_keyframes,
};
use crate::support::rules::{keyframe_var_source, keyframes, rule, width_rule};
use crate::support::values::{
    assert_keyword, display_of, opacity, style_value, target, transform, width,
};
use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport};
use serde_json::json;

#[test]
fn possible_css_animation_keyframes_degrade_static_and_executed_values() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let animation_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["animated"])]}),
        ([0, 1, 0], None, 2, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"fade 500ms both","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    let target_decl = declaration("width", "width");
    let target_node = element(
        "target@0",
        "div",
        "card animated",
        vec![],
        vec![target_decl],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model_with_keyframes(
        root,
        vec![width_rule, animation_rule],
        vec![],
        vec![keyframes("fade", &["width"])],
    );
    for settled_execution in [false, true] {
        let expanded = expand_with_execution(&source, Some(800.0), settled_execution);
        let target = target(&expanded.model);
        assert!(
            matches!(width(&target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
            "settled_execution={settled_execution}: {target:#?}"
        );
    }
}

#[test]
fn css_animation_keyframes_invalidate_only_their_animated_properties() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let opacity_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "opacity",
        vec![json!({"cssProperty":"opacity","value":{"kind":"number","value":0.8}})],
        json!(null),
    );
    let transform_rule = rule(
        "r3",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 3, false),
        "transform",
        vec![
            json!({"cssProperty":"transform","value":{"kind":"transforms","operations":[{"scale":{"x":2.0,"y":2.0}}]}}),
        ],
        json!(null),
    );
    let animation_rule = rule(
        "r4",
        "test",
        json!({"compounds":[class(&["animated"])]}),
        ([0, 1, 0], None, 4, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"fade 500ms both","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "div",
        "card animated",
        vec![],
        vec![
            declaration("width", "width"),
            declaration("opacity", "opacity"),
            declaration("transform", "transform"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model_with_keyframes(
        root,
        vec![width_rule, opacity_rule, transform_rule, animation_rule],
        vec![],
        vec![keyframes("fade", &["opacity", "translate"])],
    );
    let target = target(&expand(&source, Some(800.0)).model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "width is outside the keyframes' animated property set: {target:#?}"
    );
    assert!(
        matches!(opacity(&target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "opacity is explicitly animated by the candidate keyframes: {target:#?}"
    );
    assert!(
        matches!(transform(&target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "translate keyframes still invalidate the composed transform measurement: {target:#?}"
    );
}

#[test]
fn keyframe_var_longhand_targets_keep_unanimated_properties_proven() {
    // Generated example: `var()` in the keyframe value changes only the value, never
    // the animated property set (CSS Variables 1 §3.2, CSS Animations 1 §4). The
    // static `height` declaration exists so the animated property has a winner that
    // must stay unresolved exactly as before.
    let css = "@keyframes slide-up { from { height: var(--content-height) } to { height: 0 } }\
        .panel[data-state=closed] { animation: .3s ease-out slide-up; height: 120px }\
        [hidden] { display: none }";
    let source = keyframe_var_source(css);
    let cascade = source.built_css_cascade.as_ref().expect("cascade");
    let slide_up = cascade
        .keyframes
        .iter()
        .find(|frames| frames.name == "slide-up")
        .expect("slide-up keyframes");
    assert_eq!(slide_up.properties, ["height"]);
    assert!(!slide_up.properties_unknown);
    let panel = keyframe_var_panel(&source);
    assert_eq!(
        display_of(&panel),
        Some(sm::StyleValue::Keyword {
            value: "none".into()
        }),
        "display is outside the animated property set and stays proven: {panel:#?}"
    );
    assert!(
        matches!(
            style_value(&panel, sm::StyleProperty::Height),
            Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"
        ),
        "height is animated and stays unresolved exactly as before: {panel:#?}"
    );
}

#[test]
fn a_waiting_transform_names_the_one_declaration_that_gives_it() {
    let text = |rest: &str| {
        let css = format!(
            "@keyframes in {{ from {{ transform: translateY(9px) }} }} \
             .panel {{ animation: in 1s paused; {rest} }}"
        );
        let panel = keyframe_var_panel(&keyframe_var_source(&css));
        match style_value(&panel, sm::StyleProperty::Transform).cloned() {
            Some(sm::StyleValue::Unresolved { text, .. }) => text,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(
        text("transform: translateY(4px)"),
        "transform: translateY(4px)"
    );
    for rest in [
        "transform: translateY(4px); rotate: 9deg",
        "--y: 4px; transform: translateY(var(--y))",
    ] {
        assert_eq!(text(rest), "transform: unproven cascade winner", "{rest}");
    }
}

#[test]
fn keyframe_unexpanded_shorthand_var_keeps_every_property_unknown() {
    // `all` writes nearly every property (CSS Cascade 5 §3.2) and has no list of longhands, so
    // a pending substitution in its value cannot be attributed to a proven property set.
    let css = "@keyframes ring { to { all: var(--ring) } }\
        .panel[data-state=closed] { animation: .3s ease-out ring; height: 120px }\
        [hidden] { display: none }";
    let source = keyframe_var_source(css);
    let cascade = source.built_css_cascade.as_ref().expect("cascade");
    let ring = cascade
        .keyframes
        .iter()
        .find(|frames| frames.name == "ring")
        .expect("ring keyframes");
    assert!(ring.properties_unknown);
    let panel = keyframe_var_panel(&source);
    assert!(
        matches!(
            display_of(&panel),
            Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"
        ),
        "an unknown keyframe property set still covers display: {panel:#?}"
    );
    assert!(
        matches!(
            style_value(&panel, sm::StyleProperty::Height),
            Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"
        ),
        "an unknown keyframe property set still covers height: {panel:#?}"
    );
}

#[test]
fn animation_name_longhand_is_animation_evidence() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let animation_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["animated"])]}),
        ([0, 1, 0], None, 2, false),
        "animation-name",
        vec![json!({"cssProperty":"animation-name","value":{"kind":"keyword","value":"fade"}})],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "div",
        "card animated",
        vec![],
        vec![declaration("width", "width")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model_with_keyframes(
        root,
        vec![width_rule, animation_rule],
        vec![],
        vec![keyframes("fade", &["width"])],
    );
    let target = target(&expand(&source, Some(800.0)).model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "animation-name must participate in animation evidence: {target:#?}"
    );
}

#[test]
fn proven_animation_name_custom_property_is_substituted_before_scoping() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let custom_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["shell"])]}),
        ([0, 1, 0], None, 2, false),
        "--animate-fade",
        vec![
            json!({"cssProperty":"--animate-fade","value":{"kind":"unresolved","text":"fade 500ms both","reason":"custom property token stream"}}),
        ],
        json!(null),
    );
    let animation_rule = rule(
        "r3",
        "test",
        json!({"compounds":[class(&["animated"])]}),
        ([0, 1, 0], None, 3, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"var(--animate-fade)","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "div",
        "card animated",
        vec![],
        vec![declaration("width", "width")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model_with_keyframes(
        root,
        vec![width_rule, custom_rule, animation_rule],
        vec![],
        vec![keyframes("fade", &["opacity"])],
    );
    let target = target(&expand(&source, Some(800.0)).model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "a proven var() animation name is scoped like a literal name: {target:#?}"
    );
}

#[test]
fn boolean_reduced_motion_media_and_animation_none_do_not_invalidate_width() {
    let boolean_media = json!([{
        "query":"(prefers-reduced-motion)",
        "booleanFeatures":["prefers-reduced-motion"]
    }]);
    let mut fading_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["animated"])]}),
        ([0, 1, 0], None, 2, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"fade 500ms both","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    fading_rule["when"] = boolean_media.clone();
    let mut none_rule = rule(
        "r3",
        "test",
        json!({"compounds":[class(&["animated"])]}),
        ([0, 1, 0], None, 3, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"none","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    none_rule["when"] = boolean_media;

    for (animation_rule, reduced_motion, label) in [
        (
            fading_rule,
            false,
            "false boolean media feature excludes fade",
        ),
        (
            none_rule,
            true,
            "animation:none is not an animation even when the media matches",
        ),
    ] {
        let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
        let target_node = element(
            "target@0",
            "div",
            "card animated",
            vec![],
            vec![declaration("width", "width")],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let source = model_with_keyframes(
            root,
            vec![width_rule, animation_rule],
            vec![],
            vec![keyframes("fade", &["width"])],
        );
        let media = MediaEnvironment {
            prefers_reduced_motion: if reduced_motion {
                sm::MediaReducedMotion::Reduce
            } else {
                sm::MediaReducedMotion::NoPreference
            },
            ..MediaEnvironment::default()
        };
        let target = target(&expand_with_media(&source, Some(800.0), false, media).model);
        assert!(
            matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
            "{label}: {target:#?}"
        );
    }
}

#[test]
fn observer_uncertain_animation_only_invalidates_properties_in_candidate_keyframes() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let opacity_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "opacity",
        vec![json!({"cssProperty":"opacity","value":{"kind":"number","value":0.8}})],
        json!(null),
    );
    let animation_rule = rule(
        "r3",
        "test",
        json!({"compounds":[{"classes":["animated"],"pseudoClasses":[{"name":"not","selectors":[{"compounds":[{"attributes":[{"name":"no-intersect"}]}]}]}]}]}),
        ([0, 1, 0], None, 3, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"fade 500ms both","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    let mut target_node = element(
        "target@0",
        "div",
        "card animated",
        vec![],
        vec![
            declaration("width", "width"),
            declaration("opacity", "opacity"),
        ],
    );
    target_node["props"]["no-intersect"] = json!({"kind":"literal","value":true});
    target_node["props"]["data-dui-measurement"] = json!({"kind":"literal","value":"unresolved"});
    target_node["props"]["data-dui-measurement-reads"] =
        json!({"kind":"literal","value":"IntersectionObserver"});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model_with_keyframes(
        root,
        vec![width_rule, opacity_rule, animation_rule],
        vec![],
        vec![keyframes("fade", &["opacity"])],
    );
    let target = target(&expand_with_execution(&source, Some(800.0), true).model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "observer uncertainty is scoped to the keyframes' animated properties: {target:#?}"
    );
    assert!(
        matches!(opacity(&target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "opacity remains inside the uncertain animation's keyframes: {target:#?}"
    );
}

#[test]
fn unresolved_intersection_observer_measurement_degrades_execution_animation_evidence() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let animation_rule = rule(
        "r2",
        "test",
        json!({"compounds":[{"classes":["animated"],"pseudoClasses":[{"name":"not","selectors":[{"compounds":[{"attributes":[{"name":"no-intersect"}]}]}]}]}]}),
        ([0, 1, 0], None, 2, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"fade 500ms both","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    let mut target_node = element(
        "target@0",
        "div",
        "card animated",
        vec![],
        vec![declaration("width", "width")],
    );
    target_node["props"]["no-intersect"] = json!({"kind":"literal","value":true});
    target_node["props"]["data-dui-measurement"] = json!({"kind":"literal","value":"unresolved"});
    target_node["props"]["data-dui-measurement-reads"] =
        json!({"kind":"literal","value":"IntersectionObserver"});
    let mut active_node = target_node.clone();
    active_node["props"]
        .as_object_mut()
        .expect("props")
        .remove("no-intersect");
    let active = model_with_keyframes(
        element("root@0", "section", "shell", vec![active_node], vec![]),
        vec![width_rule.clone(), animation_rule.clone()],
        vec![],
        vec![keyframes("fade", &["width"])],
    );
    let before_callback = |source| {
        let options = ExpandOptions {
            component: "root".into(),
            values: InputValues::default(),
            viewport: Some(Viewport {
                width: 800.,
                height: Some(844.),
                initial_font_size: 16.,
                color_scheme: None,
                media: MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: true,
            proven_container_inline_sizes: Default::default(),
        };
        target(
            &dui_expand::expand_for_layout_feedback(source, &options)
                .expect("feedback")
                .model,
        )
    };
    assert!(matches!(
        width(&before_callback(&active)),
        Some(sm::StyleValue::Unresolved { .. })
    ));
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model_with_keyframes(
        root,
        vec![width_rule, animation_rule],
        vec![],
        vec![keyframes("fade", &["width"])],
    );
    let static_target = target(&expand_with_execution(&source, Some(800.0), false).model);
    assert!(
        matches!(width(&static_target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "static expansion is not affected by execution measurement evidence: {static_target:#?}"
    );
    assert!(
        matches!(width(&before_callback(&source)),Some(sm::StyleValue::Length {value,..}) if *value==42.)
    );
    let executed_target = target(&expand_with_execution(&source, Some(800.0), true).model);
    assert!(
        matches!(width(&executed_target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "undelivered IntersectionObserver state makes animation applicability unproven: {executed_target:#?}"
    );
}

#[test]
fn unresolved_intersection_observer_measurement_does_not_reopen_unmatched_animation_rules() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let animation_rule = rule(
        "r2",
        "test",
        json!({"compounds":[{"classes":["animated"],"pseudoClasses":[{"name":"not","selectors":[{"compounds":[{"attributes":[{"name":"no-intersect"}]}]}]}]}]}),
        ([0, 1, 0], None, 2, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"fade 500ms both","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    let mut target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("width", "width")],
    );
    target_node["props"]["data-dui-measurement"] = json!({"kind":"literal","value":"unresolved"});
    target_node["props"]["data-dui-measurement-reads"] =
        json!({"kind":"literal","value":"IntersectionObserver"});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![width_rule, animation_rule], vec![]);
    let target = target(&expand_with_execution(&source, Some(800.0), true).model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "uncertain observer delivery must not reopen unrelated class evidence: {target:#?}"
    );
}

#[test]
fn time_dependent_execution_state_is_unresolved_not_settled() {
    let card_width = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let mut target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("width", "width")],
    );
    target_node["props"]["data-dui-time-dependent"] = json!({"kind":"literal","value":"timer"});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![card_width], vec![]);
    let static_target = target(&expand_with_execution(&source, Some(800.0), false).model);
    assert!(
        matches!(width(&static_target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "static expansion has no execution clock: {static_target:#?}"
    );
    let executed = expand_with_execution(&source, Some(800.0), true);
    let executed_target = target(&executed.model);
    assert!(
        matches!(width(&executed_target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason.starts_with("time-dependent:")),
        "a value a timer changed after time advanced is not a settled fact: {executed_target:#?}"
    );
    let unchanged = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("width", "width")],
    );
    let root = element("root@0", "section", "shell", vec![unchanged], vec![]);
    let source = model(
        root,
        vec![width_rule(
            "r1",
            json!({"compounds":[class(&["card"])]}),
            1,
            42.0,
        )],
        vec![],
    );
    let untouched = target(&expand_with_execution(&source, Some(800.0), true).model);
    assert!(
        matches!(width(&untouched), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "elements no timer touched keep their settled values: {untouched:#?}"
    );
}

fn animated_variable_case(css: &str, legacy: bool) -> sm::Element {
    compiled_variable_case(css, legacy, vec![])
}

#[test]
fn inline_text_variables_respect_animated_and_local_custom_properties() {
    for (rules, expected) in [
        (
            ".panel{--weight:500;--alias:var(--weight)}.card{--weight:300}",
            Some(500.),
        ),
        (".panel{--alias:500;animation:change 1s}", None),
        (
            ".panel{--alias:500;animation:change 1s}.card{--alias:600}",
            Some(600.),
        ),
        (".card{--alias:500;animation:direct 1s}", None),
    ] {
        let css = format!(
            "@keyframes change{{to{{--alias:900}}}}@keyframes direct{{to{{font-weight:900}}}}{rules}"
        );
        let raw = "var(--alias, 400)";
        let inline = json!({"property":"fontWeight","value":{"kind":"unresolved","text":raw,"reason":"CSS custom property depends on the element cascade environment"},
            "from":{"syntax":"inline","text":format!("font-weight:{raw}"),"location":location()}});
        let card = compiled_variable_case(&css, false, vec![inline]);
        let weight = card
            .style
            .iter()
            .find(|d| {
                d.from.syntax == sm::StyleSyntax::Inline
                    && d.property == sm::StyleProperty::FontWeight
            })
            .expect("inline weight");
        match expected {
            None => assert!(
                matches!(weight.value, sm::StyleValue::Unresolved { .. }),
                "{rules}: {weight:?}"
            ),
            Some(want) => assert!(
                matches!(weight.value,sm::StyleValue::Number{value} if value==want),
                "{rules}: {weight:?}"
            ),
        }
    }
}

#[test]
fn animated_variable_keeps_independent_literals_and_unrelated_variables() {
    for declarations in [
        "animation:reveal 1s;width:42px",
        "animation:reveal 1s;--Gap:42px;width:var(--Gap)",
        "animation:reveal 1s;--other:42px;width:var(--other,var(--gap))",
        "--gap:42px;width:var(--gap)",
    ] {
        let css = format!(
            "@keyframes reveal{{from{{--gap:0px}}to{{--gap:var(--size,10px)}}}}.card{{{declarations}}}"
        );
        let card = animated_variable_case(&css, false);
        assert!(
            matches!(
                width(&card),
                Some(sm::StyleValue::Length { value: 42.0, .. })
            ),
            "{css}: {:?}",
            width(&card)
        );
        assert_keyword(&card, sm::StyleProperty::Display, "block");
    }
}

#[test]
fn animated_variable_prevents_static_or_fallback_geometry_across_ancestors() {
    for rules in [
        ".card{animation:reveal 1s;--gap:42px;width:var(--gap)}",
        ".card{animation:reveal 1s;width:var(--gap,42px)}",
        ".card{animation:reveal 1s;--a:var(--gap,42px);--b:var(--a);width:var(--b)}",
        ".panel{animation:reveal 1s;--gap:42px}.card{width:var(--gap)}",
        ".panel{animation:reveal 1s;--size:var(--gap,42px)}.card{--gap:8px;width:var(--size)}",
        ".panel{animation:reveal 1s}.card{width:var(--missing,var(--gap,42px))}",
        ".card{animation:reveal 1s;width:var(--gap/**/,42px)}",
        r".card{animation:reveal 1s;width:var(--g\61 p,42px)}",
    ] {
        let css = format!("@keyframes reveal{{to{{--gap:var(--size,10px)}}}}{rules}");
        let card = animated_variable_case(&css, false);
        assert!(
            matches!(width(&card), Some(sm::StyleValue::Unresolved { .. })),
            "{rules}: {:?}",
            width(&card)
        );
    }
}

#[test]
fn animated_variable_local_reset_blocks_inheritance_and_dynamic_names_do_not_recurse() {
    let css = "@keyframes reveal{to{--gap:5px}}.panel{animation:reveal 1s}.card{--gap:42px;width:var(--gap)}";
    let card = animated_variable_case(css, false);
    assert!(matches!(
        width(&card),
        Some(sm::StyleValue::Length { value: 42.0, .. })
    ));
    let css = "@keyframes reveal{to{--name:other}}.card{--name:reveal;animation-name:var(--name);width:42px}";
    assert!(matches!(
        width(&animated_variable_case(css, false)),
        Some(sm::StyleValue::Unresolved { .. })
    ));
}

#[test]
fn animated_variable_keeps_legacy_unknown_and_direct_keyframe_effects() {
    let css =
        "@keyframes reveal{to{--gap:5px;opacity:0}}.card{animation:reveal 1s;opacity:1;width:42px}";
    let card = animated_variable_case(css, false);
    assert!(matches!(
        width(&card),
        Some(sm::StyleValue::Length { value: 42.0, .. })
    ));
    assert!(matches!(
        opacity(&card),
        Some(sm::StyleValue::Unresolved { .. })
    ));
    assert!(matches!(
        width(&animated_variable_case(css, true)),
        Some(sm::StyleValue::Unresolved { .. })
    ));
}
