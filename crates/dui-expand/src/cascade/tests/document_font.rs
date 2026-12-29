//! A late document-font proof must belong to the selected HTML root.

use super::support::{elem, find_by_id, floor6, model_with_css};
use crate::options::{ExpandOptions, ExpandedModel, InputValues, MediaEnvironment, Viewport};
use dui_core::source_model as sm;

// Keep a measurement from the unchanged single-rule input while testing
// whether a later rewrite can pass publication.
fn measurement(model: &sm::SourceModel) -> super::super::DocumentFont {
    let rule = &model
        .built_css_cascade
        .as_ref()
        .expect("compiled sheet")
        .rules[0];
    let value = &rule.declarations[0].longhands[0].value;
    super::super::DocumentFont::measured(&model.components[0].root, value.clone())
        .expect("measured root size")
}

fn source(css: &str) -> sm::SourceModel {
    model_with_css(
        elem(
            "doc",
            "html",
            vec![],
            vec![elem("child", "body", vec![], vec![])],
        ),
        css,
    )
}

fn run(css: &str, settled: bool, override_px: Option<f64>) -> ExpandedModel {
    expand(&source(css), settled, override_px, 390.0)
}

fn expand(
    source: &sm::SourceModel,
    settled: bool,
    override_px: Option<f64>,
    width: f64,
) -> ExpandedModel {
    crate::expand_model(source, &options(settled, override_px, width))
        .expect("expand the selected document")
}

fn options(settled: bool, override_px: Option<f64>, width: f64) -> ExpandOptions {
    let mut values = InputValues::default();
    values.environment.font_minimums = floor6();
    ExpandOptions {
        component: "root".into(),
        values,
        viewport: Some(Viewport {
            width,
            height: Some(844.0),
            initial_font_size: 16.0,
            color_scheme: None,
            media: MediaEnvironment::default(),
        }),
        root_font_size: override_px,
        settled_execution: settled,
        proven_container_inline_sizes: Default::default(),
    }
}

#[test]
fn layout_feedback_before_observer_delivery_cannot_prove_the_settled_size() {
    let model = source("html { font-size: 19px }");
    let options = options(true, None, 390.0);
    let feedback = crate::expand_for_layout_feedback(&model, &options).expect("feedback");
    assert_eq!(basis(&feedback), None);
    let settled = crate::expand_model(&model, &options).expect("settled");
    assert_eq!(basis(&settled), Some(19.0));
}

fn basis(result: &ExpandedModel) -> Option<f64> {
    let length = result
        .model
        .document_style
        .as_ref()?
        .root_font_size
        .as_ref()?;
    assert_eq!(length.unit, sm::LengthUnit::Px);
    Some(length.value)
}

#[test]
fn the_executed_html_winner_can_supply_the_missing_document_size() {
    for px in [16.0, 19.0] {
        let css = format!("html {{ font-size: {px}px }} body {{ font-size: 1rem }}");
        let expanded = run(&css, true, None);
        assert_eq!(basis(&expanded), Some(px));
        let child = find_by_id(&expanded.model.components[0].root, "child");
        let size = child
            .style
            .iter()
            .find(|d| d.property == sm::StyleProperty::FontSize)
            .expect("child size");
        assert_eq!(
            size.font_size_evidence.expect("rem evidence").specified_px,
            px
        );
        assert!(
            expanded
                .report
                .notes
                .iter()
                .any(|n| n.contains("executed html"))
        );
        assert_eq!(basis(&run(&css, false, None)), None);
        assert_eq!(basis(&run(&css, true, Some(22.0))), Some(22.0));
    }
}

#[test]
fn font_minimums_do_not_change_the_specified_rem_basis() {
    let result = run(
        "html { font-size: 25% } body { font-size: 1rem }",
        true,
        None,
    );
    let root = &result.model.components[0].root;
    for (name, computed) in [("doc", 6.0), ("child", 4.0)] {
        let node = find_by_id(root, name);
        let font = node
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::FontSize)
            .and_then(|declaration| declaration.font_size_evidence)
            .expect("font size");
        assert_eq!((font.specified_px, font.computed_px), (4.0, computed));
    }
    assert_eq!(basis(&result), Some(4.0));
}

