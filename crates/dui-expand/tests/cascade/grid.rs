//! Grid placement, areas and tracks in the cascade.

use crate::support::cases::{custom_width_case, expand};
use crate::support::model::{
    class, close_static_document, declaration, element, grid_target, model,
};
use crate::support::rules::{
    custom_rule, generated_source, grid_rule, unbounded_unknown_sheet, var_width_rule,
    with_unknown_sheets,
};
use crate::support::values::{grid_style_value, keyword_auto, number, style_value, target, width};
use dui_core::source_model as sm;
use serde_json::json;

fn grid_span(value: Option<&sm::StyleValue>) -> Option<f64> {
    value.and_then(dui_css::value::numeric_grid_span)
}

#[test]
fn grid_column_and_row_shorthand_spans_reach_the_expanded_model() {
    let both = grid_target("grid-column", "span 2 / span 2");
    assert_eq!(
        number(grid_style_value(&both, sm::StyleProperty::GridColumnSpan)),
        Some(2.0)
    );
    assert_eq!(
        grid_span(grid_style_value(&both, sm::StyleProperty::GridColumnStart)),
        Some(2.0)
    );
    assert_eq!(
        grid_span(grid_style_value(&both, sm::StyleProperty::GridColumnEnd)),
        Some(2.0)
    );

    let row = grid_target("grid-row", "span 3");
    assert_eq!(
        number(grid_style_value(&row, sm::StyleProperty::GridRowSpan)),
        Some(3.0)
    );
    assert_eq!(
        grid_span(grid_style_value(&row, sm::StyleProperty::GridRowStart)),
        Some(3.0)
    );
    assert!(keyword_auto(grid_style_value(
        &row,
        sm::StyleProperty::GridRowEnd
    )));

    let lines = grid_target("grid-column", "1 / -1");
    assert_eq!(
        number(grid_style_value(&lines, sm::StyleProperty::GridColumnStart)),
        Some(1.0)
    );
    assert_eq!(
        number(grid_style_value(&lines, sm::StyleProperty::GridColumnEnd)),
        Some(-1.0)
    );
    assert!(grid_style_value(&lines, sm::StyleProperty::GridColumnSpan).is_none());

    let end_span = grid_target("grid-column", "2 / span 3");
    assert_eq!(
        number(grid_style_value(
            &end_span,
            sm::StyleProperty::GridColumnStart
        )),
        Some(2.0)
    );
    assert_eq!(
        grid_span(grid_style_value(
            &end_span,
            sm::StyleProperty::GridColumnEnd
        )),
        Some(3.0)
    );
    assert_eq!(
        number(grid_style_value(
            &end_span,
            sm::StyleProperty::GridColumnSpan
        )),
        Some(3.0)
    );

    let start_span = grid_target("grid-column", "span 2 / 4");
    assert_eq!(
        grid_span(grid_style_value(
            &start_span,
            sm::StyleProperty::GridColumnStart
        )),
        Some(2.0)
    );
    assert_eq!(
        number(grid_style_value(
            &start_span,
            sm::StyleProperty::GridColumnEnd
        )),
        Some(4.0)
    );
    assert_eq!(
        number(grid_style_value(
            &start_span,
            sm::StyleProperty::GridColumnSpan
        )),
        Some(2.0)
    );
}

fn style_declaration(
    target: &sm::Element,
    property: sm::StyleProperty,
) -> Option<&sm::StyleDeclaration> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == property)
}

fn px_length(declaration: Option<&sm::StyleDeclaration>) -> Option<f64> {
    match declaration.map(|declaration| &declaration.value) {
        Some(sm::StyleValue::Length { value, unit }) if *unit == sm::LengthUnit::Px => Some(*value),
        _ => None,
    }
}

