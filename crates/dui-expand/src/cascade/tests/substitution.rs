//! Substitution and animation dominance across a whole tree.

use super::support::{class_elem, elem, expand_tree_with_css, find_by_id};
use dui_core::source_model as sm;
use serde_json::json;

#[test]
fn custom_property_substitution_canonicalizes_display_and_zoom_and_preserves_unknowns() {
    let css = r#"
            .host { display: flex; zoom: 2; }
            .d-flex { --d: inline flex; display: var(--d); }
            .d-webkit { --d: -webkit-flex; display: VAR(--d); }
            .d-inherit { display: var(--missing, inherit); }
            .d-ruby { --d: ruby; display: var(--d); }
            .z-pct { --z: 150%; zoom: var(--z); }
            .z-calc { --z: CALC(1 + 0.5); zoom: VAR(--z); }
            .z-inherit { zoom: var(--missing, inherit); }
            .z-neg { --z: -1; zoom: var(--z); }
            .z-reset { --z: reset; zoom: var(--z); }
        "#;
    let mut root = elem(
        "root",
        "div",
        vec![],
        vec![
            class_elem("d-flex", "d-flex"),
            class_elem("d-webkit", "d-webkit"),
            class_elem("d-inherit", "d-inherit"),
            class_elem("d-ruby", "d-ruby"),
            class_elem("z-pct", "z-pct"),
            class_elem("z-calc", "z-calc"),
            class_elem("z-inherit", "z-inherit"),
            class_elem("z-neg", "z-neg"),
            class_elem("z-reset", "z-reset"),
        ],
    );
    root["props"]["className"] = json!({"kind": "literal", "value": "host"});
    let node = expand_tree_with_css(root, css);

    let style_of = |id: &str, prop: sm::StyleProperty| {
        find_by_id(&node, id)
            .style
            .iter()
            .find(|d| d.property == prop)
            .map(|d| d.value.clone())
    };
    assert_eq!(
        style_of("d-flex", sm::StyleProperty::Display),
        Some(sm::StyleValue::Keyword {
            value: "inline-flex".into()
        })
    );
    assert_eq!(
        style_of("d-webkit", sm::StyleProperty::Display),
        Some(sm::StyleValue::Keyword {
            value: "flex".into()
        })
    );
    assert_eq!(
        style_of("d-inherit", sm::StyleProperty::Display),
        Some(sm::StyleValue::Keyword {
            value: "flex".into()
        })
    );
    assert!(
        matches!(
            style_of("d-ruby", sm::StyleProperty::Display),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "{:?}",
        style_of("d-ruby", sm::StyleProperty::Display)
    );
    assert_eq!(
        style_of("z-pct", sm::StyleProperty::Zoom),
        Some(sm::StyleValue::Number { value: 1.5 })
    );
    assert_eq!(
        style_of("z-calc", sm::StyleProperty::Zoom),
        Some(sm::StyleValue::Number { value: 1.5 })
    );
    assert_eq!(
        style_of("z-inherit", sm::StyleProperty::Zoom),
        Some(sm::StyleValue::Number { value: 2.0 })
    );
    assert!(
        matches!(
            style_of("z-neg", sm::StyleProperty::Zoom),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "{:?}",
        style_of("z-neg", sm::StyleProperty::Zoom)
    );
    assert!(
        matches!(
            style_of("z-reset", sm::StyleProperty::Zoom),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "{:?}",
        style_of("z-reset", sm::StyleProperty::Zoom)
    );
}

#[test]
fn animation_cascade_dominance_drops_superseded_rules_and_keeps_active_ones() {
    let css = r#"
            @keyframes grow { from { width: 10px; } to { width: 50px; } }
            @keyframes fade { from { opacity: 0; } to { opacity: 1; } }
            .a { animation: grow 1s; width: 100px; }
            .a.off { animation-name: none; }
            .b { animation-name: grow; width: 100px; }
            .b.off { animation: none; }
            .c { -webkit-animation: grow 1s; animation: fade 1s; width: 100px; }
            .d { animation: grow 1s; animation-duration: 2s; }
            .d.reset { animation: fade 200ms; }
            .e { animation-name: none; }
            .e.on { animation: grow 1s; }
            .f { animation: 1s ease; }
            .f.on { animation-name: grow; }
            .g { animation: grow 1s !important; }
            .g.off { animation: none; }
        "#;
    let root = elem(
        "root",
        "div",
        vec![],
        vec![
            class_elem("a-off", "a off"),
            class_elem("b-off", "b off"),
            class_elem("c-unprefixed", "c"),
            class_elem("d-reset", "d reset"),
            class_elem("e-on", "e on"),
            class_elem("f-on", "f on"),
            class_elem("g-important", "g off"),
        ],
    );
    let node = expand_tree_with_css(root, css);

    let anim_props = |id: &str| -> Vec<(String, String)> {
        find_by_id(&node, id)
            .unmodeled_style
            .iter()
            .map(|u| (u.css_property.clone(), u.text.clone()))
            .collect()
    };
    let width_is_known = |id: &str| {
        find_by_id(&node, id).style.iter().any(|d| {
            d.property == sm::StyleProperty::Width
                && matches!(d.value, sm::StyleValue::Length { value, .. } if (value - 100.0).abs() < 0.01)
        })
    };

    assert!(anim_props("a-off").is_empty(), "{:?}", anim_props("a-off"));
    assert!(
        width_is_known("a-off"),
        "superseded grow must not override width"
    );
    assert!(anim_props("b-off").is_empty(), "{:?}", anim_props("b-off"));
    assert!(
        width_is_known("b-off"),
        "superseded grow must not override width"
    );
    assert_eq!(
        anim_props("c-unprefixed")
            .iter()
            .map(|(p, _)| p.as_str())
            .collect::<Vec<_>>(),
        vec!["animation"]
    );
    assert!(
        width_is_known("c-unprefixed"),
        "later fade supersedes -webkit-animation: grow"
    );
    assert_eq!(
        anim_props("d-reset")
            .iter()
            .map(|(p, _)| p.as_str())
            .collect::<Vec<_>>(),
        vec!["animation"]
    );
    assert_eq!(
        anim_props("e-on")
            .iter()
            .map(|(p, _)| p.as_str())
            .collect::<Vec<_>>(),
        vec!["animation"]
    );
    let f_props: Vec<String> = anim_props("f-on").into_iter().map(|(p, _)| p).collect();
    assert!(
        f_props.contains(&"animation".to_owned()) && f_props.contains(&"animation-name".to_owned()),
        "lower-ranked shorthand timing must be preserved for higher-ranked animation-name: {f_props:?}"
    );
    assert_eq!(
        anim_props("g-important")
            .iter()
            .map(|(p, _)| p.as_str())
            .collect::<Vec<_>>(),
        vec!["animation"]
    );
}

#[test]
fn adjacent_variable_tokens_in_shorthands() {
    use sm::StyleProperty as P;
    let css = ".test { --s:10px; --t:40px; padding:var(--s)var(--t);
        margin:var(--s)var(--t); border:var(--s)solid red }
        .plain { padding:10px 40px; margin:10px 40px; border:10px solid red }";
    let root = elem(
        "root",
        "div",
        vec![],
        vec![class_elem("test", "test"), class_elem("plain", "plain")],
    );
    let node = expand_tree_with_css(root, css);
    for prop in [
        P::PaddingTop,
        P::PaddingEnd,
        P::MarginTop,
        P::MarginEnd,
        P::BorderTopWidth,
    ] {
        let value = |id: &str| {
            find_by_id(&node, id)
                .style
                .iter()
                .find(|d| d.property == prop)
                .map(|d| d.value.clone())
        };
        assert!(value("plain").is_some(), "{prop:?}");
        assert_eq!(value("test"), value("plain"), "{prop:?}");
    }
}

#[test]
fn adjacent_percentage_padding_matches_spaced_values() {
    use sm::StyleProperty as P;
    for second in ["40px", "40%"] {
        let css = format!(
            ".test {{ --s:10%; --t:{second}; padding:var(--s)var(--t) }}
             .plain {{ padding:10% {second} }}"
        );
        let root = elem(
            "root",
            "div",
            vec![],
            vec![class_elem("test", "test"), class_elem("plain", "plain")],
        );
        let node = expand_tree_with_css(root, &css);
        for prop in [
            P::PaddingTop,
            P::PaddingEnd,
            P::PaddingBottom,
            P::PaddingStart,
        ] {
            let value = |id: &str| {
                find_by_id(&node, id)
                    .style
                    .iter()
                    .find(|d| d.property == prop)
                    .map(|d| d.value.clone())
            };
            assert!(value("plain").is_some(), "{second} {prop:?}");
            assert_eq!(value("test"), value("plain"), "{second} {prop:?}");
        }
    }
}

#[test]
fn slash_before_a_function_resolves_opacity_in_the_built_palette() {
    use sm::StyleProperty as P;
    for (rule, property, expected) in [
        (
            "color:rgb(251 146 60/var(--tw-text-opacity,1))",
            P::Color,
            "#fb923c",
        ),
        (
            "--o:.5;color:rgb(251 146 60/var(--o,1))",
            P::Color,
            "#fb923c80",
        ),
        (
            "--o:1;background-color:rgb(251 146 60/var(--o))",
            P::Background,
            "#fb923c",
        ),
        ("color:hsl(0 100% 50%/var(--o,1))", P::Color, "#ff0000"),
        ("color:hsl(0 100% 50% / var(--o,1))", P::Color, "#ff0000"),
        (
            "border:1px solid rgb(251 146 60/var(--o,1))",
            P::BorderTopColor,
            "#fb923c",
        ),
    ] {
        let node = expand_tree_with_css(class_elem("a", "warning"), &format!(".warning{{{rule}}}"));
        let found = find_by_id(&node, "a")
            .style
            .iter()
            .find(|d| d.property == property)
            .map(|d| &d.value);
        assert!(
            matches!(found, Some(sm::StyleValue::Color { value, .. }) if value == expected),
            "{rule}: {found:?}"
        );
    }
}