#[test]
fn an_initial_child_or_unresolved_value_cannot_prove_the_root() {
    for css in [
        "body { font-size: 19px }",
        "html { font-size: initial }",
        "html { font-size: inherit }",
        "html { font-size: unset }",
        "html { font-size: revert }",
        "html { font-size: 19px; font-size: var(--unavailable) }",
        "html { font-size: 0 }",
    ] {
        assert_eq!(basis(&run(css, true, None)), None, "{css}");
    }
}

// Keep the final numeric value intact while removing just one link in the proof.
#[test]
fn a_number_alone_cannot_be_published_from_a_different_or_ambiguous_source() {
    let expanded = run("html { font-size: 19px }", true, None);
    let model = &expanded.model;
    let report = &expanded.report.built_css_cascade;
    let root = find_by_id(&model.components[0].root, "doc");
    let index = report
        .rows
        .iter()
        .position(|row| row.node_id == root.id && row.property == sm::StyleProperty::FontSize)
        .expect("root decision");
    let font = measurement(model);
    let prove = |model: &sm::SourceModel, report: &super::super::BuiltCssCascadeReport| {
        font.verified_size(model, report)
    };
    assert_eq!(prove(model, report), Some(19.0));
    let mut other = report.clone();
    other.rows[index].node_id = find_by_id(&model.components[0].root, "child").id.clone();
    assert_eq!(prove(model, &other), None);
    let mut ambiguous = report.clone();
    ambiguous.rows.push(ambiguous.rows[index].clone());
    assert_eq!(prove(model, &ambiguous), None);
    let mut incomplete = report.clone();
    incomplete.unknown_sheet_count = Some(1);
    assert_eq!(prove(model, &incomplete), None);
    let mut synthetic = report.clone();
    synthetic.rows[index].rule_id = Some("keyframes:missing".into());
    assert_eq!(prove(model, &synthetic), None);
    let mut mismatched = model.clone();
    let cascade = mismatched.built_css_cascade.as_mut().expect("built rules");
    cascade.rules[0].declarations[0].from.location.line += 1;
    assert_eq!(prove(&mismatched, report), None);
    let mut conflict = model.clone();
    let cascade = conflict.built_css_cascade.as_mut().expect("built rules");
    cascade.rules[0].declarations[0].longhands[0].value = sm::StyleValue::Length {
        value: 17.0,
        unit: sm::LengthUnit::Px,
    };
    assert_eq!(prove(&conflict, report), None);
}

#[test]
fn root_winners_remain_specific_to_the_selected_viewport() {
    let model =
        source("html { font-size: 1.25rem } @media(min-width: 600px) { html { font-size: 27px } }");
    assert_eq!(basis(&expand(&model, true, None, 390.0)), Some(20.0));
    assert_eq!(basis(&expand(&model, true, None, 1440.0)), Some(27.0));
}

#[test]
fn substituted_lengths_use_the_document_basis_and_keep_media_bounds_independent() {
    let model = source(
        "html { font-size: 19px } body { --step: 0.25rem }
         @media (min-width: 20em) { body { padding-inline: calc(var(--step) * 4) } }",
    );
    for (override_px, expected) in [(Some(22.0), 22.0), (None, 19.0)] {
        let result = expand(&model, true, override_px, 390.0);
        assert_eq!(basis(&result), Some(expected));
        let body = find_by_id(&result.model.components[0].root, "child");
        for side in [
            sm::StyleProperty::PaddingStart,
            sm::StyleProperty::PaddingEnd,
        ] {
            let length = body
                .style
                .iter()
                .find(|s| s.property == side)
                .map(|s| &s.value);
            let expected = if override_px.is_some() {
                sm::StyleValue::Length {
                    value: expected,
                    unit: sm::LengthUnit::Px,
                }
            } else {
                // The root wins after substitution. Keep the typed unit
                // until the consumer can read the final document size.
                sm::StyleValue::Length {
                    value: 1.0,
                    unit: sm::LengthUnit::Rem,
                }
            };
            assert_eq!(length, Some(&expected), "{side:?} with {override_px:?}");
        }
    }
}