#[test]
fn environment_variables_resolve_in_expanded_lengths() {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            declaration("paddingStart", "padding-inline-start"),
            declaration("paddingEnd", "padding-inline-end"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![grid_rule(
            "r1",
            1,
            "padding",
            "env(safe-area-inset-top, 8px)",
        )],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    for property in [
        sm::StyleProperty::PaddingTop,
        sm::StyleProperty::PaddingBottom,
        sm::StyleProperty::PaddingStart,
        sm::StyleProperty::PaddingEnd,
    ] {
        let declaration = style_declaration(&target, property);
        assert_eq!(px_length(declaration), Some(0.0), "{target:#?}");
        assert_eq!(
            declaration.and_then(|declaration| declaration.provenance),
            Some(sm::StyleDeclarationProvenance::Environment),
            "{target:#?}"
        );
    }

    let logical = grid_target("padding-inline-start", "env(safe-area-inset-left, 8px)");
    assert_eq!(
        px_length(style_declaration(&logical, sm::StyleProperty::PaddingStart)),
        Some(0.0),
        "{logical:#?}"
    );

    let fallback = grid_target("padding-top", "env(project-safe-pad, 8px)");
    assert_eq!(
        px_length(style_declaration(&fallback, sm::StyleProperty::PaddingTop)),
        Some(8.0),
        "{fallback:#?}"
    );

    let calc = grid_target("padding-top", "calc(8px + env(safe-area-inset-top))");
    assert_eq!(
        px_length(style_declaration(&calc, sm::StyleProperty::PaddingTop)),
        Some(8.0),
        "{calc:#?}"
    );

    let invalid = grid_target("padding-top", "env(project-safe-pad)");
    let invalid_declaration = style_declaration(&invalid, sm::StyleProperty::PaddingTop);
    assert!(
        matches!(
            invalid_declaration.map(|declaration| &declaration.value),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "{invalid:#?}"
    );
    assert_eq!(
        invalid_declaration.and_then(|declaration| declaration.provenance),
        None
    );
}

#[test]
fn environment_variables_resolve_through_var_fallbacks_and_values() {
    let (_, fallback_target) = custom_width_case(vec![var_width_rule(
        "r1",
        1,
        "var(--missing, env(safe-area-inset-top, 8px))",
    )]);
    assert!(
        matches!(width(&fallback_target), Some(sm::StyleValue::Length { value, .. }) if *value == 0.0),
        "{fallback_target:#?}"
    );

    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--pad",
        json!({"kind":"unresolved","text":"calc(8px + env(safe-area-inset-top))","reason":"CSS custom property depends on the element cascade environment"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--pad)");
    let (_, target) = custom_width_case(vec![custom, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 8.0),
        "{target:#?}"
    );
}

#[test]
fn grid_area_spans_reach_row_and_column_model_properties() {
    let target = grid_target("grid-area", "span 2 / 1 / 2 / span 3");
    assert_eq!(
        number(grid_style_value(&target, sm::StyleProperty::GridRowSpan)),
        Some(2.0)
    );
    assert_eq!(
        number(grid_style_value(&target, sm::StyleProperty::GridColumnSpan)),
        Some(3.0)
    );
}

#[test]
fn named_grid_lines_expand_to_typed_grid_lines_after_shorthand_expansion() {
    let target = grid_target("grid-column", "main / span 2");
    assert_eq!(
        grid_style_value(&target, sm::StyleProperty::GridColumnStart),
        Some(&sm::StyleValue::GridLine {
            name: "main".into(),
            index: None,
            span: false,
        })
    );
    assert_eq!(
        number(grid_style_value(&target, sm::StyleProperty::GridColumnSpan)),
        Some(2.0)
    );

    let plain_named_end = grid_target("grid-column", "2 / main");
    assert_eq!(
        grid_style_value(&plain_named_end, sm::StyleProperty::GridColumnEnd),
        Some(&sm::StyleValue::GridLine {
            name: "main".into(),
            index: None,
            span: false,
        })
    );
    assert!(grid_style_value(&plain_named_end, sm::StyleProperty::GridColumnSpan).is_none());
}

#[test]
fn auto_fit_projects_only_the_winning_minimum_not_an_unresolved_track_list() {
    use sm::StyleProperty as P;
    let css = "grid-template-columns";
    let auto = "repeat(auto-fit, minmax(12rem, 1fr))";
    for (first, second) in [("50px 1fr", auto), (auto, "50px 1fr")] {
        let root = element(
            "root@0",
            "section",
            "shell",
            vec![element("target@0", "div", "card", vec![], vec![])],
            vec![],
        );
        let source = model(
            root,
            vec![
                grid_rule("r1", 1, css, first),
                grid_rule("r2", 2, css, second),
            ],
            vec![],
        );
        let expanded = expand(&source, Some(800.0));
        let el = target(&expanded.model);
        let columns = grid_style_value(&el, P::GridTemplateColumns);
        let minimum = grid_style_value(&el, P::GridColumnMinimum);
        if second == auto {
            assert!(
                matches!(
                    minimum,
                    Some(sm::StyleValue::Length {
                        value: 12.0,
                        unit: sm::LengthUnit::Rem
                    })
                ),
                "{minimum:?}"
            );
            assert!(columns.is_none(), "{columns:?}");
        } else {
            assert!(
                matches!(columns, Some(sm::StyleValue::Tracks { tracks }) if tracks.len()==2),
                "{columns:?}"
            );
            assert!(minimum.is_none(), "{minimum:?}");
        }
    }
}

#[test]
fn explicit_repeat_minmax_tracks_do_not_produce_an_auto_fit_minimum_projection() {
    let target = grid_target("grid-template-columns", "repeat(3,minmax(0,1fr))");
    let tracks = grid_style_value(&target, sm::StyleProperty::GridTemplateColumns);
    let Some(sm::StyleValue::Tracks { tracks }) = tracks else {
        panic!("explicit repeat(minmax()) tracks must be representable: {target:#?}")
    };
    assert_eq!(tracks.len(), 3, "{tracks:#?}");
    assert!(
        !matches!(
            grid_style_value(&target, sm::StyleProperty::GridColumnMinimum),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "the auto-fit-only gridColumnMinimum projection must not degrade explicit tracks: {target:#?}"
    );
}

#[test]
fn named_grid_areas_and_named_placements_model_valid_matrices_and_reject_invalid_ones() {
    use sm::StyleProperty as P;
    let run = |raw: &str, area: &str, columns: &str, unknown: bool| {
        let child = element("target@0", "article", "card", vec![], vec![]);
        let parent = element("root@0", "section", "shell", vec![child], vec![]);
        let mut rules = vec![grid_rule("a", 1, "grid-area", area)];
        rules[0]["declarations"][0]["from"]["text"] = json!(format!("grid-area: {area};"));
        for (id, order, css, value) in [
            ("d", 2, "display", "grid"),
            ("r", 3, "grid-template-rows", "40px 60px"),
            ("s", 4, "grid-template-columns", columns),
            ("t", 5, "grid-template-areas", raw),
        ] {
            let mut rule = grid_rule(id, order, css, value);
            rule["declarations"][0]["from"]["text"] = json!(format!("{css}: {value};"));
            rule["selector"] = json!(".shell");
            rule["selectorAst"] = json!({"compounds":[class(&["shell"])]});
            rules.push(rule);
        }
        let mut source = model(parent, rules, vec![]);
        source.extractor.name = "dui-lang-html".into();
        if unknown {
            source = with_unknown_sheets(source, unbounded_unknown_sheet());
        }
        expand(&source, Some(800.)).model
    };
    let good = r#""nav body" "nav .""#;
    let expanded = run(good, "nav", "30px 1fr", false);
    let sm::Node::Element(shell) = &expanded.components[0].root else {
        panic!("expected shell element");
    };
    assert_eq!(
        style_value(shell, P::GridTemplateAreas),
        Some(&sm::StyleValue::GridAreas {
            rows: vec![
                vec![Some("nav".into()), Some("body".into())],
                vec![Some("nav".into()), None],
            ],
        })
    );
    assert!(
        !shell
            .unmodeled_style
            .iter()
            .any(|entry| entry.css_property == "grid-template-areas")
    );
    let child = target(&expanded);
    for property in [
        P::GridColumnStart,
        P::GridColumnEnd,
        P::GridRowStart,
        P::GridRowEnd,
    ] {
        assert_eq!(
            style_value(&child, property),
            Some(&sm::StyleValue::GridLine {
                name: "nav".into(),
                index: None,
                span: false,
            }),
            "{property:?}"
        );
    }

    let unknown_expanded = run(good, "nav", "30px 1fr", true);
    let sm::Node::Element(unknown_shell) = &unknown_expanded.components[0].root else {
        panic!("expected shell element");
    };
    assert!(matches!(
        style_value(unknown_shell, P::GridTemplateAreas),
        Some(sm::StyleValue::Unresolved { .. })
    ));
    let unknown_child = target(&unknown_expanded);
    assert!(matches!(
        style_value(&unknown_child, P::GridColumnStart),
        Some(sm::StyleValue::Unresolved { .. })
    ));

    for invalid_template in [r#""nav nav" "nav .""#, r#""nav body" "nav""#] {
        let invalid_expanded = run(invalid_template, "nav", "30px 1fr", false);
        let sm::Node::Element(invalid_shell) = &invalid_expanded.components[0].root else {
            panic!("expected shell element");
        };
        assert!(
            matches!(
                style_value(invalid_shell, P::GridTemplateAreas),
                Some(sm::StyleValue::Unresolved { .. })
            ),
            "{invalid_template}"
        );
    }

    let css = r#"
      .panel {
        display: grid;
        grid-template: ". scrollbar-y" 1fr "scrollbar-x ." auto / 1fr auto;
      }
      .glyph {
        grid-area: scrollbar-y;
      }
    "#;
    let expanded_coreui = expand(&generated_source(css), Some(1440.)).model;
    let sm::Node::Element(panel) = &expanded_coreui.components[0].root else {
        panic!("expected panel element");
    };
    assert_eq!(
        style_value(panel, P::GridTemplateAreas),
        Some(&sm::StyleValue::GridAreas {
            rows: vec![
                vec![None, Some("scrollbar-y".into())],
                vec![Some("scrollbar-x".into()), None],
            ],
        })
    );
    assert!(
        !panel
            .style
            .iter()
            .any(|d| d.property == P::GridColumnMinimum)
    );
    assert!(!panel.unmodeled_style.iter().any(|entry| matches!(
        entry.css_property.as_str(),
        "grid-template" | "grid-template-areas"
    )));
    let scrollbar_y = target(&expanded_coreui);
    for property in [
        P::GridRowStart,
        P::GridColumnStart,
        P::GridRowEnd,
        P::GridColumnEnd,
    ] {
        assert_eq!(
            style_value(&scrollbar_y, property),
            Some(&sm::StyleValue::GridLine {
                name: "scrollbar-y".into(),
                index: None,
                span: false,
            }),
            "{property:?}"
        );
    }
}

#[test]
fn grid_end_longhands_only_supply_a_span_for_span_values() {
    use sm::StyleProperty as P;

    for (css, end, span) in [
        ("grid-column-end", P::GridColumnEnd, P::GridColumnSpan),
        ("grid-row-end", P::GridRowEnd, P::GridRowSpan),
    ] {
        let line = grid_target(css, "3");
        assert_eq!(number(grid_style_value(&line, end)), Some(3.0), "{css}");
        assert!(grid_style_value(&line, span).is_none(), "{css}");
        let relative = grid_target(css, "span 3");
        assert_eq!(
            grid_span(grid_style_value(&relative, end)),
            Some(3.0),
            "{css}"
        );
        assert_eq!(
            number(grid_style_value(&relative, span)),
            Some(3.0),
            "{css}"
        );
    }
}
