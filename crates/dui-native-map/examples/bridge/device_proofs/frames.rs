//! Measured frame behavior through the installed converter and placement rules.
use super::*;
fn dp(v: i32) -> V {
    json!({"value":v,"unit":"dp"})
}
fn frame(x: i32, y: i32, w: i32, h: i32) -> V {
    json!({"x":dp(x),"y":dp(y),"width":dp(w),"height":dp(h)})
}
fn fact(path: &str, value: V) -> V {
    json!({"platform":"iOS","path":path,"value":value,"direction":"ltr","from":{"syntax":"inline","text":"host","location":{"file":"a.swift","line":1,"column":1,"start":0,"end":1}}})
}
fn convert(facts: Vec<V>) -> V {
    json!(["convertElement", [facts]])
}
fn property<'a>(row: &'a V, key: &str) -> &'a V {
    row["style"]
        .as_array()
        .expect("style")
        .iter()
        .rev()
        .find(|one| one["property"] == key)
        .map_or(&V::Null, |entry| &entry["value"]["value"])
}
fn edges(row: &V) -> &str {
    property(row, "edgeConstraint")
        .as_str()
        .expect("edges")
        .trim_matches('"')
}
fn solved(row: &V, key: &str) -> f64 {
    let line = edges(row)
        .split(", ")
        .find_map(|line| line.strip_prefix(&format!("{key} = ")))
        .expect("edge");
    let mut tokens = line.split_whitespace().peekable();
    let mut value = 0.;
    if tokens.peek().is_some_and(|s| s.starts_with("parent.")) {
        tokens.next();
        value = 200.;
        if tokens.next_if_eq(&"*").is_some() {
            value *= tokens
                .next()
                .expect("factor")
                .parse::<f64>()
                .expect("number")
        }
    }
    let sign = if tokens.next_if_eq(&"-").is_some() {
        -1.
    } else {
        tokens.next_if_eq(&"+");
        1.
    };
    value + sign * tokens.next().unwrap_or("0").parse::<f64>().expect("offset")
}
#[test]
fn autoresizing_keeps_the_frame_when_size_or_direction_is_missing() {
    let mask = |rect: V, m: V, known: bool| {
        let mut resize = fact("UIKit.UIView.autoresizingMask", m);
        if known {
            resize["container"] = json!({"width":100,"height":10})
        }
        convert(vec![fact("UIKit.UIView.frame", rect), resize])
    };
    let measured: [(&[&str], [f64; 2]); 5] = [
        (&[], [20., 30.]),
        (&["flexibleWidth"], [20., 130.]),
        (&["flexibleLeftMargin"], [120., 30.]),
        (&["flexibleLeftMargin", "flexibleRightMargin"], [48.5, 30.]),
        (
            &["flexibleLeftMargin", "flexibleWidth", "flexibleRightMargin"],
            [40., 60.],
        ),
    ];
    let mut cases: Vec<_> = measured
        .iter()
        .map(|(keys, _)| {
            let names: Vec<_> = keys
                .iter()
                .map(|name| json!({"api":format!("UIKit.UIView.AutoresizingMask.{name}")}))
                .collect();
            mask(frame(20, 0, 30, 10), json!(names), true)
        })
        .collect();
    cases.push(mask(
        frame(0, 0, 40, 10),
        json!(["flexibleLeftMargin", "flexibleRightMargin"]),
        true,
    ));
    cases.push(mask(frame(1, 2, 3, 4), json!(["flexibleWidth"]), false));
    for axis in ["up", "down", ""] {
        let mut facts = vec![
            fact("AppKit.NSView.frame", frame(0, 10, 20, 30)),
            fact("AppKit.NSView.autoresizingMask", json!(["minYMargin"])),
        ];
        for f in &mut facts {
            f["platform"] = json!("macOS");
            f["container"] = json!({"width":100,"height":100});
            if !axis.is_empty() {
                f["yAxis"] = json!(axis)
            }
        }
        cases.push(convert(facts))
    }
    let rows = run(cases);
    for (i, (_, expected)) in measured.iter().enumerate() {
        for (key, want) in ["left", "width"].into_iter().zip(expected) {
            let v = solved(&rows[i], key);
            assert!((-0.001..0.5).contains(&(v - want)), "{i} {key} {v}")
        }
        assert!(property(&rows[i], "width").is_null());
    }
    for i in [5, 6] {
        assert_eq!(rows[i]["unresolvedStyle"].as_array().map(Vec::len), Some(1))
    }
    assert_eq!(property(&rows[5], "left"), 0);
    assert_eq!(property(&rows[6], "width"), 3);
    assert_eq!(solved(&rows[7], "top"), 60.);
    assert_eq!(solved(&rows[8], "top"), 110.);
    assert!(
        !rows[9]["unresolvedStyle"][0]["reason"]
            .as_str()
            .expect("reason")
            .is_empty()
    )
}
const VFL: &str = "UIKit.NSLayoutConstraint.constraints(withVisualFormat:options:metrics:views:)";
fn format_rule(pattern: &str, views: V, opts: V) -> V {
    fact(
        VFL,
        json!({"format":{"value":pattern},"opts":{"value":opts},"metrics":{"value":{"gap":7}},"views":{"value":views}}),
    )
}
#[test]
fn visual_formats_move_to_their_named_children() {
    let h = "H:|-12-[a(80)]-[b(>=50@700)]";
    let parent = format_rule("H:|-4-[a]-[b(20)]|", json!({"a":"#a","b":"#b"}), json!([]));
    let rows = run(vec![
        convert(vec![format_rule(
            h,
            json!({"a":"self","b":"#b"}),
            json!([]),
        )]),
        convert(vec![format_rule(
            h,
            json!({"a":"#a","b":"self"}),
            json!([]),
        )]),
        convert(vec![format_rule(
            "V:[a]-gap-[b(a)]",
            json!({"a":"#a","b":"self"}),
            json!([{"api":"UIKit.NSLayoutConstraint.FormatOptions.alignAllLeading"}]),
        )]),
        convert(vec![format_rule("H:|-[a]", json!({"a":"self"}), json!([]))]),
        json!(["@geometry.withOwnConstraints",[{"id":"box","facts":[parent],"children":[{"id":"a","facts":[]},{"id":"b"},{"id":"c"}]}]]),
    ]);
    assert_eq!(edges(&rows[0]), "start = parent.start + 12, width = 80");
    assert_eq!(edges(&rows[1]), "start = #a.end + 8, width >= 50 @700");
    assert_eq!(edges(&rows[2]), "top = #a.bottom + 7, height = #a.height");
    assert_eq!(rows[3]["unresolvedStyle"].as_array().map(Vec::len), Some(1));
    let mut cases: Vec<_> = rows[4]["children"]
        .as_array()
        .expect("views")
        .iter()
        .map(|v| convert(v["facts"].as_array().expect("facts").clone()))
        .collect();
    let mut facts = vec![fact("UIKit.UIView.frame", frame(1, 2, 3, 4))];
    facts.extend(rows[4]["facts"].as_array().expect("facts").clone());
    cases.push(convert(facts));
    let owned = run(cases);
    assert_eq!(edges(&owned[0]), "start = parent.start + 4");
    assert_eq!(
        edges(&owned[1]),
        "start = #a.end + 8, end = parent.end, width = 20"
    );
    assert!(property(&owned[2], "edgeConstraint").is_null());
    assert_eq!(property(&owned[3], "width"), 3)
}

