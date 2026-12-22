//! The motion path properties.

use crate::support::cases::inline_panel;
use crate::support::model::keyframe_var_panel;
use crate::support::rules::keyframe_var_source;
use crate::support::values::style_value;
use dui_core::source_model as sm;

/// The path text and distance the panel ends with, and whether its transform has a slot for
/// the offset transform.
fn motion_of(panel: &sm::Element) -> (Option<String>, Option<f64>, bool) {
    let path = style_value(panel, sm::StyleProperty::OffsetPath)
        .map(|value| serde_json::to_string(value).expect("json"));
    let distance = match style_value(panel, sm::StyleProperty::OffsetDistance) {
        Some(sm::StyleValue::Length { value, .. }) => Some(*value),
        _ => None,
    };
    let slot = matches!(
        style_value(panel, sm::StyleProperty::Transform),
        Some(sm::StyleValue::Transforms { operations })
            if operations
                .iter()
                .any(|operation| matches!(operation, sm::TransformOperation::Offset(_)))
    );
    (path, distance, slot)
}

#[test]
fn the_offset_shorthand_sets_and_resets_its_longhands() {
    // Chrome 161 computed values (Motion Path 1 §2.6).
    let no_path = |path: &Option<String>| path.as_deref().is_none_or(|path| path.contains("none"));
    let old = "offset-path: path(\"M0 0 L100 0\"); offset-distance: 40%";
    let transform = "transform: translateX(4px)";
    let as_rule = |css: &str| keyframe_var_panel(&keyframe_var_source(css));
    for panel in [
        as_rule(&format!(".panel {{ {transform}; {old}; offset: none }}")),
        inline_panel("", &format!("{transform}; {old}; offset: none"), true),
        inline_panel(
            &format!(".panel {{ {transform}; {old} }}"),
            "offset: none",
            true,
        ),
    ] {
        let (path, distance, slot) = motion_of(&panel);
        assert!(no_path(&path), "{path:?}");
        assert_eq!((distance.unwrap_or(0.0), slot), (0.0, false), "{panel:#?}");
        assert!(
            !panel.unresolved_style.iter().any(|issue| {
                issue
                    .css_property
                    .as_deref()
                    .is_some_and(|name| name.starts_with("offset"))
            }),
            "{:#?}",
            panel.unresolved_style
        );
    }
    let new = "offset: path(\"M0 0 L50 0\") 10%";
    for panel in [
        as_rule(&format!(".panel {{ {transform}; {old}; {new} }}")),
        inline_panel("", &format!("{transform}; {old}; {new}"), true),
        inline_panel(&format!(".panel {{ {transform}; {old} }}"), new, true),
        inline_panel(&format!(".panel {{ {transform} }}"), new, false),
    ] {
        let (path, distance, slot) = motion_of(&panel);
        let path = path.expect("path");
        assert!(path.contains("50") && !path.contains("100"), "{path}");
        assert_eq!((distance, slot), (Some(10.0), true));
    }
    // A shorthand without a distance resets it.
    let (path, distance, _) = motion_of(&as_rule(&format!(
        ".panel {{ {old}; offset: path(\"M0 0 L50 0\") }}"
    )));
    assert!(path.is_some());
    assert_eq!(distance.unwrap_or(0.0), 0.0);
}
