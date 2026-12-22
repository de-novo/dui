//! Grid shorthands.

use super::support::source;
use crate::cascade::shorthand::expand::expand_declaration;
use dui_core::source_model as m;

#[test]
fn grid_area_expands_numeric_line_longhands() {
    let declaration =
        expand_declaration("grid-area", "1/1/-1", false, source("grid-area: 1/1/-1;"));
    let value = |property: &str| {
        &declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .expect(property)
            .value
    };
    assert_eq!(
        value("grid-row-start"),
        &m::StyleValue::Number { value: 1. }
    );
    assert_eq!(value("grid-row-end"), &m::StyleValue::Number { value: -1. });
    assert_eq!(
        value("grid-column-end"),
        &m::StyleValue::Keyword {
            value: "auto".into()
        }
    );
}

#[test]
fn grid_column_and_row_shorthands_expand_numeric_spans_and_lines() {
    fn value<'a>(declaration: &'a m::BuiltCssDeclaration, property: &str) -> &'a m::StyleValue {
        &declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .expect(property)
            .value
    }
    let both = expand_declaration(
        "grid-column",
        "span 2 / span 2",
        false,
        source("grid-column: span 2 / span 2;"),
    );
    assert_eq!(
        crate::value::numeric_grid_span(value(&both, "grid-column-start")),
        Some(2.0)
    );
    assert_eq!(
        crate::value::numeric_grid_span(value(&both, "grid-column-end")),
        Some(2.0)
    );

    let single = expand_declaration("grid-row", "span 3", false, source("grid-row: span 3;"));
    assert_eq!(
        crate::value::numeric_grid_span(value(&single, "grid-row-start")),
        Some(3.0)
    );
    assert_eq!(
        value(&single, "grid-row-end"),
        &m::StyleValue::Keyword {
            value: "auto".into()
        }
    );

    let lines = expand_declaration(
        "grid-column",
        "1 / -1",
        false,
        source("grid-column: 1 / -1;"),
    );
    assert_eq!(
        value(&lines, "grid-column-start"),
        &m::StyleValue::Number { value: 1.0 }
    );
    assert_eq!(
        value(&lines, "grid-column-end"),
        &m::StyleValue::Number { value: -1.0 }
    );

    let end_span = expand_declaration(
        "grid-column",
        "2 / span 3",
        false,
        source("grid-column: 2 / span 3;"),
    );
    assert_eq!(
        value(&end_span, "grid-column-start"),
        &m::StyleValue::Number { value: 2.0 }
    );
    assert_eq!(
        crate::value::numeric_grid_span(value(&end_span, "grid-column-end")),
        Some(3.0)
    );

    let start_span = expand_declaration(
        "grid-column",
        "span 2 / 4",
        false,
        source("grid-column: span 2 / 4;"),
    );
    assert_eq!(
        crate::value::numeric_grid_span(value(&start_span, "grid-column-start")),
        Some(2.0)
    );
    assert_eq!(
        value(&start_span, "grid-column-end"),
        &m::StyleValue::Number { value: 4.0 }
    );
}

#[test]
fn grid_area_and_named_lines_expand_to_typed_grid_lines() {
    let declaration = expand_declaration(
        "grid-area",
        "span 2 / 1 / 2 / span 3",
        false,
        source("grid-area: span 2 / 1 / 2 / span 3;"),
    );
    fn value<'a>(declaration: &'a m::BuiltCssDeclaration, property: &str) -> &'a m::StyleValue {
        &declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .expect(property)
            .value
    }
    assert_eq!(
        crate::value::numeric_grid_span(value(&declaration, "grid-row-start")),
        Some(2.0)
    );
    assert_eq!(
        crate::value::numeric_grid_span(value(&declaration, "grid-column-end")),
        Some(3.0)
    );

    let area_name = expand_declaration("grid-area", "main", false, source("grid-area: main;"));
    for property in [
        "grid-row-start",
        "grid-column-start",
        "grid-row-end",
        "grid-column-end",
    ] {
        assert_eq!(
            value(&area_name, property),
            &m::StyleValue::GridLine {
                name: "main".into(),
                index: None,
                span: false,
            }
        );
    }

    let named = expand_declaration(
        "grid-column",
        "main / span 2",
        false,
        source("grid-column: main / span 2;"),
    );
    assert_eq!(
        value(&named, "grid-column-start"),
        &m::StyleValue::GridLine {
            name: "main".into(),
            index: None,
            span: false,
        }
    );
    assert_eq!(
        crate::value::numeric_grid_span(value(&named, "grid-column-end")),
        Some(2.0)
    );

    let indexed = expand_declaration(
        "grid-row",
        "2 header / span 3 footer",
        false,
        source("grid-row: 2 header / span 3 footer;"),
    );
    assert_eq!(
        value(&indexed, "grid-row-start"),
        &m::StyleValue::GridLine {
            name: "header".into(),
            index: Some(2),
            span: false,
        }
    );
    assert_eq!(
        value(&indexed, "grid-row-end"),
        &m::StyleValue::GridLine {
            name: "footer".into(),
            index: Some(3),
            span: true,
        }
    );

    let bad_span = expand_declaration(
        "grid-column",
        "2 span main",
        false,
        source("grid-column: 2 span main;"),
    );
    assert!(matches!(
        value(&bad_span, "grid-column-start"),
        m::StyleValue::Unresolved { .. }
    ));
}