#[test]
fn layer_anchor_and_keyboard_rules_keep_unconstrained_dimensions() {
    let layer = |attr: &str, c: i32, scale: bool| {
        let suffix = if scale { "scale:" } else { "" };
        let mut args = json!({"attr":{"value":{"api":format!("QuartzCore.CAConstraintAttribute.{attr}")}},"srcId":{"value":"superlayer"},"srcAttr":{"value":{"api":format!("QuartzCore.CAConstraintAttribute.{attr}")}},"c":dp(c)});
        if scale {
            args["m"] = json!({"value":0.5})
        }
        json!({"api":format!("QuartzCore.CAConstraint.init(attribute:relativeTo:attribute:{suffix}offset:)"),"args":args})
    };
    let mut layers = vec![
        fact("QuartzCore.CALayer.frame", frame(1, 2, 30, 20)),
        fact(
            "QuartzCore.CALayer.constraints",
            json!([
                layer("minX", 5, false),
                layer("maxY", -4, false),
                layer("width", -10, true)
            ]),
        ),
    ];
    for f in &mut layers {
        f["platform"] = json!("macOS");
        f["yAxis"] = json!("up")
    }
    let anchor = |owner: &str, name: &str, item: V| json!({"value":{"api":format!("UIKit.{owner}.{name}Anchor"),"args":{"self":{"value":item}}}});
    let safe = json!({"item":"superview","guide":"safeAreaLayoutGuide","insets":{"top":dp(20),"left":dp(0),"bottom":dp(10),"right":dp(0)}});
    let list = json!([
    {"api":"UIKit.NSLayoutAnchor.constraint(equalTo:constant:)","args":{"self":anchor("UIView","top",json!("self")),"anchor":anchor("UILayoutGuide","top",safe),"c":dp(6)}},
    {"api":"UIKit.NSLayoutDimension.constraint(equalToConstant:)","args":{"self":anchor("UIView","height",json!("self")),"c":dp(44)}},
    {"api":"UIKit.NSLayoutAnchor.constraint(equalTo:)","args":{"self":anchor("UIView","top",json!("#other")),"anchor":anchor("UIView","bottom",json!("self"))}}
    ]);
    let tracking = |relation: &str, edge: &str| {
        let path = format!("UIKit.UITrackingLayoutGuide.setConstraints(_:activeWhen{relation}:)");
        let constraint = json!({"api":"UIKit.NSLayoutConstraint.init(item:attribute:relatedBy:toItem:attribute:multiplier:constant:)","args":{"view1":{"value":"self"},"attr1":{"value":"bottom"},"relation":{"value":"equal"},"view2":{"value":"superview"},"attr2":{"value":"bottom"},"multiplier":{"value":1},"c":dp(-9)}});
        convert(vec![fact(
            &path,
            json!({"trackingConstraints":{"value":[constraint]},"edge":{"value":edge}}),
        )])
    };
    let rows = run(vec![
        convert(layers),
        convert(vec![fact(
            "UIKit.UIView.addConstraints(_:)",
            json!({"constraints":{"value":list}}),
        )]),
        tracking("NearEdge", "bottom"),
        tracking("NearEdge", "top"),
        tracking("AwayFrom", "top"),
    ]);
    assert_eq!(
        edges(&rows[0]),
        "left = parent.left + 5, top = parent.top + 4, width = parent.width * 0.5 - 10, height = 20"
    );
    assert_eq!(edges(&rows[1]), "top = parent.top + 26, height = 44");
    for i in [2, 4] {
        assert_eq!(edges(&rows[i]), "bottom = parent.bottom - 9")
    }
    assert!(property(&rows[3], "edgeConstraint").is_null())
}

