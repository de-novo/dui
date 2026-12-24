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
