use super::*;

fn parse(raw: &str) -> Node {
    length_expression(raw).expect(raw)
}

#[test]
fn parses_nested_math_functions() {
    let node = parse("min(16rem, calc(calc((100vw - 100%) / 2) - clamp(1rem, 2rem, 3rem)))");
    let Node::Min { values } = node else {
        panic!("expected min");
    };
    assert_eq!(values.len(), 2);
}

#[test]
fn represents_subtraction_and_division_with_operator_nodes() {
    let node = parse("calc((100vw - 100%) / 2)");
    let Node::Product { factors } = node else {
        panic!("expected product, got {node:?}");
    };
    assert!(matches!(factors[1], Node::Invert { .. }));
}

#[test]
fn parses_anchor_functions_with_names_sides_and_fallbacks() {
    let Node::Anchor {
        size,
        name,
        side,
        fallback,
    } = parse("anchor(--Tip bottom, 7px)")
    else {
        panic!("expected anchor");
    };
    assert!(!size);
    assert_eq!(name.as_deref(), Some("--Tip"));
    assert_eq!(side, "bottom");
    assert!(matches!(fallback.as_deref(), Some(Node::Dimension { .. })));
    assert!(matches!(
        parse("anchor-size(width)"),
        Node::Anchor {
            size: true,
            name: None,
            ..
        }
    ));
    assert!(matches!(
        parse("anchor-size()"),
        Node::Anchor { size: true, .. }
    ));
    assert!(matches!(
        parse("anchor(25%)"),
        Node::Anchor { size: false, .. }
    ));
    assert!(matches!(
        parse("calc(anchor(top) - 10px)"),
        Node::Sum { .. }
    ));
    assert!(length_expression("anchor(width)").is_err());
    assert!(length_expression("anchor-size(top)").is_err());
    assert!(length_expression("anchor()").is_err());
}

#[test]
fn parses_round_with_and_without_a_strategy() {
    for (raw, wanted) in [
        ("round(down, 100% / 3, 1px)", RoundStrategy::Down),
        ("round(to-zero, 5px, 2px)", RoundStrategy::ToZero),
        ("round(5px, 2px)", RoundStrategy::Nearest),
        ("calc(1px * round(up, 2.2))", RoundStrategy::Up),
    ] {
        let node = match parse(raw) {
            Node::Product { factors } => factors[1].clone(),
            node => node,
        };
        let Node::Round { strategy, .. } = node else {
            panic!("{raw} is {node:?}");
        };
        assert_eq!(strategy, wanted, "{raw}");
    }
    for raw in [
        "round(5px)",
        "round(5px, 2)",
        "round(down 5px, 2px)",
        "round(up)",
    ] {
        assert!(length_expression(raw).is_err(), "{raw}");
    }
}

#[test]
fn requires_whitespace_around_additive_operators() {
    assert!(length_expression("calc(1px+2px)").is_err());
    assert!(length_expression("calc(1px + 2px)").is_ok());
}

#[test]
fn rejects_type_mismatches() {
    let error = length_expression("calc(1px + 2)").expect_err("type mismatch");
    assert!(error.reason().contains("type mismatch"), "{error:?}");
}

#[test]
fn fixed_units_fold_to_their_reference_pixel_dimension() {
    assert_eq!(
        length_expression("calc(1in + 1px)").expect("one inch and one pixel"),
        length_expression("calc(96px + 1px)").expect("equivalent pixels"),
    );
}

#[test]
fn rejects_unsupported_units_and_functions() {
    for unit in ["inx", "fr", "dvi"] {
        let error =
            length_expression(&format!("calc(1{unit} + 1px)")).expect_err("unsupported unit");
        assert!(error.reason().contains(&format!("`{unit}`")), "{error:?}");
    }
    assert!(
        length_expression("mod(5px, 2px)")
            .expect_err("unsupported function")
            .reason()
            .contains("mod")
    );
    assert!(
        length_expression("calc(attr(data-width type(<number>)) * 1px)")
            .expect_err("attr")
            .reason()
            .contains("attr()")
    );
}

#[test]
fn permits_type_algebra_that_cancels_to_length() {
    assert!(length_expression("calc(1px * 2px / 1px)").is_ok());
    assert!(length_expression("calc(100% / 2)").is_ok());
}

#[test]
fn constants_are_numbers_that_the_model_can_write() {
    use dui_core::source_model::{StyleValue, calculation::LENGTH_LIMIT};
    let value = |raw: &str| crate::value::length(raw);
    let px = |value| {
        Some(StyleValue::Length {
            value,
            unit: LengthUnit::Px,
        })
    };
    // What Chrome 161 computes for the same declarations.
    for (raw, wanted) in [
        ("calc(infinity * 1px)", LENGTH_LIMIT),
        ("calc(INFINITY * 1px)", LENGTH_LIMIT),
        ("calc(-infinity * 1px)", -LENGTH_LIMIT),
        ("calc(-1 * infinity * 1px)", -LENGTH_LIMIT),
        ("calc(1px / 0)", LENGTH_LIMIT),
        ("calc(NaN * 1px)", 0.0),
        ("calc(infinity * 0px)", 0.0),
        ("calc(1px / (1 / -infinity))", -LENGTH_LIMIT),
        ("max(NaN * 1px, 5px)", 0.0),
        ("min(infinity * 1px, 20px)", 20.0),
        ("clamp(1px, NaN * 1px, 9px)", 0.0),
        ("calc(clamp(5px, 1px, 2px))", 5.0),
        ("calc(pi * 10px)", std::f64::consts::PI * 10.0),
        ("calc(e * 10px)", std::f64::consts::E * 10.0),
    ] {
        assert_eq!(value(raw), px(wanted), "{raw}");
    }
    for raw in [
        "calc(- infinity * 1px)",
        "calc(infinitely * 1px)",
        "calc(-pi * 1px)",
    ] {
        assert_eq!(value(raw), None, "{raw}");
    }
    // The limit counts in pixels, which a font size or a box decides.
    for raw in ["calc(infinity * 1rem)", "calc(infinity * 1%)"] {
        let value = value(raw);
        let written = matches!(value, Some(StyleValue::LengthExpression { .. }));
        assert!(written, "{raw} is {value:?}");
    }
    let mixed = parse("min(infinity * 1px, 50% + 1em)");
    let text = serde_json::to_string(&mixed).expect("JSON");
    assert_eq!(serde_json::from_str::<Node>(&text).expect("a node"), mixed);
}

#[test]
fn infinity_is_a_length_longer_than_any_box() {
    // Regression: a development server writes `calc(infinity * 1px)` for fully round corners,
    // where a finished build writes a plain number. It gave square corners.
    use dui_core::source_model::{StyleValue, calculation::LENGTH_LIMIT};
    for (raw, sign) in [
        ("calc(infinity * 1px)", 1.0),
        ("calc(Infinity * 1px)", 1.0),
        ("calc(-infinity * 1px)", -1.0),
        ("calc(-Infinity * 1px)", -1.0),
    ] {
        let Some(StyleValue::Length { value, .. }) = crate::value::length(raw) else {
            panic!("{raw} is a plain length");
        };
        assert_eq!(value, sign * LENGTH_LIMIT, "{raw}");
        // The painter adds the two radii of a side in 32-bit numbers.
        assert!((value as f32 + value as f32).is_finite());
    }
    for raw in ["calc(infinity * 1rem)", "calc(-infinity * 1rem)"] {
        assert!(length_expression(raw).is_ok(), "{raw}");
    }
}