#[test]
fn gravity_reverses_horizontal_edges_and_keeps_a_bar_button_in_the_bar() {
    let elements = json!([
 {"tag":"androidx.coordinatorlayout.widget.CoordinatorLayout","attributes":{}},
 {"parent":0,"literals":{"id":"@+id/base"},"attributes":{},"facts":[{"path":"R.attr.layout_width","value":"wrap_content","from":"base"}]},
 {"parent":0,"literals":{"layout_gravity":"start|bottom"},"attributes":{"http://schemas.android.com/apk/res-auto layout_anchor":"@pkg:id/base"},"facts":[{"path":"R.attr.layout_width","value":"wrap_content","from":"button"}]}]);
    let rows = run(vec![
        json!(["anchorBindings", [elements, "rtl", []]]),
        json!(["anchorBindings", [elements, "ltr", []]]),
        json!(["anchorBindings", [elements, null, []]]),
        json!([
            "anchorBindings",
            [
                elements,
                "ltr",
                [
                    null,
                    "com.google.android.material.bottomappbar.BottomAppBar",
                    "com.google.android.material.floatingactionbutton.FloatingActionButton"
                ]
            ]
        ]),
    ]);
    for (i, (edge, side)) in [("left", "right"), ("right", "left")].iter().enumerate() {
        assert_eq!(
            rows[i][0][0],
            json!([2,{"from":"button","text":format!("{edge} = #base.{side} @500, left >= parent.left, right <= parent.right, top = #base.top @500, top >= parent.top, bottom <= parent.bottom")}])
        );
        assert_eq!(
            rows[i][0][1],
            json!([1,{"from":"base","text":format!("{side} = parent.{side}, top = parent.top")}])
        )
    }
    assert_eq!(
        rows[2][0][0][1]["reason"],
        "Its place at the anchor needs the text direction, and margins in dp"
    );
    assert_eq!(rows[3], json!([[], [[2, 1]]]))
}
