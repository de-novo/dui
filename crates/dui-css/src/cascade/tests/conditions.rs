//! Media and container conditions.

use super::support::source;
use crate::cascade::container::condition::container_condition;
use crate::cascade::container::names::container_shorthand_parts;
use crate::cascade::media::media_condition;
use crate::cascade::shorthand::expand::expand_declaration;
use crate::cascade::stylesheet::parse_file;
use crate::cascade::typed_value::typed_value;
use dui_core::source_model as m;

#[test]
fn container_shorthand_keywords_are_ascii_insensitive() {
    let declaration = expand_declaration(
        "container",
        "Panel / INLINE-SIZE",
        false,
        source("container: Panel / INLINE-SIZE;"),
    );
    let value = |property: &str| {
        declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .map(|longhand| &longhand.value)
    };
    assert_eq!(
        value("container-name"),
        Some(&m::StyleValue::Keyword {
            value: "Panel".into()
        })
    );
    assert_eq!(
        value("container-type"),
        Some(&m::StyleValue::Keyword {
            value: "inline-size".into()
        })
    );

    for invalid_name in ["AND", "Not", "oR", "-1panel", "1panel", "\\6e one"] {
        let invalid = expand_declaration(
            "container",
            &format!("{invalid_name} / inline-size"),
            false,
            source(&format!("container: {invalid_name} / inline-size;")),
        );
        assert!(
            invalid.longhands.iter().all(|longhand| {
                !matches!(
                    &longhand.value,
                    m::StyleValue::Keyword { value }
                        if value == "inline-size" || value.eq_ignore_ascii_case(invalid_name)
                )
            }),
            "invalid container name {invalid_name} must invalidate the shorthand: {invalid:#?}"
        );
    }

    let escaped = expand_declaration(
        "container",
        "\\50 anel sidebar / inline-size",
        false,
        source("container: \\50 anel sidebar / inline-size;"),
    );
    assert_eq!(
        escaped
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == "container-name")
            .map(|longhand| &longhand.value),
        Some(&m::StyleValue::Keyword {
            value: "Panel sidebar".into()
        }),
        "the escape terminator is part of the first name, not a name separator: {escaped:#?}"
    );
}

#[test]
fn container_shorthand_parts_decode_names_type_and_none() {
    assert_eq!(
        container_shorthand_parts("Panel sidebar / INLINE-SIZE"),
        Some((vec!["Panel".into(), "sidebar".into()], "inline-size".into()))
    );
    assert_eq!(
        container_shorthand_parts("none / size"),
        Some((Vec::new(), "size".into()))
    );
    assert_eq!(
        container_shorthand_parts("panel"),
        Some((vec!["panel".into()], "normal".into()))
    );
    for invalid in [
        "",
        "panel / layout",
        "panel / inline-size / size",
        "and / inline-size",
    ] {
        assert_eq!(container_shorthand_parts(invalid), None, "{invalid}");
    }
}

#[test]
fn container_shorthand_css_wide_keywords_expand_to_both_longhands() {
    for keyword in ["initial", "inherit", "unset", "revert", "revert-layer"] {
        let declaration = expand_declaration(
            "container",
            keyword,
            false,
            source(&format!("container: {keyword};")),
        );
        for property in ["container-name", "container-type"] {
            assert_eq!(
                declaration
                    .longhands
                    .iter()
                    .find(|longhand| longhand.css_property == property)
                    .map(|longhand| &longhand.value),
                Some(&m::StyleValue::Keyword {
                    value: keyword.into()
                }),
                "{property} in container:{keyword}: {declaration:#?}"
            );
        }
    }
    for invalid in ["default / inline-size", "inherit / inline-size"] {
        let declaration = expand_declaration(
            "container",
            invalid,
            false,
            source(&format!("container: {invalid};")),
        );
        assert!(
            declaration
                .longhands
                .iter()
                .all(|longhand| { matches!(&longhand.value, m::StyleValue::Unresolved { .. }) }),
            "{invalid}: {declaration:#?}"
        );
    }
}

