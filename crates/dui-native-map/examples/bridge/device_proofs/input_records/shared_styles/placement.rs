//! Include unresolved declarations on parts when deciding if an input drew.
use super::*;
fn row(platform: &str, facts: V) -> V {
    convert(list(&facts).iter().map(|f|{
        let mut raw=json!({"platform":platform,"path":f[0],"value":f[1],"from":{"syntax":"inline","text":"test","location":{"file":"test","line":1,"column":1,"start":0,"end":4}}});
        if !f[2].is_null(){raw["direction"]=f[2].clone();}
        raw
    }).collect())
}
fn style(result: &V, open: bool) -> V {
    let mut style = json!({});
    let mut missing = false;
    for node in std::iter::once(result).chain(result["parts"].as_array().into_iter().flatten()) {
        missing |= !list(&node["unresolvedStyle"]).is_empty();
        for decl in list(&node["style"]) {
            let value = &decl["value"];
            style[decl["property"].as_str().expect("property")] = if value["kind"] == "length" {
                json!(format!(
                    "{}{}",
                    value["value"],
                    value["unit"].as_str().expect("unit")
                ))
            } else {
                value
                    .get("operations")
                    .or_else(|| value.get("value"))
                    .unwrap_or(value)
                    .clone()
            };
        }
    }
    assert_eq!(missing, open, "{result}");
    style
}
#[test]
fn pango_tab_units_show_flags_and_qt_shader() {
    let marks = |flags: V| row("GTK", json!([["TextTag.show-spaces", flags]]));
    let results = run(vec![
        row(
            "GTK",
            json!([["Label.tabs",{"positionsInPixels":false,"tabs":[{"alignment":"center","location":65536}]}]]),
        ),
        row("GTK", json!([["TextTag.tabs", null]])),
        marks(json!("none")),
        marks(json!("spaces")),
        marks(json!("line-breaks")),
        marks(json!("ignorables")),
        marks(json!(["ignorables", "line-breaks", "spaces"])),
        marks(json!(["none", "ignorables"])),
        marks(json!(["spaces", "unknown"])),
        row("Qt", json!([["Item.layer.effect", "Component"]])),
        row("Qt", json!([["Item.layer.effect", null]])),
    ]);
    assert_eq!(style(&results[0], false)["tabStops"], "center 64px");
    assert_eq!(style(&results[1], false)["tabStops"], "none");
    for (r, expected) in results[2..7].iter().zip([
        "none",
        "spaces tabs separators",
        "line-breaks",
        "ignorables",
        "spaces tabs separators line-breaks ignorables",
    ]) {
        assert_eq!(style(r, false)["invisibleCharacterMarks"], expected);
    }
    for r in &results[7..9] {
        style(r, true);
    }
    assert_eq!(style(&results[9], false)["shaderEffect"], "layer");
    assert_eq!(style(&results[10], false)["shaderEffect"], "none");
}
fn anchor(side: &str, moved: i32, fallback: Option<i32>) -> V {
    let px = |value: i32| json!({"kind":"dimension","value":value,"unit":"px"});
    let mut base = json!({"kind":"anchor","side":side});
    if let Some(n) = fallback {
        base["fallback"] = px(n);
    }
    let mut terms = vec![base];
    if moved != 0 {
        terms.push(px(moved));
    }
    json!({"kind":"lengthExpression","expression":{"kind":"sum","terms":terms}})
}
#[test]
fn flutter_followers_and_directional_menus() {
    let flutter = |facts| row("Flutter", facts);
    let mut link = json!([
        ["widgets.CompositedTransformFollower.targetAnchor",{"x":0,"y":1}],
        ["widgets.CompositedTransformFollower.followerAnchor",{"x":0,"y":-1}],
        ["widgets.CompositedTransformFollower.offset",{"dx":0,"dy":6}]
    ]);
    let visible = flutter(link.clone());
    link.as_array_mut().expect("facts").push(json!([
        "widgets.CompositedTransformFollower.showWhenUnlinked",
        false
    ]));
    let menu = |direction: V| {
        flutter(json!([["material.MenuAnchor.alignmentOffset",{"dx":8,"dy":4},direction]]))
    };
    let rows = run(vec![
        visible,
        flutter(link),
        menu(json!("ltr")),
        menu(json!("rtl")),
        menu(json!({"$undefined":true})),
        flutter(json!([["material.SubmenuButton.alignmentOffset",{"dx":0,"dy":0},"ltr"]])),
    ]);
    let follower = style(&rows[0], false);
    assert_eq!(follower["left"], anchor("50%", 0, Some(0)));
    assert_eq!(follower["top"], anchor("100%", 6, Some(-6)));
    assert_eq!(follower["placementVisibility"], "always");
    assert_eq!(
        follower["transform"],
        json!([{"translate":{"x":{"value":-50,"unit":"percent"},"y":{"value":0,"unit":"percent"}}}])
    );
    assert_eq!(
        style(&rows[1], false)["placementVisibility"],
        "anchor-valid"
    );
    let ltr = style(&rows[2], false);
    assert_eq!(ltr["left"], anchor("0%", 8, None));
    assert_eq!(ltr["top"], anchor("100%", 4, None));
    assert_eq!(style(&rows[3], false)["right"], anchor("0%", 8, None));
    style(&rows[4], true);
    let sub = style(&rows[5], false);
    assert_eq!(sub["left"], anchor("100%", 0, None));
    assert_eq!(sub["top"], anchor("0%", -8, None));
}
#[test]
fn foreground_badge_tooltip_and_floating_action_placement() {
    let front = "widgets.Container.foregroundDecoration";
    let fab = "material.Scaffold.floatingActionButtonLocation";
    let facts = [
        json!([[front,{"color":{"value":[0,0,0,64]}}]]),
        json!([[front,{"color":{"value":[0,0,0,64]},"borderRadius":{"value":8,"unit":"dp"}}]]),
        json!([["material.Badge.offset",{"dx":4,"dy":-4},"ltr"]]),
        json!([["material.Tooltip.verticalOffset", 24]]),
        json!([[fab, "centerFloat", "ltr"]]),
        json!([[fab, "endDocked", "ltr"]]),
    ];
    let rows = run(facts.into_iter().map(|v| row("Flutter", v)).collect());
    assert_eq!(
        style(&rows[0], false)["foregroundLayers"]["layers"][0]["paint"]["color"],
        "#00000040"
    );
    style(&rows[1], true);
    let badge = style(&rows[2], false);
    let terms = |side: &str| {
        list(&badge[side]["expression"]["terms"])
            .iter()
            .map(|term| format!("{}{}", term["value"], term["unit"].as_str().expect("unit")))
            .collect::<Vec<_>>()
    };
    assert_eq!(terms("left"), ["100percent", "-12px"]);
    assert_eq!(terms("top"), ["0percent", "4px"]);
    assert_eq!(
        style(&rows[3], false)["marginTop"]["expression"]["terms"][0]["value"],
        24
    );
    assert_eq!(style(&rows[4], false)["left"], "50percent");
    style(&rows[5], true);
}
