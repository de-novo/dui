//! Shadows of several declarations, which only a source reader can join.
use super::*;

/// Whether each source that a join received is the one of its fact.
fn origins(steps: &mut Steps, log: &str, facts: &[&str]) -> Vec<usize> {
    facts
        .iter()
        .enumerate()
        .map(|(i, fact)| {
            steps.add(same(
                reference(&format!("{log}.0.0.{i}")),
                reference(&format!("{fact}.from")),
            ))
        })
        .collect()
}
fn hold_joined(steps: &mut Steps, line: u32) {
    steps.add(hold("joined", source(line)));
    steps.add(close("joined"));
}

#[test]
fn one_shadow_requires_one_declaration_unless_the_reader_joins_its_parts() {
    let parts: V = [
        ("Color", ink()),
        ("Dx", json!(-3)),
        ("Dy", json!(0)),
        ("Radius", json!(2)),
    ]
    .into_iter()
    .zip(1..)
    .map(|((name, v), line)| {
        let unit = (line > 1).then_some("px");
        fact(&format!("Android/R.attr.shadow{name}"), v, unit, line)
    })
    .collect();
    let all = ["parts.0", "parts.1", "parts.2", "parts.3"];
    let mut steps = Steps::default();
    steps.add(hold("parts", parts));
    let separate = steps.add(styles("row", reference("parts")));
    steps.add(hold("joined", source(9)));
    steps.add(assign(
        "joined",
        json!({"callback":returns("callback",json!(2))}),
    ));
    let combine = || returns("combine", reference("joined"));
    let row = steps.add(joined_styles("row", reference("parts"), combine()));
    let from = steps.add(same(reference("row.0.style.from"), reference("joined")));
    let kept = origins(&mut steps, "combine", &all);
    let twice = refs(&[all[0], all[1], all[2], all[3], all[0]]);
    let duplicate = steps.add(joined_styles("row", twice, combine()));
    let combined = steps.add(calls("combine"));
    steps.add(spread("sharp", "parts.3", json!({"value":0})));
    let sharp = steps.add(joined_styles(
        "row",
        refs(&[all[0], all[1], all[2], "sharp"]),
        returns("other", reference("joined")),
    ));
    let rows = steps.run();
    assert!(all_unresolved(&rows[separate]));
    assert_eq!(rows[from], json!(true));
    let row = &value(&rows[row])[0];
    assert_eq!(row["index"], 3);
    let px = |value: i64| json!({"value":value,"unit":"px"});
    assert_eq!(
        row["style"]["value"]["layers"][0],
        json!({"x":px(-3),"y":px(0),"blur":px(2),"color":"#0001feff"})
    );
    for at in kept {
        assert_eq!(rows[at], json!(true));
    }
    let combined = list(&rows[combined]);
    assert_eq!(combined.len(), 1);
    assert_eq!(list(&combined[0][0]).len(), 4);
    let duplicate = list(value(&rows[duplicate]));
    assert_eq!(duplicate.len(), 5);
    for row in duplicate {
        assert_eq!(
            row["unresolvedStyle"]["reason"],
            "Incomplete, ambiguous or invalid native text shadow"
        );
    }
    assert_eq!(
        value(&rows[sharp])[0]["style"]["value"]["layers"],
        json!([])
    );
}