#[test]
fn container_type_longhand_keywords_are_ascii_insensitive() {
    for raw in ["INLINE-SIZE", "Size", "NORMAL", "INHERIT"] {
        assert_eq!(
            typed_value("container-type", raw),
            m::StyleValue::Keyword {
                value: raw.to_ascii_lowercase()
            }
        );
    }
    assert!(matches!(
        typed_value("container-type", "inline-size size"),
        m::StyleValue::Unresolved { .. }
    ));
}

#[test]
fn container_name_longhand_keeps_custom_names_case_and_normalizes_keywords() {
    for (raw, expected) in [
        ("Panel", "Panel"),
        ("Panel sidebar", "Panel sidebar"),
        ("\\50 anel sidebar", "Panel sidebar"),
        ("NONE", "none"),
        ("INHERIT", "inherit"),
    ] {
        assert_eq!(
            typed_value("container-name", raw),
            m::StyleValue::Keyword {
                value: expected.into()
            }
        );
    }
    for invalid in ["1panel", "AND", "\\6e one"] {
        assert!(
            matches!(
                typed_value("container-name", invalid),
                m::StyleValue::Unresolved { .. }
            ),
            "{invalid}"
        );
    }
}

#[test]
fn contrast_media_requires_known_consistent_keywords() {
    let active = media_condition("(PREFERS-CONTRAST: MORE) and (prefers-contrast:more)");
    assert_eq!(active.prefers_contrast, Some(m::MediaContrast::More));
    assert!(active.unsupported.is_empty());
    assert_eq!(
        media_condition("(prefers-contrast)").boolean_features,
        ["prefers-contrast"]
    );
    for query in [
        "(prefers-contrast:high)",
        "(prefers-contrast:more) and (prefers-contrast:less)",
    ] {
        assert!(!media_condition(query).unsupported.is_empty(), "{query}");
    }
    assert_eq!(
        media_condition("(forced-colors:active)").forced_colors,
        Some(m::MediaForcedColors::Active)
    );
    for q in [
        "(forced-colors:off)",
        "(forced-colors:none) and (forced-colors:active)",
    ] {
        assert!(!media_condition(q).unsupported.is_empty());
    }
    let legacy = media_condition("(hover:hover)");
    let encoded = serde_json::to_value(&legacy).expect("encode");
    assert!(encoded.get("prefersContrast").is_none());
    assert!(encoded.get("forcedColors").is_none());
    assert_eq!(
        serde_json::from_value::<m::BuiltCssMediaCondition>(encoded).expect("legacy"),
        legacy
    );
}

#[test]
fn media_environment_features_are_recognized() {
    let css = "@media (height<=480px) and (width>=480px){.x{width:1px}}@media (hover:hover) and (pointer:fine) and (prefers-reduced-motion:reduce){.x{width:2px}}";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    let table = parse_file(&file).model;
    let first = &table.rules[0].when[0];
    assert_eq!(
        first.max_height,
        Some(m::Length {
            value: 480.0,
            unit: m::LengthUnit::Px
        })
    );
    assert_eq!(
        first.min_width,
        Some(m::Length {
            value: 480.0,
            unit: m::LengthUnit::Px
        })
    );
    assert!(first.unsupported.is_empty(), "{first:?}");
    let second = &table.rules[1].when[0];
    assert_eq!(second.hover, Some(m::MediaHover::Hover));
    assert_eq!(second.pointer, Some(m::MediaPointer::Fine));
    assert_eq!(
        second.prefers_reduced_motion,
        Some(m::MediaReducedMotion::Reduce)
    );
    assert!(second.unsupported.is_empty(), "{second:?}");
}