#[test]
fn substituted_mixed_lengths_match_an_earlier_proof_on_each_expansion() {
    let model = source(
        "html { font-size: 19px } body { --step: 1rem;
         backdrop-filter: blur(calc(var(--step) + 2px));
         padding-inline: calc(var(--step) + 2px) }",
    );
    for (override_px, expected) in [
        (Some(19.0), 21.0),
        (None, 21.0),
        (Some(22.0), 24.0),
        (None, 21.0),
    ] {
        let result = expand(&model, true, override_px, 390.0);
        let body = find_by_id(&result.model.components[0].root, "child");
        for property in [
            sm::StyleProperty::BackdropBlur,
            sm::StyleProperty::PaddingStart,
            sm::StyleProperty::PaddingEnd,
        ] {
            let length = body
                .style
                .iter()
                .find(|s| s.property == property)
                .map(|s| &s.value);
            assert_eq!(
                length,
                Some(&sm::StyleValue::Length {
                    value: expected,
                    unit: sm::LengthUnit::Px
                }),
                "{property:?} with {override_px:?}"
            );
        }
    }
}

#[test]
fn svg_strokes_use_the_selected_document_size_for_mixed_math() {
    for px in [16.0, 19.0] {
        let css = format!(
            "html {{ font-size: {px}px }} body {{
            stroke-width: calc(2px + 1rem);
            stroke-dashoffset: calc(2px - 1rem)
        }}"
        );
        let result = run(&css, true, None);
        let body = find_by_id(&result.model.components[0].root, "child");
        for (property, value) in [
            (sm::StyleProperty::StrokeWidth, 2.0 + px),
            (sm::StyleProperty::StrokeDashOffset, 2.0 - px),
        ] {
            let length = body
                .style
                .iter()
                .find(|s| s.property == property)
                .map(|s| &s.value);
            assert_eq!(
                length,
                Some(&sm::StyleValue::Length {
                    value,
                    unit: sm::LengthUnit::Px
                }),
                "{property:?} with {px}px root"
            );
        }
    }
    let result = run(
        "html {font-size: 16px} body {stroke-width: calc(1rem - 20px)}",
        true,
        None,
    );
    let body = find_by_id(&result.model.components[0].root, "child");
    assert!(
        body.style
            .iter()
            .any(|style| style.property == sm::StyleProperty::StrokeWidth
                && style.value
                    == sm::StyleValue::Length {
                        value: 0.0,
                        unit: sm::LengthUnit::Px
                    })
    );
}

#[test]
fn media_bounds_use_the_initial_font_even_when_the_document_basis_is_known() {
    for unit in ["em", "rem"] {
        let mut model = source(&format!(
            "html {{ font-size: 1rem }} @media (min-width: 20{unit}) {{ html {{ font-size: 27px }} }}"
        ));
        let declaration = super::support::style_decl(
            "fontSize",
            serde_json::json!({"kind":"length", "unit":"px", "value":21}),
            "font-size: 21px",
        );
        model.document_style = Some(sm::DocumentStyle {
            root: Some(sm::DocumentElementStyle {
                style: vec![serde_json::from_value(declaration).expect("document root")],
            }),
            ..Default::default()
        });
        for override_px in [Some(22.0), None] {
            for (initial, width, expected) in [
                (16.0, 390.0, 27.0),
                (16.0, 319.0, 16.0),
                (18.0, 359.0, 18.0),
                (18.0, 360.0, 27.0),
            ] {
                let mut opts = options(true, override_px, width);
                opts.viewport.as_mut().expect("viewport").initial_font_size = initial;
                let result = crate::expand_model(&model, &opts).expect("expand");
                assert_eq!(basis(&result), Some(override_px.unwrap_or(21.0)));
                let root = find_by_id(&result.model.components[0].root, "doc");
                let size = root
                    .style
                    .iter()
                    .find(|s| s.property == sm::StyleProperty::FontSize)
                    .and_then(|s| s.font_size_evidence)
                    .expect("root font");
                assert_eq!(
                    size.specified_px, expected,
                    "{unit}, {width}px, {override_px:?}"
                );
            }
        }
    }
}

