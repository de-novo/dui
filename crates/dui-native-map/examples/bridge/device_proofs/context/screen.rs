//! Surrounding facts that affect geometry and visibly missing values.
use super::*;
#[test]
fn screen_insets_clipper_and_scroll_margins() {
    let pixels = json!(["dart:ui.FlutterView.padding",{"top":72}]);
    let ratio = json!(["widgets.MediaQueryData.devicePixelRatio", 3]);
    let safe = |around| request(json!([["widgets.SafeArea.top", true]]), around);
    let clip = |arg| request(json!([["widgets.ClipRect.clipper", arg]]), json!([]));
    let margins = |place: &str| json!(["convertCase",[{"platform":"Android","facts":[["R.attr.thumbPosition",place]],"around":[["android.view.View.size",{"width":40,"height":48},{"on":"fastScroll/thumb"}]]}]]);
    let rows = run(vec![
        safe(json!([pixels, ratio])),
        safe(json!([pixels,ratio,["widgets.MediaQueryData.padding",{"top":8}]])),
        safe(json!([pixels])),
        clip(json!({"class":"Wave"})),
        clip(V::Null),
        clip(json!({"result":{"left":0,"top":0,"right":8}})),
        margins("midpoint"),
        margins("inside"),
    ]);
    for (row, expected) in rows.iter().zip([24, 8]) {
        assert_eq!(values(row, "", &["paddingTop"])[0], expected)
    }
    assert!(reason(&rows[2]).contains("MediaQueryData.padding"));
    assert!(reason(&rows[3]).contains("is code of the app"));
    let first = |row: &V| row.get(0).cloned().unwrap_or(json!({"style":[]}));
    assert_eq!(first(&rows[4]), json!({"style":[]}));
    assert_eq!(first(&rows[5])["style"], json!([]));
    for (row, expected) in rows[6..]
        .iter()
        .zip([json!([["marginTop", 24], ["marginBottom", 24]]), json!([])])
    {
        let actual: Vec<_> = row
            .as_array()
            .expect("elements")
            .iter()
            .flat_map(|v| v["style"].as_array().expect("style"))
            .map(|s| json!([s[0], s[1]["value"]]))
            .collect();
        assert_eq!(json!(actual), expected);
    }
}
#[test]
fn inner_stroke_needs_its_own_node() {
    let convert = |dashed: bool| {
        let mut stroke = json!({"lineWidth":dp(4)});
        if dashed {
            stroke["dash"] = json!({"value":[4,2],"unit":"dp"})
        }
        json!(["convertCase",[{"platform":"iOS","facts":[["SwiftUICore.Shape.fill(_:style:)",{"content":{"value":[0,0,255,255]}}],["SwiftUICore.InsettableShape.strokeBorder(_:style:antialiased:)",{"self":{"value":{"api":"SwiftUICore.Rectangle.init()","args":{}}},"content":{"value":[255,0,0,255]},"style":{"value":stroke}}]],"around":[["SwiftUICore.GeometryProxy.size",{"width":80,"height":50}]]}]])
    };
    let rows = run(vec![convert(true), convert(false)]);
    assert_eq!(
        rows[0][0]["open"],
        json!(["The stroke lies inside the filled shape, so it needs a node of its own"])
    );
    assert!(rows[1][0].get("open").is_none());
}
#[test]
fn weighted_items_follow_controller_then_live_scroll() {
    let view = |initial: Option<(&str, i32)>, pixels: Option<i32>, partial: bool, fixed: bool| {
        let mut list = vec![json!([
            "material.CarouselView.scrollDirection",
            "horizontal"
        ])];
        if let Some((key, i)) = initial {
            list.insert(0, json!([format!("material.CarouselController.{key}"), i]))
        }
        let extent = if fixed {
            json!(["material.CarouselView.itemExtent",200,{"unit":"dp"}])
        } else {
            json!(["material.CarouselView.flexWeights", [1, 2, 1]])
        };
        if initial.is_some() {
            list.push(extent)
        } else {
            list.insert(0, extent)
        }
        if partial {
            list.push(json!(["material.CarouselView.consumeMaxWeight", false]))
        }
        let mut around = vec![json!(["widgets.ScrollMetrics.viewportDimension", 400])];
        if let Some(position) = pixels {
            around.push(json!(["widgets.ScrollMetrics.pixels", position]))
        }
        request(json!(list), json!(around))
    };
    let item = Some(("initialItem", 2));
    let rows = run(vec![
        view(None, Some(0), false, false),
        view(None, Some(0), true, false),
        view(None, Some(150), false, false),
        view(item, None, false, false),
        view(item, None, true, false),
        view(Some(("initialItem", 0)), None, true, false),
        view(Some(("leadingItem", 2)), None, false, false),
        view(Some(("leadingItem", 0)), None, false, false),
        view(item, None, false, true),
        view(item, Some(0), false, false),
    ]);
    let lengths = |row: &V| {
        row.as_array()
            .expect("parts")
            .iter()
            .filter_map(|v| {
                let property = v["style"]
                    .as_array()?
                    .iter()
                    .find(|p| p[0] == "paddingStart" || p[0] == "width")?;
                let width = &property[1]["value"];
                (width.as_f64()? != 0.)
                    .then(|| json!([v["on"].as_str().unwrap_or("before"), width]))
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        json!(lengths(&rows[0])),
        json!([["before", 100], ["item-1", 200], ["item-2", 100]])
    );
    assert_eq!(
        json!(lengths(&rows[1])),
        json!([["item-1", 100], ["item-2", 200], ["item-3", 100]])
    );
    assert_eq!(
        json!(lengths(&rows[2])),
        json!([
            ["item-1", 50],
            ["item-2", 150],
            ["item-3", 150],
            ["item-4", 50]
        ])
    );
    for (i, names) in [
        (3, vec![2, 3, 4]),
        (4, vec![2, 3, 4]),
        (5, vec![1, 2, 3]),
        (6, vec![3, 4, 5]),
        (8, vec![3, 4]),
        (9, vec![1, 2]),
    ] {
        assert!(rows[i][0].get("open").is_none());
        let items: Vec<_> = rows[i]
            .as_array()
            .expect("parts")
            .iter()
            .skip(1)
            .filter_map(|p| p["on"].as_str())
            .filter(|s| s.starts_with("item-"))
            .collect();
        assert_eq!(
            items,
            names
                .iter()
                .map(|n| format!("item-{n}"))
                .collect::<Vec<_>>()
        );
    }
    assert!(rows[7][0].get("open").is_some());
}