#[test]
fn boolean_media_features_are_media_evidence_not_unsupported() {
    let css = "@media (prefers-reduced-motion){.a{animation:none}}\
            @media screen and (width) and (hover){.b{width:1px}}";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    let table = parse_file(&file).model;
    let a = table.rules.iter().find(|r| r.selector == ".a").expect(".a");
    let reduced = a
        .when
        .iter()
        .find(|media| media.query.contains("prefers-reduced-motion"))
        .expect("reduced media");
    assert_eq!(
        reduced.boolean_features,
        vec!["prefers-reduced-motion".to_owned()]
    );
    assert!(reduced.unsupported.is_empty(), "{reduced:#?}");
    let b = table.rules.iter().find(|r| r.selector == ".b").expect(".b");
    assert_eq!(
        b.when[0].boolean_features,
        vec!["hover".to_owned(), "width".to_owned()]
    );
    assert!(b.when[0].unsupported.is_empty(), "{:#?}", b.when[0]);
}

#[test]
fn container_query_boolean_logic_is_typed() {
    let plain = container_condition("(min-width: 400px) and (max-width: 800px)");
    assert_eq!(plain.logic, None, "{plain:#?}");
    assert!(plain.min_width.is_some() && plain.max_width.is_some());
    assert!(plain.unsupported.is_empty(), "{plain:#?}");

    let negated = container_condition("not (min-width: 500px)");
    let Some(m::BuiltCssContainerLogic::Not { query }) = &negated.logic else {
        panic!("not query must stay typed: {negated:#?}");
    };
    assert!(
        matches!(
            query.as_ref(),
            m::BuiltCssContainerLogic::Width {
                min_width: Some(_),
                ..
            }
        ),
        "{negated:#?}"
    );
    assert!(negated.min_width.is_none() && negated.max_width.is_none());

    let either = container_condition("(width > 400px) or (inline-size <= 200px)");
    let Some(m::BuiltCssContainerLogic::Or { queries }) = &either.logic else {
        panic!("or query must stay typed: {either:#?}");
    };
    assert_eq!(queries.len(), 2, "{either:#?}");
    assert!(
        queries
            .iter()
            .all(|query| matches!(query, m::BuiltCssContainerLogic::Width { .. }))
    );
    assert!(either.unsupported.is_empty(), "{either:#?}");

    let mixed = container_condition("(width > 1px) and (width < 2px) or (width < 3px)");
    assert_eq!(mixed.logic, None, "{mixed:#?}");
    assert!(
        mixed
            .unsupported
            .iter()
            .any(|reason| reason.starts_with("container-logic:")),
        "{mixed:#?}"
    );
}

#[test]
fn container_query_name_preserves_identifier_case() {
    let condition = container_condition("Panel (min-width: 400px)");
    assert_eq!(condition.name.as_deref(), Some("Panel"), "{condition:#?}");
    assert!(condition.min_width.is_some(), "{condition:#?}");
    assert!(condition.unsupported.is_empty(), "{condition:#?}");

    for invalid in [
        "-1panel (min-width: 400px)",
        "1panel (min-width: 400px)",
        "default (min-width: 400px)",
        "inherit (min-width: 400px)",
        "\\6e one (min-width: 400px)",
    ] {
        let condition = container_condition(invalid);
        assert_eq!(condition.name, None, "{condition:#?}");
        assert!(!condition.unsupported.is_empty(), "{condition:#?}");
    }

    let escaped = container_condition("\\50 anel (min-width: 400px)");
    assert_eq!(escaped.name.as_deref(), Some("Panel"), "{escaped:#?}");
}

#[test]
fn container_query_unsupported_conjunction_stays_typed() {
    let condition = container_condition("(min-width: 500px) and (height > 10px)");
    assert!(
        matches!(condition.logic, Some(m::BuiltCssContainerLogic::And { .. })),
        "the unsupported height conjunct must not disappear into legacy width bounds: {condition:#?}"
    );
}