#[test]
fn a_valid_earlier_document_size_and_the_explicit_override_take_priority() {
    let mut model = source("html { font-size: 19px }");
    let declaration = super::support::style_decl(
        "fontSize",
        serde_json::json!({"kind":"length", "unit":"px", "value":18}),
        "font-size: 18px",
    );
    model.document_style = Some(sm::DocumentStyle {
        root: Some(sm::DocumentElementStyle {
            style: vec![serde_json::from_value(declaration).expect("document style")],
        }),
        ..Default::default()
    });
    let result = expand(&model, true, None, 390.0);
    assert_eq!(basis(&result), Some(18.0));
    assert!(
        result
            .report
            .notes
            .iter()
            .any(|note| note.contains("documentStyle.root: 18px"))
    );
    assert_eq!(basis(&expand(&model, true, Some(22.0), 390.0)), Some(22.0));
}

#[test]
fn no_mismatched_or_incomplete_declaration_can_supply_the_size() {
    let result = run("html { font-size: 19px }", true, None);
    let font = measurement(&result.model);
    let prove =
        |model: &sm::SourceModel| font.verified_size(model, &result.report.built_css_cascade);
    for adjust in [
        (|style: &mut sm::StyleDeclaration| style.from.syntax = sm::StyleSyntax::UserAgent)
            as fn(&mut sm::StyleDeclaration),
        |style| style.provenance = Some(sm::StyleDeclarationProvenance::Inherited),
        |style| style.font_size_evidence = None,
        |style| {
            style
                .font_size_evidence
                .as_mut()
                .expect("font")
                .specified_px = 17.0
        },
        |style| {
            style
                .font_size_evidence
                .as_mut()
                .expect("font")
                .specified_px = 20.0
        },
        |style| style.font_size_evidence.as_mut().expect("font").computed_px = f64::NAN,
    ] {
        let mut changed = result.model.clone();
        let sm::Node::Element(root) = &mut changed.components[0].root else {
            panic!("expected the document element")
        };
        let style = root
            .style
            .iter_mut()
            .find(|s| s.property == sm::StyleProperty::FontSize)
            .expect("root declaration");
        adjust(style);
        assert_eq!(prove(&changed), None);
    }
}

#[test]
fn conditional_and_competing_declarations_require_a_final_winner() {
    assert_eq!(
        basis(&run(
            "html { font-size: 17px } html { font-size: 21px }",
            true,
            None
        )),
        Some(21.0)
    );
    let result = run("html { font-size: 19px }", true, None);
    let font = measurement(&result.model);
    let mut model = result.model;
    let sm::Node::Element(root) = &mut model.components[0].root else {
        panic!("expected the document element")
    };
    let mut other = root
        .style
        .iter()
        .find(|s| s.property == sm::StyleProperty::FontSize)
        .expect("root size")
        .clone();
    other.when = Some(
        serde_json::from_value(serde_json::json!({"minWidth":{"unit":"px","value":800}}))
            .expect("condition"),
    );
    root.style.push(other);
    assert_eq!(
        font.verified_size(&model, &result.report.built_css_cascade),
        None
    );
}

