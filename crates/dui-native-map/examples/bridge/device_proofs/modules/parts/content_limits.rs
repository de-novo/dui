//! Values outside the limits of a control are reported and keep the content as it was.
use super::*;

fn location() -> V {
    json!({"file":"Screen","line":12,"column":3,"start":54,"end":56})
}
fn screen(platform: &str, kind: &str, given: V) -> V {
    call(
        "controls.controlScreen",
        json!([{"platform":platform,"type":kind,"arguments":given,"location":location()},
            convert()]),
    )
}
fn node(reply: &V) -> &V {
    &value(reply)["node"]
}
/// The reasons for what stays open. Each one points at the control.
fn reasons(node: &V) -> V {
    let open = &node["unresolvedStyle"];
    for issue in list(open) {
        assert_eq!(issue["location"], location());
    }
    each(open, "reason")
}

#[test]
fn decimal_text_chooses_the_same_scale_icon_without_hiding_a_separate_numeric_binding_diagnostic() {
    let icons = ["audio-volume-muted-symbolic", "audio-volume-high-symbolic"];
    let scale = |key: &str, value: V| {
        let mut given = json!({"icons":icons,"lower":0,"upper":100,"value":100});
        given[key] = value;
        screen("gtk", "GtkScaleButton", given)
    };
    let good = [
        ("value", "0", 0),
        ("lower", "  01  ", 1),
        ("upper", "  01  ", 1),
    ];
    let bad = [
        V::Null,
        json!(true),
        json!([]),
        json!(""),
        json!("∞"),
        json!("NaN"),
        json!("100"),
    ];
    let mut steps: Vec<_> = good
        .iter()
        .map(|(key, value, _)| scale(key, json!(value)))
        .collect();
    steps.extend(bad.iter().map(|lower| scale("lower", lower.clone())));
    let rows = run(steps);
    for ((key, _, index), row) in good.iter().zip(&rows) {
        assert_eq!(node(row)["children"][0]["symbol"]["name"], icons[*index]);
        assert_eq!(
            reasons(node(row)),
            json!([format!(
                "The argument {key} of GtkScaleButton is not a known part of the control"
            )])
        );
    }
    for (lower, row) in bad.iter().zip(&rows[good.len()..]) {
        assert_eq!(member(node(row), "children"), undefined(), "{lower}");
        has(&reasons(node(row))[0], "argument icons");
    }
}

#[test]
fn an_invalid_sheet_alignment_leaves_the_original_background_in_place() {
    let sheet = |alignment: Option<V>| {
        let mut given = json!({"backdrop":{"type":"SwiftUICore.Image","arguments":{"_":"paper"}}});
        if let Some(alignment) = alignment {
            given["backdropAlignment"] = alignment;
        }
        screen("macos", "SwiftUI.Sheet", given)
    };
    let bad = [
        json!([true, false]),
        json!([null]),
        json!(true),
        json!({"type":"Item"}),
        json!(-1),
        json!({"a":1}),
        json!({}),
        json!(false),
        json!({"name":"🐈"}),
    ];
    let mut steps = vec![sheet(None), sheet(Some(json!("bottomTrailing")))];
    steps.extend(bad.iter().map(|one| sheet(Some(one.clone()))));
    let rows = run(steps);
    let prior = node(&rows[0]);
    assert!(!list(&prior["children"]).is_empty());
    for (alignment, row) in bad.iter().zip(&rows[2..]) {
        let node = node(row);
        assert_eq!(node["children"], prior["children"], "{alignment}");
        assert_eq!(
            member(&node["control"], "slots"),
            member(&prior["control"], "slots"),
            "{alignment}"
        );
        has(&reasons(node)[0], "backdropAlignment");
    }
    assert_eq!(node(&rows[1])["children"][0]["tag"], "place");
}

#[test]
fn a_malformed_package_cannot_silently_select_the_applications_unqualified_icon_font() {
    let icon = |package: V| {
        screen(
            "flutter",
            "widgets.Icon",
            json!({"icon":{"type":"widgets.IconData","arguments":{
                "codePoint":128_586,"fontFamily":"Brand","fontPackage":package}}}),
        )
    };
    let rows = run(vec![
        icon(json!("brand")),
        icon(V::Null),
        icon(json!(["A", "B", "C"])),
    ]);
    let families = |row| &node(row)["symbol"]["glyph"]["families"];
    assert_eq!(families(&rows[0]), &json!(["packages/brand/Brand"]));
    assert_eq!(families(&rows[1]), &json!(["Brand"]));
    let invalid = node(&rows[2]);
    assert_eq!(member(invalid, "symbol"), undefined());
    has(&reasons(invalid)[0], "argument icon");
}

#[test]
fn an_excessive_segment_count_leaves_prior_labels_intact_and_reports_the_argument() {
    let segments = |count: u16| {
        screen(
            "macos",
            "AppKit.NSSegmentedControl",
            json!({"labels":["One","Two"],"segmentCount":count}),
        )
    };
    let rows = run(vec![segments(2), segments(4097)]);
    let (previous, invalid) = (node(&rows[0]), node(&rows[1]));
    assert_eq!(list(&previous["children"]).len(), 2);
    assert_eq!(invalid["children"], previous["children"]);
    has(&reasons(invalid)[0], "segmentCount");
}
