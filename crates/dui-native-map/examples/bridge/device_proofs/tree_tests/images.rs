//! State-dependent pictures, page indicators and tick placement.
use super::*;
fn name(v: &V) -> &V {
    if let Some(symbol) = v.get("symbol") {
        return symbol;
    }
    if let Some(last) = v["content"].as_array().and_then(|v| v.last()) {
        return name(last);
    }
    &v["control"]["kind"]
}
#[test]
fn page_images_prefer_last_matching_assignment() {
    let icon = |s: &str| ui("UIImage", json!({"systemName":s}));
    let pages = |mut values: V, calls: V| {
        values["numberOfPages"] = json!(3);
        values["currentPage"] = json!(1);
        called(ui("UIPageControl", values), calls)
    };
    let set = |current: bool, page: i32, image: V| json!({"name":if current{"setCurrentPageIndicatorImage(_:forPage:)"}else{"setIndicatorImage(_:forPage:)"},"arguments":{"_":image,"forPage":page}});
    let all = json!({"preferredIndicatorImage":icon("star")});
    let rows = ios(vec![
        pages(all.clone(), json!([])),
        pages(
            json!({"preferredIndicatorImage":icon("star"),"preferredCurrentPageIndicatorImage":icon("house")}),
            json!([]),
        ),
        pages(json!({}), json!([set(false, 0, icon("star"))])),
        pages(
            json!({"preferredCurrentPageIndicatorImage":icon("house")}),
            json!([]),
        ),
        pages(
            all.clone(),
            json!([
                set(false, 1, icon("moon")),
                set(true, 1, icon("sun")),
                set(true, 2, icon("cloud"))
            ]),
        ),
        pages(
            json!({}),
            json!([set(false, 0, icon("star")), set(false, 0, V::Null)]),
        ),
        ui("UIPageControl", all),
    ]);
    for (i, expected) in [
        ["star", "star", "star"],
        ["star", "house", "star"],
        ["star", "page-dot", "page-dot"],
        ["page-dot", "house", "page-dot"],
        ["star", "sun", "star"],
    ]
    .iter()
    .enumerate()
    {
        let actual = rows[i]["content"]
            .as_array()
            .expect("pages")
            .iter()
            .map(name)
            .collect::<Vec<_>>();
        assert_eq!(json!(actual), json!(expected))
    }
    assert!(rows[5].get("content").is_none());
    check_open(&rows[6], "preferredIndicatorImage")
}
#[test]
fn ticks_need_an_explicit_closure_and_divisible_range() {
    let tick = json!([node("SwiftUI.SliderTick", json!({"_":0}))]);
    let slider = |mut values: V| {
        values["in"] = json!([0, 10]);
        values["value"] = json!(3);
        node("SwiftUI.Slider", values)
    };
    let rows = ios(vec![
        slider(json!({"step":2})),
        slider(json!({"step":2,"tick":tick})),
        slider(json!({"step":2,"tick":[]})),
        slider(json!({"step":3,"tick":tick})),
        slider(json!({"tick":tick})),
    ]);
    for row in &rows[..3] {
        assert!(row.get("open").is_none())
    }
    assert!(rows[0]["control"]["numbers"].get("tickMarks").is_none());
    for row in &rows[1..3] {
        assert_eq!(row["control"]["numbers"]["tickMarks"], 6)
    }
    for row in &rows[3..] {
        check_open(row, "tick")
    }
}
fn names(row: &V) -> V {
    let mut out = json!({});
    if let Some(slots) = row["slots"].as_object() {
        for (k, v) in slots {
            out[k] = v[0]["image"].clone()
        }
    }
    out
}
#[test]
fn part_images_match_state_metrics_and_owner() {
    let image = |name: &str| ui("UIImage", json!({"named":name}));
    let track = |kind: &str, key: &str, state: &str| json!({"name":format!("set{kind}Image(_:for:)"),"arguments":{"_":image(key),"for":state}});
    let slider = called(
        ui("UISlider", json!({"value":0.4})),
        json!([
            track("MinimumTrack", "Start", "normal"),
            track("Thumb", "Thumb", "normal"),
            track("Thumb", "Pressed", "highlighted")
        ]),
    );
    let set = |value: V, state: &str| json!({"name":"setBackgroundImage(_:for:barMetrics:)","arguments":{"_":value,"for":state,"barMetrics":"default"}});
    let segments = |calls| called(ui("UISegmentedControl", json!({"items":["A","B"]})), calls);
    let plain = set(image("Plain"), "normal");
    let divided = |picture| {
        segments(
            json!([{"name":"setDividerImage(_:forLeftSegmentState:rightSegmentState:barMetrics:)","arguments":{"_":picture,"forLeftSegmentState":"normal","rightSegmentState":"normal","barMetrics":"default"}}]),
        )
    };
    let rows = ios(vec![
        slider,
        segments(json!([])),
        segments(json!([plain, set(image("Chosen"), "selected")])),
        segments(json!([plain, set(image("Later"), "normal")])),
        segments(json!([plain, set(V::Null, "normal")])),
        divided(ui(
            "UIImage",
            json!({"named":"Line","size":{"width":6,"height":20}}),
        )),
        divided(image("Line")),
        called(
            ui("UISearchBar", json!({})),
            json!([set(image("Bar"), "any")]),
        ),
    ]);
    assert_eq!(
        names(&rows[0]),
        json!({"start-track":"Start","thumb":"Thumb"})
    );
    assert_eq!(rows[0]["slots"]["start-track"][0]["style"]["width"], 100);
    let mut expected = names(&rows[1]);
    assert_eq!(names(&rows[4]), expected);
    expected["segment-background"] = json!("Later");
    assert_eq!(names(&rows[3]), expected);
    expected["segment-background"] = json!("Plain");
    expected["segment-background-selected"] = json!("Chosen");
    assert_eq!(names(&rows[2]), expected);
    assert_eq!(rows[5]["control"]["numbers"]["divider"], 6);
    check_open(&rows[6], "dividerImage");
    assert_eq!(names(&rows[7]), json!({"bar-background":"Bar"}));
    assert!(rows[7].get("unread").is_none())
}