#[test]
fn resolved_keywords_and_calculations_use_the_cascade_size() {
    for (value, expected) in [("3px", 3.0), ("medium", 16.0), ("calc(1rem + 3px)", 19.0)] {
        let result = run(&format!("html {{ font-size: {value} }}"), true, None);
        assert_eq!(basis(&result), Some(expected), "{value}");
    }
}

#[test]
fn an_old_expansion_does_not_prove_the_current_root_size() {
    let mut model = source("body { font-size: 20px }");
    model.document_style = Some(sm::DocumentStyle {
        root_font_size: Some(sm::Length {
            value: 31.0,
            unit: sm::LengthUnit::Px,
        }),
        ..Default::default()
    });
    let result = expand(&model, true, None, 390.0);
    assert_eq!(basis(&result), None);
    assert!(result.model.document_style.is_none());
    assert!(
        result
            .report
            .notes
            .iter()
            .any(|note| note.contains("root font size is unproven"))
    );

    let document = model.document_style.as_mut().expect("previous expansion");
    document.color_scheme = Some(sm::ColorScheme::Dark);
    let result = expand(&model, true, None, 390.0);
    assert_eq!(basis(&result), None);
    assert_eq!(
        result
            .model
            .document_style
            .and_then(|style| style.color_scheme),
        Some(sm::ColorScheme::Dark)
    );
}

#[test]
fn a_relative_root_without_a_viewport_cannot_read_an_old_expansion() {
    let mut model = source("html { font-size: 1.25rem }");
    model.document_style = Some(sm::DocumentStyle {
        root_font_size: Some(sm::Length {
            value: 31.0,
            unit: sm::LengthUnit::Px,
        }),
        ..Default::default()
    });
    let mut opts = options(true, None, 390.0);
    opts.viewport = None;
    let result = crate::expand_model(&model, &opts).expect("expand without viewport");
    assert_eq!(basis(&result), Some(20.0));
}

#[test]
fn the_final_viewport_pass_uses_the_published_size_for_document_spacing() {
    let mut model = source("html { font-size: 19px }");
    let declaration = super::support::style_decl(
        "paddingStart",
        serde_json::json!({"kind":"unresolved","text":"calc(1rem + 1vw)","reason":"needs viewport"}),
        "padding-left: calc(1rem + 1vw)",
    );
    let font = super::support::style_decl(
        "fontSize",
        serde_json::json!({"kind":"unresolved","text":"calc(1rem + 1vw)","reason":"needs viewport"}),
        "font-size: calc(1rem + 1vw)",
    );
    model.document_style = Some(sm::DocumentStyle {
        root: Some(sm::DocumentElementStyle {
            style: vec![serde_json::from_value(font).expect("definition-local calculation")],
        }),
        body: Some(sm::DocumentElementStyle {
            style: vec![serde_json::from_value(declaration).expect("unresolved document spacing")],
        }),
        ..Default::default()
    });
    for (width, override_px, expected, original) in [
        (390.0, None, 22.9, 19.9),
        (1440.0, None, 33.4, 30.4),
        (390.0, Some(22.0), 25.9, 19.9),
        (1440.0, Some(22.0), 36.4, 30.4),
    ] {
        let result = expand(&model, true, override_px, width);
        assert_eq!(basis(&result), Some(override_px.unwrap_or(19.0)));
        let document = result.model.document_style.expect("document");
        let body = document.body.expect("body");
        assert_eq!(
            document.root.expect("document root").style[0].value,
            sm::StyleValue::Length {
                value: original,
                unit: sm::LengthUnit::Px
            }
        );
        assert_eq!(
            body.style[0].value,
            sm::StyleValue::Length {
                value: expected,
                unit: sm::LengthUnit::Px
            }
        );
    }
}