#[test]
fn container_query_range_strictness_and_unit_conflicts_stay_structured() {
    let strict = container_condition("(width > 400px)");
    let Some(m::BuiltCssContainerLogic::Width {
        min_width_exclusive,
        ..
    }) = &strict.logic
    else {
        panic!("a strict range must keep typed logic: {strict:#?}");
    };
    assert!(*min_width_exclusive, "{strict:#?}");
    assert!(strict.min_width.is_none(), "{strict:#?}");

    let mixed_units = container_condition("(min-width: 10px) and (min-width: 1rem)");
    assert!(
        matches!(
            mixed_units.logic,
            Some(m::BuiltCssContainerLogic::And { .. })
        ),
        "mixed units cannot be ordered before evaluation: {mixed_units:#?}"
    );
    assert!(mixed_units.min_width.is_none(), "{mixed_units:#?}");

    for invalid in [
        "(min-width > 100px)",
        "(max-inline-size < 200px)",
        "(100px = width = 100px)",
        "(100px > width < 200px)",
        "(100px = width > 50px)",
    ] {
        let condition = container_condition(invalid);
        assert!(
            condition
                .unsupported
                .iter()
                .any(|reason| reason.starts_with("container-feature:")),
            "invalid range grammar must stay unsupported rather than become valid: {condition:#?}"
        );
    }

    let boolean = container_condition("(width)");
    let Some(m::BuiltCssContainerLogic::Width {
        min_width: Some(min_width),
        min_width_exclusive: true,
        ..
    }) = &boolean.logic
    else {
        panic!("boolean width is the strict nonzero width range: {boolean:#?}");
    };
    assert_eq!(min_width.value, 0.0, "{boolean:#?}");
    assert!(boolean.unsupported.is_empty(), "{boolean:#?}");

    let descending = container_condition("(100px > width >= 50px)");
    assert!(
        matches!(
            descending.logic,
            Some(m::BuiltCssContainerLogic::Width {
                min_width: Some(_),
                max_width: Some(_),
                ..
            })
        ) && descending.unsupported.is_empty(),
        "mixed strict and inclusive greater-than comparisons are one valid range branch: {descending:#?}"
    );

    let equality = container_condition("(width = 400px)");
    assert!(equality.logic.is_none(), "{equality:#?}");
    assert!(
        equality.unsupported.is_empty()
            && matches!(
                (&equality.min_width, &equality.max_width),
                (Some(min), Some(max))
                    if min.value == 400.0 && max.value == 400.0
            ),
        "range equality is an exact inclusive lower and upper bound: {equality:#?}"
    );
}

#[test]
fn container_query_equality_reads_the_same_from_both_sides() {
    for (length_first, name_first) in [
        ("(10px = width)", "(width = 10px)"),
        ("(2rem=inline-size)", "(inline-size=2rem)"),
    ] {
        let condition = container_condition(length_first);
        assert!(condition.unsupported.is_empty(), "{condition:#?}");
        let bounds = |condition: &m::BuiltCssContainerCondition| {
            (
                condition.min_width.clone(),
                condition.max_width.clone(),
                condition.logic.clone(),
            )
        };
        assert_eq!(
            bounds(&condition),
            bounds(&container_condition(name_first)),
            "{length_first}"
        );
    }
}

#[test]
fn container_query_unsupported_leaves_stay_inside_boolean_logic() {
    let condition = container_condition("(width > 400px) or (height > 200px)");
    let Some(m::BuiltCssContainerLogic::Or { queries }) = &condition.logic else {
        panic!("or query must stay typed: {condition:#?}");
    };
    assert!(matches!(
        queries[0],
        m::BuiltCssContainerLogic::Width { .. }
    ));
    assert!(
        matches!(&queries[1], m::BuiltCssContainerLogic::Unsupported { reason } if reason.contains("height")),
        "{condition:#?}"
    );
    assert!(
        condition
            .unsupported
            .iter()
            .any(|reason| reason.contains("height")),
        "{condition:#?}"
    );
}