#[test]
fn label_shadow_joins_retain_the_original_objects_and_tell_missing_ink_from_a_clear() {
    let color = fact("iOS/UIKit.UILabel.shadowColor", ink(), None, 1);
    let offset = fact(
        "iOS/UIKit.UILabel.shadowOffset",
        json!({"width":-2,"height":0}),
        Some("dp"),
        2,
    );
    let merge = || returns("merge", reference("joined"));
    let mut steps = Steps::default();
    steps.add(hold("color", color));
    steps.add(hold("offset", offset));
    let separate = steps.add(styles("row", refs(&["color", "offset"])));
    hold_joined(&mut steps, 5);
    let row = steps.add(joined_styles("row", refs(&["color", "offset"]), merge()));
    let from = steps.add(same(reference("row.0.style.from"), reference("joined")));
    let kept = origins(&mut steps, "merge", &["color", "offset"]);
    let twice = refs(&["color", "color", "offset"]);
    let ambiguous = steps.add(joined_styles("row", twice, merge()));
    let once = steps.add(calls("merge"));
    let mut edited = |v: V| {
        steps.add(spread("edited", "color", json!({ "value": v })));
        steps.add(joined_styles("row", refs(&["edited", "offset"]), merge()))
    };
    let bad = [undefined(), number("NaN"), number("Infinity"), json!(false)].map(&mut edited);
    let five = steps.add(calls("merge"));
    steps.add(spread("clear", "color", json!({ "value": null })));
    let clear = steps.add(joined_styles("row", refs(&["clear", "offset"]), merge()));
    let rows = steps.run();
    assert!(all_unresolved(&rows[separate]));
    assert_eq!(rows[from], json!(true));
    let row = &value(&rows[row])[0];
    assert_eq!(row["index"], 1);
    for at in kept {
        assert_eq!(rows[at], json!(true));
    }
    assert_eq!(row["style"]["value"]["layers"][0]["x"]["value"], -2);
    assert!(all_unresolved(&rows[ambiguous]));
    assert_eq!(list(&rows[once]).len(), 1);
    for at in bad {
        assert!(all_unresolved(&rows[at]), "{}", rows[at]);
    }
    assert_eq!(list(&rows[five]).len(), 5);
    assert_eq!(
        value(&rows[clear])[0]["style"]["value"]["layers"],
        json!([])
    );
}

#[test]
fn react_native_text_shadow_keeps_host_order_and_joins_only_related_sources() {
    let base = "ReactNative/TextStyle.textShadow";
    let parts = ["radius", "offset", "color"];
    let mut steps = Steps::default();
    for (name, part) in [
        ("color", fact(&format!("{base}Color"), ink(), None, 1)),
        (
            "offset",
            fact(
                &format!("{base}Offset"),
                json!({"width":-2,"height":0}),
                Some("dp"),
                2,
            ),
        ),
        (
            "radius",
            fact(&format!("{base}Radius"), json!(3), Some("dp"), 3),
        ),
    ] {
        steps.add(hold(name, part));
    }
    hold_joined(&mut steps, 10);
    let join = || returns("join", reference("joined"));
    let separate = steps.add(styles("row", refs(&parts)));
    let row = steps.add(joined_styles("row", refs(&parts), join()));
    let from = steps.add(same(reference("row.0.style.from"), reference("joined")));
    let kept = origins(&mut steps, "join", &parts);
    for part in parts {
        let name = format!("same_{part}");
        steps.add(spread(&name, part, json!({"from":source(5)})));
    }
    let equal = refs(&["same_radius", "same_offset", "same_color"]);
    steps.add(styles("equal", equal));
    let first = steps.add(same(
        reference("equal.0.style.from"),
        reference("same_radius.from"),
    ));
    let twice = refs(&["radius", "offset", "color", "color"]);
    let ambiguous = steps.add(joined_styles("row", twice, join()));
    steps.add(spread("pixels", "radius", json!({"unit":"px"})));
    let mixed = refs(&["pixels", "offset", "color"]);
    let mixed = steps.add(joined_styles("row", mixed, join()));
    let once = steps.add(calls("join"));
    let bad = [undefined(), V::Null, json!([0, 0, 0, 256])].map(|v| {
        steps.add(spread("edited", "color", json!({ "value": v })));
        let facts = refs(&["radius", "offset", "edited"]);
        steps.add(joined_styles("row", facts, join()))
    });
    let four = steps.add(calls("join"));
    let refused = steps.add(joined_styles(
        "row",
        refs(&parts),
        returns("none", undefined()),
    ));
    let rows = steps.run();
    assert!(all_unresolved(&rows[separate]));
    let row = &value(&rows[row])[0];
    assert_eq!(row["index"], 2);
    assert_eq!(rows[from], json!(true));
    assert_eq!(row["style"]["value"]["layers"][0]["blur"]["value"], 3);
    for at in kept {
        assert_eq!(rows[at], json!(true));
    }
    assert_eq!(rows[first], json!(true));
    assert!(all_unresolved(&rows[ambiguous]));
    assert!(all_unresolved(&rows[mixed]));
    assert_eq!(list(&rows[once]).len(), 1);
    for at in bad {
        assert!(all_unresolved(&rows[at]), "{}", rows[at]);
    }
    assert_eq!(list(&rows[four]).len(), 4);
    assert!(all_unresolved(&rows[refused]));
}
