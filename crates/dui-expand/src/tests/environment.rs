//! Root font size, colour scheme, assets and other environment facts.

use super::support::{
    component, element, expand, location, model, root_component, slot, slot_expr, text,
};
use crate::environment_layer::chromium_font_size_minimums;
use crate::expand_model;
use crate::inputs::input_values;
use crate::options::{
    ExpandOptions, ExpandedModel, InputEnvironment, InputValues, MediaEnvironment,
    ResourceAvailability, Viewport,
};
use crate::static_media::refine_static_font_screen_evidence;
use dui_core::source_model as sm;
use serde_json::json;

fn font_style(value: f64, when: Option<sm::Condition>) -> sm::StyleDeclaration {
    sm::StyleDeclaration {
        important: None,
        property: sm::StyleProperty::FontSize,
        value: sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        },
        when,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Stylesheet,
            text: format!("font-size:{value}px"),
            location: sm::Location {
                file: "src/test.tsx".into(),
                line: 1,
                column: 1,
                start: 0,
                end: 1,
            },
        },
    }
}

fn color_scheme_style(value: &str, when: Option<sm::Condition>) -> sm::StyleDeclaration {
    sm::StyleDeclaration {
        important: None,
        property: sm::StyleProperty::ColorScheme,
        value: sm::StyleValue::Keyword {
            value: value.into(),
        },
        when,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Stylesheet,
            text: format!("color-scheme:{value}"),
            location: sm::Location {
                file: "src/test.tsx".into(),
                line: 1,
                column: 1,
                start: 0,
                end: 1,
            },
        },
    }
}

