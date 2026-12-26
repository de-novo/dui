//! A continuous AppKit indicator has a separate row on the requested side.
//! The count, side and major divisions are independent inputs.
use super::*;

fn indicator(
    variant: &str,
    numbers: Value,
    ticks: Option<usize>,
    side: Option<&str>,
    major: Option<usize>,
) -> SourceModel {
    let control =
        json!({"kind": "gauge", "look": "appkit", "variant": variant, "numbers": numbers});
    let mut style = Vec::new();
    let mut declare = |name, kind, value: Value| {
        style.push(
            json!({"property": name, "value": {"kind":kind,"value":value},
            "from":{"syntax":"inline","text":"own","location":location()}}),
        );
    };
    if let Some(count) = ticks {
        declare("tickMarks", "number", json!(count));
    }
    if let Some(side) = side {
        declare("tickMarkSide", "keyword", json!(side));
    }
    if let Some(count) = major {
        declare("majorTickMarks", "number", json!(count));
    }
    let mut model = model(control, &[], json!(style));
    expand(&mut model, ColorScheme::Light).expect("expand");
    validate(&model).expect("valid indicator");
    model
}

fn ticks(model: &SourceModel) -> Vec<&Element> {
    let mut found = Vec::new();
    named(root(model), "tick", &mut found);
    found
}

fn open(model: &SourceModel) -> bool {
    root(model)
        .control
        .as_ref()
        .expect("gauge")
        .open
        .as_ref()
        .is_none_or(|gaps| !gaps.is_empty())
}

#[test]
fn only_coincident_divisions_are_major() {
    for (major, expected) in [
        (None, vec![]),
        (Some(0), vec![]),
        (Some(1), (0..11).collect()),
        (Some(2), vec![0, 10]),
        (Some(3), vec![0, 5, 10]),
        (Some(4), vec![0, 10]),
        (Some(5), vec![0, 5, 10]),
    ] {
        let model = indicator("continuous", json!({}), Some(11), Some("before"), major);
        assert!(!open(&model));
        let row = part(root(&model), "before");
        assert_eq!(row.children.len(), 11);
        let mut tall = Vec::new();
        for (index, tick) in ticks(&model).iter().enumerate() {
            match size(tick) {
                (1.0, 6.0) => tall.push(index),
                (1.0, 3.0) => (),
                other => panic!("unexpected tick size {other:?}"),
            }
        }
        assert_eq!(tall, expected);
    }
}

#[test]
fn explicit_counts_leave_the_style_in_charge_of_the_other_inputs() {
    for side in [None, Some("after"), Some("auto")] {
        let model = indicator(
            "continuous",
            json!({"tickMarks":3}),
            Some(11),
            side,
            Some(2),
        );
        assert_eq!(part(root(&model), "after").children.len(), 3);
        assert_eq!(
            ticks(&model).into_iter().map(size).collect::<Vec<_>>(),
            [(1.0, 6.0), (1.0, 3.0), (1.0, 6.0)]
        );
    }
    let one = indicator("continuous", json!({}), Some(1), None, Some(3));
    assert_eq!(size(ticks(&one)[0]), (1.0, 3.0));
    for count in [None, Some(0)] {
        let plain = indicator("continuous", json!({}), count, Some("before"), Some(2));
        assert!(ticks(&plain).is_empty());
    }
}

#[test]
fn unmeasured_variants_keep_their_gap() {
    let discrete = indicator("discrete", json!({}), Some(3), None, Some(2));
    assert!(open(&discrete));
    assert!(ticks(&discrete).is_empty());
    let both = indicator("continuous", json!({}), Some(3), Some("both"), Some(2));
    assert!(open(&both));
    assert_eq!(ticks(&both).len(), 6);
}