#[test]
fn grid_template_and_grid_shorthands_decompose_areas_and_reject_invalid_matrices() {
    fn value<'a>(declaration: &'a m::BuiltCssDeclaration, property: &str) -> &'a m::StyleValue {
        &declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .expect(property)
            .value
    }

    let coreui = expand_declaration(
        "grid-template",
        r#"". scrollbar-y" 1fr "scrollbar-x ." auto / 1fr auto"#,
        false,
        source(r#"grid-template: ". scrollbar-y" 1fr "scrollbar-x ." auto / 1fr auto;"#),
    );
    assert_eq!(
        value(&coreui, "grid-template-areas"),
        &m::StyleValue::GridAreas {
            rows: vec![
                vec![None, Some("scrollbar-y".into())],
                vec![Some("scrollbar-x".into()), None],
            ],
        }
    );
    assert_eq!(
        value(&coreui, "grid-template-rows"),
        &m::StyleValue::Tracks {
            tracks: vec![
                m::GridTrack::Fraction(m::FractionTrack { fr: 1.0 }),
                m::GridTrack::Keyword(m::GridTrackKeyword::Auto),
            ],
        }
    );
    assert_eq!(
        value(&coreui, "grid-template-columns"),
        &m::StyleValue::Tracks {
            tracks: vec![
                m::GridTrack::Fraction(m::FractionTrack { fr: 1.0 }),
                m::GridTrack::Keyword(m::GridTrackKeyword::Auto),
            ],
        }
    );

    let grid_areas_shorthand = expand_declaration(
        "grid",
        r#""rail banner" 30px "rail content" / 40px 1fr"#,
        false,
        source(r#"grid: "rail banner" 30px "rail content" / 40px 1fr;"#),
    );
    assert_eq!(
        value(&grid_areas_shorthand, "grid-template-areas"),
        &m::StyleValue::GridAreas {
            rows: vec![
                vec![Some("rail".into()), Some("banner".into())],
                vec![Some("rail".into()), Some("content".into())],
            ],
        }
    );
    assert_eq!(
        value(&grid_areas_shorthand, "grid-template-rows"),
        &m::StyleValue::Tracks {
            tracks: vec![
                m::GridTrack::Length(
                    m::Length {
                        value: 30.0,
                        unit: m::LengthUnit::Px,
                    }
                    .into()
                ),
                m::GridTrack::Keyword(m::GridTrackKeyword::Auto),
            ],
        }
    );
    assert_eq!(
        value(&grid_areas_shorthand, "grid-auto-flow"),
        &m::StyleValue::Keyword {
            value: "row".into()
        }
    );

    let non_rect = expand_declaration(
        "grid-template",
        r#""a a" 1fr "a ." 1fr / 1fr 1fr"#,
        false,
        source(r#"grid-template: "a a" 1fr "a ." 1fr / 1fr 1fr;"#),
    );
    for property in [
        "grid-template-columns",
        "grid-template-rows",
        "grid-template-areas",
    ] {
        assert!(matches!(
            value(&non_rect, property),
            m::StyleValue::Unresolved { reason, .. } if reason.contains("Non-rectangular")
        ));
    }

    let ragged = expand_declaration(
        "grid-template-areas",
        r#""a b" "c""#,
        false,
        source(r#"grid-template-areas: "a b" "c";"#),
    );
    assert!(matches!(
        value(&ragged, "grid-template-areas"),
        m::StyleValue::Unresolved { reason, .. } if reason.contains("Mismatched column count")
    ));

    let bracketed = expand_declaration(
        "grid-template",
        r#"[top] "a b" 1fr / 1fr 1fr"#,
        false,
        source(r#"grid-template: [top] "a b" 1fr / 1fr 1fr;"#),
    );
    assert!(matches!(
        value(&bracketed, "grid-template-areas"),
        m::StyleValue::Unresolved { reason, .. } if reason.contains("bracketed")
    ));
}