fn expand_root_font_model(
    width: f64,
    declarations: Vec<sm::StyleDeclaration>,
    override_size: Option<f64>,
) -> ExpandedModel {
    let mut source = model(vec![component(
        "root",
        json!({
            "kind":"branch",
            "id":"branch",
            "on":{"kind":"viewportMatches","minWidth":{"value":30,"unit":"rem"}},
            "arms":[
                {"when":{"truthy":true},"children":[element("yes","strong",Vec::new())]},
                {"when":"otherwise","children":[element("no","em",Vec::new())]}
            ],
            "location":location(),
        }),
        Vec::new(),
    )]);
    source.document_style = Some(sm::DocumentStyle {
        root: Some(sm::DocumentElementStyle {
            style: declarations,
        }),
        ..Default::default()
    });
    expand_model(
        &source,
        &ExpandOptions {
            component: "root".into(),
            values: InputValues::default(),
            viewport: Some(Viewport {
                width,
                height: Some(844.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: MediaEnvironment::default(),
            }),
            root_font_size: override_size,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion")
}

#[test]
fn the_recorded_root_size_does_not_change_rem_media_bounds() {
    let expanded = expand_root_font_model(390.0, vec![font_style(13.0, None)], None);
    assert_eq!(
        expanded
            .model
            .document_style
            .as_ref()
            .and_then(|document| document.root_font_size.as_ref())
            .map(|length| (length.value, length.unit)),
        Some((13.0, sm::LengthUnit::Px))
    );
    let root = root_component(&expanded.model).root.clone();
    let sm::Node::Element(root) = root else {
        panic!("the 30rem width query must select a branch: {root:?}");
    };
    assert_eq!(root.tag, "em");

    // A font override still applies to the document. The same 30rem
    // query switches at 480px on either side of the initial 16px font.
    for (width, expected) in [(479.0, "em"), (480.0, "strong")] {
        for override_px in [Some(12.0), Some(22.0), None] {
            let expanded = expand_root_font_model(width, vec![font_style(13.0, None)], override_px);
            let sm::Node::Element(root) = &root_component(&expanded.model).root else {
                panic!("expected a viewport branch");
            };
            assert_eq!(root.tag, expected, "{width}, {override_px:?}");
        }
    }
}

#[test]
fn viewport_conditional_root_font_size_selects_the_matching_declaration() {
    let conditional = sm::Condition {
        min_width: Some(sm::Length {
            value: 768.0,
            unit: sm::LengthUnit::Px,
        }),
        max_width: None,
        interaction: None,
        color_scheme: None,
        expr: None,
        equals: None,
        highlight: None,
    };
    let small = expand_root_font_model(
        390.0,
        vec![
            font_style(12.0, None),
            font_style(13.0, Some(conditional.clone())),
        ],
        None,
    );
    let large = expand_root_font_model(
        800.0,
        vec![font_style(12.0, None), font_style(13.0, Some(conditional))],
        None,
    );
    assert_eq!(
        small
            .model
            .document_style
            .as_ref()
            .and_then(|document| document.root_font_size.as_ref())
            .map(|length| length.value),
        Some(12.0)
    );
    assert_eq!(
        large
            .model
            .document_style
            .as_ref()
            .and_then(|document| document.root_font_size.as_ref())
            .map(|length| length.value),
        Some(13.0)
    );
}

#[test]
fn explicit_root_font_size_override_wins_over_the_model() {
    let expanded = expand_root_font_model(390.0, vec![font_style(13.0, None)], Some(15.0));
    assert_eq!(
        expanded
            .model
            .document_style
            .as_ref()
            .and_then(|document| document.root_font_size.as_ref())
            .map(|length| length.value),
        Some(15.0)
    );
    let root = root_component(&expanded.model).root.clone();
    let sm::Node::Element(root) = root else {
        panic!("30rem must be false at 390px: {root:?}");
    };
    assert_eq!(root.tag, "em");
}

#[test]
fn proven_document_color_scheme_is_recorded_additively() {
    let expanded = expand_root_font_model(
        390.0,
        vec![font_style(13.0, None), color_scheme_style("dark", None)],
        None,
    );
    assert_eq!(
        expanded
            .model
            .document_style
            .as_ref()
            .and_then(|document| document.color_scheme),
        Some(sm::ColorScheme::Dark)
    );
}

#[test]
fn static_assets_are_inputs_and_asset_references_are_resolved() {
    let sha = "a".repeat(64);
    let inputs = json!({
        "defaultState":"default",
        "states":{"default":{
            "slots":{"row":{"$asset":sha}},
            "expressions":{"nested":{"items":[{"$asset":sha}]}},
        }},
        "assets":{sha.clone():{
            "path":"public/data/row.json",
            "sha256":sha,
            "encoding":"json",
            "value":{"name":"proven","items":[1,2]}
        }}
    });
    let values = input_values(&inputs, Some("default")).expect("inputs");
    assert_eq!(values.slots["row"]["name"], json!("proven"));
    assert_eq!(
        values.expressions["nested"]["items"][0]["items"],
        json!([1, 2])
    );
    assert_eq!(values.assets[&sha]["name"], json!("proven"));
    assert!(values.exact_slots["row"].exact);
    assert!(
        values.exact_expressions["nested"].object["items"].array[0].exact,
        "nested asset references keep exact immutable JSON semantics"
    );

    let missing = json!({
        "states":{"default":{"slots":{"row":{"$asset":"b".repeat(64)}}}}
    });
    assert!(input_values(&missing, Some("default")).is_err());
}

#[test]
fn static_asset_slot_initial_expands_from_hydrated_inputs() {
    let sha = "b".repeat(64);
    let mut data = slot("root", "data", "external");
    data["initial"] = json!({
        "kind":"staticAsset",
        "path":"public/data/row.json",
        "sha256":sha,
    });
    let root = component(
        "root",
        element(
            "root@0",
            "div",
            vec![text(
                "root@1",
                vec![
                    json!({"kind":"index","object":slot_expr("root","data"),"key":{"kind":"literal","value":"name"}}),
                ],
            )],
        ),
        vec![data],
    );
    let source = model(vec![root]);
    let mut values = InputValues::default();
    values
        .assets
        .insert(sha, json!({"name":"proven static row","items":[1,2]}));
    let expanded = expand_model(
        &source,
        &ExpandOptions {
            component: "root".into(),
            values,
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    let json = serde_json::to_value(&expanded.model)
        .expect("json")
        .to_string();
    assert!(json.contains("proven static row"));
}

#[test]
fn themed_or_unproven_document_color_scheme_stays_absent() {
    let themed = sm::Condition {
        min_width: None,
        max_width: None,
        interaction: None,
        color_scheme: Some(sm::ColorScheme::Dark),
        expr: None,
        equals: None,
        highlight: None,
    };
    let expanded = expand_root_font_model(
        390.0,
        vec![
            font_style(13.0, None),
            color_scheme_style("dark", Some(themed)),
        ],
        None,
    );
    assert_eq!(
        expanded
            .model
            .document_style
            .as_ref()
            .and_then(|document| document.color_scheme),
        None
    );
    let normal = expand_root_font_model(
        390.0,
        vec![font_style(13.0, None), color_scheme_style("normal", None)],
        None,
    );
    assert_eq!(
        normal
            .model
            .document_style
            .as_ref()
            .and_then(|document| document.color_scheme),
        None
    );
}

#[test]
fn environment_state_selects_language_and_resource_availability() {
    let resource = "https://cdn.example/security.js";
    let inputs = json!({
        "defaultState":"default",
        "states":{"default":{
            "environment":{
                "language":"ko-KR",
                "resources":{resource:"failed"}
            }
        }}
    });
    let values = input_values(&inputs, Some("default")).expect("inputs");
    assert_eq!(values.environment.language.as_deref(), Some("ko-KR"));
    assert_eq!(
        values.environment.resources.get(resource),
        Some(&ResourceAvailability::Failed)
    );

    let root = component(
        "root",
        element(
            "root@0",
            "div",
            vec![text(
                "root@1",
                vec![json!({"kind":"environment","fact":"language"})],
            )],
        ),
        vec![],
    );
    let source = model(vec![root]);
    let expanded = expand_model(
        &source,
        &ExpandOptions {
            component: "root".into(),
            values: values.clone(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("language expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root element")
    };
    let [sm::Node::Text(text)] = root.children.as_slice() else {
        panic!("language text")
    };
    assert_eq!(
        text.parts,
        vec![sm::Expr::Literal {
            value: json!("ko-KR")
        }]
    );

    let root = component(
        "root",
        json!({
            "kind":"branch",
            "id":"root@0",
            "on":{
                "kind":"binary",
                "operator":"===",
                "left":{"kind":"environment","fact":"resourceAvailability","resource":resource},
                "right":{"kind":"literal","value":"failed"}
            },
            "arms":[
                {"when":{"truthy":true},"children":[element("failed","strong",Vec::new())]},
                {"when":"otherwise","children":[element("loaded","em",Vec::new())]}
            ],
            "location":location(),
        }),
        vec![],
    );
    let source = model(vec![root]);
    let expanded = expand_model(
        &source,
        &ExpandOptions {
            component: "root".into(),
            values,
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("resource expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!(
            "failed resource must select the strong arm: {:#?}",
            root_component(&expanded.model).root
        )
    };
    assert_eq!(root.tag, "strong");
}

#[test]
fn chromium_font_minimums_come_from_ua_baseline_resources() {
    assert_eq!(
        chromium_font_size_minimums("linux", None),
        Some(sm::FontSizeMinimums {
            hard_px: 0,
            logical_px: 6,
        })
    );
    assert_eq!(
        chromium_font_size_minimums("windows", Some("en-US")),
        Some(sm::FontSizeMinimums {
            hard_px: 0,
            logical_px: 6,
        })
    );
    assert_eq!(
        chromium_font_size_minimums("macos", Some("en-US")),
        Some(sm::FontSizeMinimums {
            hard_px: 0,
            logical_px: 9,
        })
    );
    assert_eq!(
        chromium_font_size_minimums("macos", Some("ko-KR")),
        Some(sm::FontSizeMinimums {
            hard_px: 0,
            logical_px: 10,
        })
    );
    assert_eq!(chromium_font_size_minimums("plan9", Some("en-US")), None);
}

#[test]
fn font_minimum_state_override_is_exact_and_recorded_in_expansion_environment() {
    let inputs = json!({
        "defaultState":"default",
        "states":{"default":{
            "environment":{
                "fontMinimums":{"hardPx":2,"logicalPx":6}
            }
        }}
    });
    let values = input_values(&inputs, Some("default")).expect("inputs");
    assert_eq!(
        values.environment.font_minimums,
        Some(sm::FontSizeMinimums {
            hard_px: 2,
            logical_px: 6,
        })
    );
    let root = component("root", element("root@0", "div", vec![]), vec![]);
    let source = model(vec![root]);
    let expanded = expand_model(
        &source,
        &ExpandOptions {
            component: "root".into(),
            values,
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("font minimum expansion");
    assert_eq!(
        expanded.model.environment.and_then(|env| env.font_minimums),
        Some(sm::FontSizeMinimums {
            hard_px: 2,
            logical_px: 6,
        })
    );

    for missing_key in ["hardPx", "logicalPx"] {
        let mut minimums = json!({"hardPx":2,"logicalPx":6});
        minimums
            .as_object_mut()
            .expect("object")
            .remove(missing_key);
        let invalid = json!({
            "defaultState":"default",
            "states":{"default":{
                "environment":{"fontMinimums":minimums}
            }}
        });
        assert!(
            input_values(&invalid, Some("default")).is_err(),
            "{missing_key} must be required"
        );
    }
}

#[test]
fn absent_or_explicit_unknown_environment_stays_unproven() {
    let inputs = json!({
        "defaultState":"default",
        "states":{"default":{
            "environment":{
                "language":null,
                "resources":{"https://cdn.example/security.js":"unknown"}
            }
        }}
    });
    let values = input_values(&inputs, Some("default")).expect("inputs");
    assert_eq!(values.environment.language, None);
    assert_eq!(InputEnvironment::default().language, None);
    assert_eq!(
        InputEnvironment::default().language_source,
        sm::LanguageSource::Unknown
    );
    let root = component(
        "root",
        element(
            "root@0",
            "div",
            vec![text(
                "root@1",
                vec![json!({"kind":"environment","fact":"language"})],
            )],
        ),
        vec![],
    );
    let source = model(vec![root]);
    let expanded = expand_model(
        &source,
        &ExpandOptions {
            component: "root".into(),
            values,
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("unknown expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root element")
    };
    assert!(
        root.children
            .iter()
            .any(|node| matches!(node, sm::Node::Placeholder(_))),
        "unknown language must become a placeholder, not an invented value: {root:#?}"
    );
    assert_eq!(
        expanded
            .model
            .environment
            .as_ref()
            .map(|e| e.language.as_deref()),
        Some(None)
    );
    assert_eq!(
        expanded
            .model
            .environment
            .as_ref()
            .map(|e| e.language_source),
        Some(sm::LanguageSource::State)
    );
    assert_eq!(expanded.report.environment.language, None);
    assert_eq!(
        expanded.report.environment.language_source,
        sm::LanguageSource::State
    );
}

#[test]
fn static_font_media_unknown_refines_by_viewport_but_handler_stays_unknown() {
    let face = |handler| sm::FontFace {
        id: "sheet.css#font-face-0".into(),
        order: None,
        settings: Default::default(),
        family: "Evidence".into(),
        style: None,
        weight: None,
        stretch: None,
        display: None,
        unicode_range: None,
        stylesheet: Some("sheet.css".into()),
        stylesheet_sha256: Some("0".repeat(64)),
        screen_evidence: Some(sm::FontFaceScreenEvidence {
            status: sm::FontFaceScreenApplicability::Unknown,
            media: Some("screen and (min-width: 300px)".into()),
            owner_has_event_handler: Some(handler),
            reason: Some("media query requires the target viewport".into()),
        }),
        sources: vec![sm::FontSource::External {
            url: "https://fonts.example.test/evidence.woff2".into(),
            format: Some("woff2".into()),
            tech: vec![],
            asset: None,
            sha256: None,
            bytes: None,
            retrieved_url: None,
            license: None,
        }],
        origin: sm::Origin::Syntax,
        location: sm::Location {
            file: "sheet.css".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        },
    };
    let viewport = Some(Viewport {
        width: 390.0,
        height: Some(844.0),
        initial_font_size: 16.0,
        color_scheme: None,
        media: MediaEnvironment::default(),
    });
    let mut document = sm::DocumentStyle {
        font_faces: vec![face(false)],
        ..Default::default()
    };
    refine_static_font_screen_evidence(&mut document, viewport);
    assert_eq!(
        document.font_faces[0]
            .screen_evidence
            .as_ref()
            .map(|e| e.status),
        Some(sm::FontFaceScreenApplicability::Applies)
    );

    let mut document = sm::DocumentStyle {
        font_faces: vec![face(true)],
        ..Default::default()
    };
    refine_static_font_screen_evidence(&mut document, viewport);
    assert_eq!(
        document.font_faces[0]
            .screen_evidence
            .as_ref()
            .map(|e| e.status),
        Some(sm::FontFaceScreenApplicability::Unknown)
    );
}

#[test]
fn a_document_with_only_font_palettes_keeps_them() {
    let palette: sm::FontPaletteValues = serde_json::from_value(json!({
        "name": "--brand",
        "family": "Example",
        "basePalette": "1",
        "location": location(),
    }))
    .unwrap();
    let mut source = model(vec![component(
        "root",
        element("element", "div", vec![]),
        vec![],
    )]);
    source.document_style = Some(sm::DocumentStyle {
        font_palette_values: vec![palette.clone()],
        ..Default::default()
    });

    let expanded = expand(&source, Default::default()).unwrap();

    let document = expanded.model.document_style.expect("document style");
    assert_eq!(document.font_palette_values, [palette]);
}

#[test]
fn css_points_in_document_defaults_scale_independently_of_rem_media_bounds() {
    let mut root = font_style(
        15.0,
        Some(sm::Condition {
            min_width: Some(sm::Length {
                value: 310.0,
                unit: sm::LengthUnit::Pt,
            }),
            max_width: None,
            interaction: None,
            color_scheme: None,
            expr: None,
            equals: None,
            highlight: None,
        }),
    );
    root.value = dui_css::value::length("15pt").expect("absolute CSS length");
    root.from.text = "font-size:15pt".into();
    for (width, expected, tag) in [
        (390.0, 13.0, "em"),
        (413.0, 13.0, "em"),
        (414.0, 20.0, "em"),
        (479.0, 20.0, "em"),
        (480.0, 20.0, "strong"),
        (599.0, 20.0, "strong"),
        (600.0, 20.0, "strong"),
    ] {
        let expanded =
            expand_root_font_model(width, vec![font_style(13.0, None), root.clone()], None);
        let document = expanded.model.document_style.as_ref().expect("document");
        let size = document.root_font_size.as_ref().expect("proven root font");
        assert_eq!((size.unit, size.value), (sm::LengthUnit::Px, expected));
        let sm::Node::Element(element) = &root_component(&expanded.model).root else {
            panic!("expected the selected 30rem branch");
        };
        assert_eq!(element.tag, tag, "width {width}");
    }
}

#[test]
fn css_point_bounds_in_literal_viewport_queries_use_the_same_scale() {
    let viewport = Viewport {
        width: 390.0,
        height: Some(844.0),
        initial_font_size: 18.0,
        color_scheme: None,
        media: MediaEnvironment::default(),
    };
    for (query, expected) in [
        ("(min-width: 310pt)", Some(false)),
        ("(max-width: 310pt)", Some(true)),
        ("(height: 633pt)", Some(true)),
        ("(292pt < width <= 292.5pt)", Some(true)),
        ("(292.5pt <= width)", Some(true)),
        ("(height = 633pt)", Some(true)),
        ("(height > 633pt)", Some(false)),
        ("(min-width: 1ch)", None),
        ("(min-width: NaNpt)", None),
    ] {
        assert_eq!(
            crate::media_query::media_query_matches(query, viewport),
            expected,
            "{query}"
        );
    }
}
