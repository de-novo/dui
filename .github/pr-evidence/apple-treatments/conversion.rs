//! Exercise the registered Rust converters directly, without any JavaScript defaults.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
use dui_core::source_model::{
    LengthUnit, StyleProperty as P, StyleValue as V, accepts_style_value,
};
use dui_native_map::{
    Converter, FactUnit, FactValue as F, Unit, converter,
    foundation::{
        fact::Number,
        register::{Converted, KindContext},
    },
};
use std::sync::LazyLock;

static MAP: LazyLock<Converter> = LazyLock::new(|| converter().expect("native registry"));
const SIZE: &str = "macOS/AppKit.NSControl.controlSize";
const PRESS: &str = "iOS/UIKit.NSAttributedString.Key.textEffect";
const OFFSET: &str = "macOS/SwiftUICore.View.baselineOffset(_:)";
const TICKS: &str = "macOS/AppKit.NSLevelIndicator.numberOfMajorTickMarks";

fn read(input: &str, property: &str, value: F) -> Converted {
    let rule = MAP.rules.rule(input).expect("registered call");
    assert_eq!(rule.property.as_deref(), Some(property));
    let context = KindContext {
        platform: input.split_once('/').expect("platform").0,
        unit: if input == OFFSET {
            &FactUnit::Known(Unit::Dp)
        } else {
            &FactUnit::None
        },
        rule,
    };
    MAP.register
        .convert_value(rule.kind.as_deref().expect("kind"), Some(&value), &context)
        .expect("value converter")
}

fn number(value: f64) -> F {
    F::Number(Number {
        value,
        whole: value.fract() == 0.,
    })
}

fn keyword(value: &str) -> V {
    V::Keyword {
        value: value.to_owned(),
    }
}

fn writes(actual: Converted, property: P, expected: V) {
    let Converted::Value(value) = actual else {
        panic!("expected a single value")
    };
    assert!(accepts_style_value(property, &value));
    assert_eq!(value, expected);
}

#[test]
fn native_size_and_model_inheritance_are_different_inputs() {
    for (name, class) in [
        ("mini", "mini"),
        ("small", "small"),
        ("regular", "regular"),
        ("large", "large"),
        ("extraLarge", "extra-large"),
    ] {
        writes(
            read(SIZE, "controlSize", F::Text(name.into())),
            P::ControlSize,
            keyword(class),
        );
    }
    for name in ["extra-large", "inherit", "unknown"] {
        assert!(matches!(
            read(SIZE, "controlSize", F::Text(name.into())),
            Converted::Unconverted(_)
        ));
    }
    assert!(accepts_style_value(P::ControlSize, &keyword("inherit")));
}

#[test]
fn ticks_reject_fractions_and_both_outside_limits() {
    for n in [0., 1., 1000.] {
        writes(
            read(TICKS, "majorTickMarks", number(n)),
            P::MajorTickMarks,
            V::Number { value: n },
        );
    }
    for n in [-1., 2.5, 1001.] {
        assert!(matches!(
            read(TICKS, "majorTickMarks", number(n)),
            Converted::Unconverted(_)
        ));
    }
}

#[test]
fn signed_baselines_are_lengths_and_wrong_shapes_do_not_default_to_zero() {
    for n in [-8., 0., 8.] {
        writes(
            read(OFFSET, "verticalAlign", number(n)),
            P::VerticalAlign,
            V::Length {
                value: n,
                unit: LengthUnit::Dp,
            },
        );
    }
    assert!(matches!(
        read(OFFSET, "verticalAlign", F::Bool(true)),
        Converted::Unconverted(_)
    ));
}

#[test]
fn only_the_uikit_name_sets_letterpress() {
    writes(
        read(PRESS, "textLetterpress", F::Text("letterpressStyle".into())),
        P::TextLetterpress,
        keyword("letterpress"),
    );
    writes(
        read(PRESS, "textLetterpress", F::Null),
        P::TextLetterpress,
        keyword("none"),
    );
    assert!(matches!(
        read(PRESS, "textLetterpress", F::Text("pressed".into())),
        Converted::Unconverted(_)
    ));
    assert!(
        MAP.rules
            .rule("macOS/AppKit.NSAttributedString.Key.textEffect")
            .is_none()
    );
}

#[test]
fn clip_radius_accepts_lengths_and_inheritance_but_no_bare_number() {
    assert!(accepts_style_value(
        P::OverflowClipRadius,
        &keyword("inherit")
    ));
    assert!(accepts_style_value(
        P::OverflowClipRadius,
        &V::Length {
            value: 40.,
            unit: LengthUnit::Dp
        }
    ));
    assert!(!accepts_style_value(
        P::OverflowClipRadius,
        &V::Number { value: 40. }
    ));
}
