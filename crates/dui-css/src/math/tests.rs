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
fn rejects_unsupported_units_and_functions() {
    assert!(
        length_expression("calc(1in + 1px)")
            .expect_err("unsupported unit")
            .reason()
            .contains("`in`")
    );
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
fn infinity_is_a_length_longer_than_any_box() {
    // Regression: Tailwind 4 writes `calc(infinity * 1px)` for `rounded-full`, which only a
    // minified build turns into a number. A development server gave square corners.
    let factor = |raw: &str| {
        let Node::Product { factors } = parse(raw) else {
            panic!("expected product: {raw}");
        };
        let [Node::Number { value }, _] = factors.as_slice() else {
            panic!("expected a number first: {raw}");
        };
        *value
    };
    assert!(factor("calc(infinity * 1px)") >= 1e9);
    assert!(factor("calc(Infinity * 1rem)") >= 1e9);
    assert!(factor("calc(-infinity * 1px)") <= -1e9);
    // In the numbers of the painter it stays finite, with room for a root font size.
    assert!((factor("calc(infinity * 1rem)") * 1e4) as f32 <= f32::MAX);
    assert!(length_expression("calc(nan * 1px)").is_err());
}