#[test]
fn an_earlier_basis_must_not_shape_the_root_declaration_itself() {
    let model = source("html { font-size: 1.25rem }");
    for (initial, expected) in [(16.0, 20.0), (18.0, 22.5)] {
        let mut opts = options(true, Some(22.0), 390.0);
        opts.viewport.as_mut().expect("viewport").initial_font_size = initial;
        let result = crate::expand_model(&model, &opts).expect("override");
        assert_eq!(basis(&result), Some(22.0));
        let html = find_by_id(&result.model.components[0].root, "doc");
        let size = html
            .style
            .iter()
            .find(|style| style.property == sm::StyleProperty::FontSize)
            .and_then(|style| style.font_size_evidence)
            .expect("computed root size");
        assert_eq!(size.specified_px, expected);
    }
}

#[test]
fn earlier_rem_bases_remain_consistent_in_descendant_calculations() {
    let mut model = source("html { font-size: 1.25rem } body { font-size: 1rem }");
    let declaration = super::support::style_decl(
        "fontSize",
        serde_json::json!({"kind":"length", "unit":"px", "value":18}),
        "font-size: 18px",
    );
    model.document_style = Some(sm::DocumentStyle {
        root: Some(sm::DocumentElementStyle {
            style: vec![serde_json::from_value(declaration).expect("earlier proof")],
        }),
        ..Default::default()
    });
    for (override_px, expected) in [(Some(22.0), 22.0), (Some(16.0), 16.0), (None, 18.0)] {
        for with_viewport in [true, false] {
            let mut opts = options(true, override_px, 390.0);
            if !with_viewport {
                opts.viewport = None;
            }
            let result = crate::expand_model(&model, &opts).expect("expand");
            assert_eq!(basis(&result), Some(expected));
            for (id, size) in [("doc", 20.0), ("child", expected)] {
                let element = find_by_id(&result.model.components[0].root, id);
                let evidence = element
                    .style
                    .iter()
                    .find(|s| s.property == sm::StyleProperty::FontSize)
                    .and_then(|s| s.font_size_evidence)
                    .expect("computed size");
                assert_eq!(
                    evidence.specified_px, size,
                    "{id} override {override_px:?} viewport {with_viewport}"
                );
            }
        }
    }
}

#[test]
fn changed_relative_metrics_cannot_replace_the_size_computed_during_inheritance() {
    let result = run("html { font-size: 25% }", true, None);
    let font = measurement(&result.model);
    let mut model = result.model;
    let sm::Node::Element(html) = &mut model.components[0].root else {
        panic!("expected html")
    };
    let style = html
        .style
        .iter_mut()
        .find(|s| s.property == sm::StyleProperty::FontSize)
        .expect("root declaration");
    style
        .font_size_evidence
        .as_mut()
        .expect("computed size")
        .specified_px = 5.0;
    assert_eq!(
        font.verified_size(&model, &result.report.built_css_cascade),
        None
    );
}

#[test]
fn a_rewritten_keyword_or_calculation_must_match_the_measured_result() {
    for value in ["medium", "calc(1rem + 3px)"] {
        let result = run(&format!("html {{ font-size: {value} }}"), true, None);
        let font = measurement(&result.model);
        let report = &result.report.built_css_cascade;
        assert_eq!(font.verified_size(&result.model, report), basis(&result));
        let mut model = result.model;
        let sm::Node::Element(html) = &mut model.components[0].root else {
            panic!("expected html")
        };
        let style = html
            .style
            .iter_mut()
            .find(|s| s.property == sm::StyleProperty::FontSize)
            .expect("computed font");
        style.value = sm::StyleValue::Length {
            value: 29.0,
            unit: sm::LengthUnit::Px,
        };
        let evidence = style.font_size_evidence.as_mut().expect("computed size");
        evidence.specified_px = 29.0;
        evidence.computed_px = 29.0;
        assert_eq!(font.verified_size(&model, report), None);
    }
}

#[test]
fn a_moving_document_font_is_not_a_settled_measurement() {
    let result = run(
        "@keyframes grow { from { font-size: 17px } to { font-size: 25px } }
        html { font-size: 19px; animation: grow 1s linear infinite }",
        true,
        None,
    );
    assert_eq!(basis(&result), None);
}
