use super::*;
use crate::test_support::*;
use crate::*;

#[test]
fn dot_paint_requires_a_complete_proven_tile() {
    let mut values = BTreeMap::new();
    values.insert("dotRadius".to_owned(), RValue::Length(LengthValue::Px(1.0)));
    let issues = style_issues::style_issues(&values, &env());
    assert!(
        issues
            .iter()
            .any(|item| item.unrenderable && item.reason.contains("proven px radius"))
    );
}

#[test]
fn complete_dot_pattern_is_native_canvas_paint() {
    let mut values = BTreeMap::new();
    values.insert("dotRadius".to_owned(), RValue::Length(LengthValue::Px(0.8)));
    values.insert("dotColor".to_owned(), RValue::Color(0xcececeff));
    values.insert(
        "tileWidth".to_owned(),
        RValue::Length(LengthValue::Px(20.0)),
    );
    values.insert(
        "tileHeight".to_owned(),
        RValue::Length(LengthValue::Px(20.0)),
    );
    let issues = style_issues::style_issues(&values, &env());
    assert!(issues.is_empty(), "unexpected issues: {issues:?}");
    assert_eq!(
        dot_pattern_spec(&values).expect("dot spec"),
        Some(dot_pattern::DotPatternSpec {
            radius: 0.8,
            color: 0xcececeff,
            tile_width: 20.0,
            tile_height: 20.0,
        })
    );
}

#[test]
fn padded_dot_pattern_is_explicitly_unrenderable() {
    let mut values = BTreeMap::new();
    values.insert("dotRadius".to_owned(), RValue::Length(LengthValue::Px(0.8)));
    values.insert("dotColor".to_owned(), RValue::Color(0xcececeff));
    values.insert(
        "tileWidth".to_owned(),
        RValue::Length(LengthValue::Px(20.0)),
    );
    values.insert(
        "tileHeight".to_owned(),
        RValue::Length(LengthValue::Px(20.0)),
    );
    values.insert(
        "paddingStart".to_owned(),
        RValue::Length(LengthValue::Px(4.0)),
    );
    assert!(
        dot_pattern_spec(&values)
            .expect_err("padded dot paint must not be faked")
            .reason
            .contains("tiling origin")
    );
}
