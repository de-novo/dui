use super::*;
use crate::test_support::*;
use crate::*;
use serde_json::json;

#[test]
fn expanded_root_font_size_drives_rem_lengths() {
    let model = json!({
        "documentStyle":{"rootFontSize":{"value":13,"unit":"px"}}
    });
    let effective = render_env_for_model(&model, &env());
    assert_eq!(
        length_px(&json!({"value":2,"unit":"rem"}), &effective, 10.0, 100.0),
        Some(LengthValue::Px(26.0))
    );
}

#[test]
fn model_color_scheme_wins_over_implicit_fallback_and_marks_only_unproven_light() {
    let model = json!({
        "documentStyle":{"colorScheme":"dark"},
        "components":[{"root":{"kind":"element","id":"root","tag":"main","style":[]}}]
    });
    assert_eq!(
        resolve_document_color_scheme(&model, None),
        ("dark".into(), false)
    );
    assert_eq!(
        resolve_document_color_scheme(&model, Some("light")),
        ("light".into(), false)
    );
    let bare =
        json!({"components":[{"root":{"kind":"element","id":"root","tag":"main","style":[]}}]});
    assert_eq!(
        resolve_document_color_scheme(&bare, None),
        ("light".into(), true)
    );
    let env = RenderEnv {
        color_scheme_unproven: true,
        ..env()
    };
    let report = analyze_model(&bare, &env);
    assert!(
        report
            .unresolved
            .iter()
            .any(|item| item.property == "colorScheme")
    );
}

#[test]
fn viewer_resolves_each_document_until_a_theme_is_selected() {
    let mut viewer = RenderEnv::viewer();
    let bare =
        json!({"components":[{"root":{"kind":"element","id":"demo","tag":"main","style":[]}}]});
    let mut dark = bare.clone();
    dark["documentStyle"] = json!({"colorScheme":"dark"});
    let mut light = bare.clone();
    light["documentStyle"] = json!({"colorScheme":"light"});
    let mut normal = bare.clone();
    normal["documentStyle"] = json!({"colorScheme":"normal"});
    let check = |model: &serde_json::Value, env: &RenderEnv, scheme: &str, missing: bool| {
        let card = render_env_for_model(model, env);
        assert_eq!(card.color_scheme, scheme);
        assert_eq!(card.color_scheme_unproven, missing);
        let report = analyze_model(model, env);
        assert_eq!(
            report
                .unresolved
                .iter()
                .filter(|entry| entry.property == "colorScheme")
                .count(),
            usize::from(missing)
        );
        assert!(
            report
                .unresolved
                .iter()
                .any(|entry| entry.property == "rootFontSize")
        );
    };
    for (model, scheme, missing) in [
        (&bare, "light", true),
        (&dark, "dark", false),
        (&light, "light", false),
        (&normal, "light", true),
        (&bare, "light", true),
    ] {
        check(model, &viewer, scheme, missing);
        let desktop = card_env(model, viewer.width, viewer.height, None);
        assert_eq!(
            (desktop.color_scheme.as_str(), desktop.color_scheme_unproven),
            (scheme, missing)
        );
    }
    viewer.toggle_preview_scheme();
    check(&bare, &viewer, "dark", false);
    check(&light, &viewer, "dark", false);
    viewer.toggle_preview_scheme();
    check(&bare, &viewer, "light", false);
    check(&dark, &viewer, "light", false);
    check(&bare, &RenderEnv::viewer(), "light", true);
}
