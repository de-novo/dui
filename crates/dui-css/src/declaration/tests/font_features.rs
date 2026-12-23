//! Font features and variations.

use super::super::parse::declaration;
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

#[test]
fn font_feature_settings_parse_tags_values_and_duplicate_precedence() {
    let Some((props, V::FontFeatures { settings })) = declaration(
        "font-feature-settings",
        "\"tnum\" 1, 'liga' off, \"tnum\" 0",
    ) else {
        panic!("font-feature-settings must parse");
    };
    assert_eq!(props, vec![P::FontFeatures]);
    assert_eq!(settings.len(), 2);
    assert_eq!(settings[0].tag, "liga");
    assert_eq!(settings[0].value, 0);
    assert_eq!(settings[1].tag, "tnum");
    assert_eq!(settings[1].value, 0);
    assert!(matches!(
        declaration("font-feature-settings", "normal").expect("normal").1,
        V::Keyword { ref value } if value == "normal"
    ));
    for invalid in ["tnum", "\"tnum\" -1", "\"tnum\" 1 2", "\"toolong\""] {
        assert!(
            matches!(
                declaration("font-feature-settings", invalid)
                    .expect("kept")
                    .1,
                V::Unresolved { .. }
            ),
            "{invalid}"
        );
    }
}

#[test]
fn font_variation_settings_parse_finite_axis_values() {
    let Some((props, V::FontVariationAxes { axes })) = declaration(
        "font-variation-settings",
        "\"wght\" 700, \"slnt\" calc(1 - 13)",
    ) else {
        panic!("font-variation-settings must parse");
    };
    assert_eq!(props, vec![P::FontVariationAxes]);
    assert_eq!(axes.len(), 2);
    assert_eq!(axes[0].tag, "slnt");
    assert!((axes[0].value + 12.0).abs() < 0.000001);
    assert_eq!(axes[1].tag, "wght");
    assert!((axes[1].value - 700.0).abs() < 0.000001);
    assert!(
        axes.iter()
            .all(|axis| axis.origin == m::FontVariationAxisOrigin::Explicit)
    );
}

#[test]
fn font_variant_numeric_and_ligatures_map_spec_feature_tags() {
    let Some((_, V::FontFeatures { settings })) =
        declaration("font-variant-numeric", "tabular-nums slashed-zero")
    else {
        panic!("font-variant-numeric must parse");
    };
    assert_eq!(
        settings
            .iter()
            .map(|setting| (setting.tag.as_str(), setting.value))
            .collect::<Vec<_>>(),
        vec![("tnum", 1), ("zero", 1)]
    );
    assert!(matches!(
        declaration("font-variant-numeric", "tabular-nums proportional-nums")
            .expect("kept")
            .1,
        V::Unresolved { .. }
    ));

    let Some((_, V::FontFeatures { settings })) =
        declaration("font-variant-ligatures", "no-common-ligatures contextual")
    else {
        panic!("font-variant-ligatures must parse");
    };
    assert_eq!(
        settings
            .iter()
            .map(|setting| (setting.tag.as_str(), setting.value))
            .collect::<Vec<_>>(),
        vec![("calt", 1), ("clig", 0), ("liga", 0)]
    );
    let Some((_, V::FontFeatures { settings })) = declaration("font-variant-ligatures", "none")
    else {
        panic!("none must parse");
    };
    assert!(
        settings
            .iter()
            .any(|setting| setting.tag == "liga" && setting.value == 0)
    );
}

#[test]
fn font_variant_caps_position_east_asian_and_width_map_feature_inputs() {
    for (property, raw, expected) in [
        (
            "font-variant-caps",
            "all-small-caps",
            vec![("c2sc", 1), ("smcp", 1)],
        ),
        ("font-variant-position", "super", vec![("sups", 1)]),
        (
            "font-variant-east-asian",
            "ruby full-width",
            vec![("fwid", 1), ("ruby", 1)],
        ),
    ] {
        let Some((_, V::FontFeatures { settings })) = declaration(property, raw) else {
            panic!("{property} must parse");
        };
        assert_eq!(
            settings
                .iter()
                .map(|setting| (setting.tag.as_str(), setting.value))
                .collect::<Vec<_>>(),
            expected,
            "{property}: {raw}"
        );
    }
    let Some((_, V::FontVariationAxes { axes })) = declaration("font-stretch", "condensed") else {
        panic!("font-stretch alias must parse");
    };
    assert_eq!(axes.len(), 1);
    assert_eq!(axes[0].tag, "wdth");
    assert!((axes[0].value - 75.0).abs() < 0.000001);
}
