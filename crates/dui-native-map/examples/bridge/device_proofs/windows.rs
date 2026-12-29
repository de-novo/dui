//! Exercise window content through live host identity and installed SDK rules.
use super::*;
#[test]
fn frame_routes_facts_and_leaves_plain_views_untouched() {
    let view = |args: V| json!(["pictureFrame",[{"type":"AppKit.NSImageView","id":"photo","arguments":args,"facts":[{"path":"AppKit.NSView.frame","value":1},{"path":"AppKit.NSImageView.imageScaling","value":"scaleNone"}]}]]);
    let rows = run(vec![
        view(json!({"image":"photo.png","imageFrameStyle":".photo"})),
        view(json!({})),
        view(json!({"imageFrameStyle":".none"})),
        view(
            json!({"cell":{"type":"AppKit.NSImageCell","arguments":{"imageFrameStyle":"groove"}}}),
        ),
    ]);
    let frame = &rows[0]["result"];
    assert_eq!(frame["id"], "photo");
    assert_eq!(
        frame["control"],
        json!({"kind":"image-view","variant":"photo"})
    );
    assert_eq!(
        frame["facts"],
        json!([{"path":"AppKit.NSView.frame","value":1}])
    );
    let icon = &frame["slots"]["icon"][0];
    assert_eq!(icon["arguments"], json!({"image":"photo.png"}));
    assert_eq!(
        icon["facts"],
        json!([{"path":"AppKit.NSImageView.imageScaling","value":"scaleNone"}])
    );
    assert_eq!(rows[1]["same"], true);
    assert_eq!(rows[2]["same"], true);
    assert_eq!(rows[3]["result"]["control"]["variant"], "groove")
}
#[test]
fn detents_resolve_only_comparable_sizes_and_known_background_limits() {
    let size = |v: V, opts: V| {
        let mut options = opts;
        options["fractions"] = json!({"medium":0.56,"large":1});
        json!(["sheetNumbers", [v, options]])
    };
    let fixed = |h| json!({"type":"height(_:)","arguments":{"_":h}});
    let medium = json!(["medium"]);
    let rows = run(vec![
        size(
            json!(["large", "SwiftUI.PresentationDetent.medium"]),
            json!({}),
        ),
        size(json!([fixed(300), fixed(200), "large"]), json!({})),
        size(json!(["medium", "large"]), json!({"chosen":"large"})),
        size(
            json!([{"type":"UIKit.UISheetPresentationController.Detent.medium()"}]),
            json!({}),
        ),
        size(json!([fixed(300), "medium"]), json!({})),
        size(
            json!([{"type":"SwiftUI.PresentationDetent.custom(_:)","arguments":{"_":"Bar"}}]),
            json!({}),
        ),
        size(json!([]), json!({})),
        size(medium.clone(), json!({"bright":"enabled"})),
        size(
            medium.clone(),
            json!({"bright":{"type":"SwiftUI.PresentationBackgroundInteraction.enabled(upThrough:)","arguments":{"upThrough":"medium"}}}),
        ),
        size(json!(["large"]), json!({"bright":"medium"})),
        size(medium, json!({"bright":"disabled"})),
    ]);
    for i in [0, 3, 10] {
        assert_eq!(rows[i], json!({"fraction":0.56}))
    }
    assert_eq!(rows[1], json!({"height":200}));
    for i in [2, 9] {
        assert_eq!(rows[i], json!({}))
    }
    for row in &rows[4..7] {
        assert_eq!(row, &json!({"$undefined":true}))
    }
    for i in [7, 8] {
        assert_eq!(rows[i], json!({"fraction":0.56,"undimmed":1}))
    }
}
#[test]
fn presented_sheet_uses_content_modifiers_and_native_page_coverage() {
    let sheet = |mods: V| {
        let content = json!({"type":"SwiftUICore.Text","arguments":{"_":"In"},"modifiers":mods});
        json!(["convertWidget",["ios",{"type":"SwiftUICore.Text","arguments":{"_":"Page"},"modifiers":[{"name":"sheet","arguments":{"isPresented":true,"content":content}}]}]])
    };
    let rows = run(vec![
        sheet(json!([])),
        sheet(json!([
        {"name":"presentationDetents","arguments":{"_":["medium","large"]}},
        {"name":"presentationDragIndicator","arguments":{"_":"visible"}},
        {"name":"presentationCornerRadius","arguments":{"_":20}},
        {"name":"presentationBackgroundInteraction","arguments":{"_":"enabled"}},
        {"name":"presentationBackground","arguments":{"_":"#0000ff"}}
        ])),
        json!(["convertWidget",["ios",{"type":"UIKit.UISheetPresentationController","arguments":{"detents":["medium"],"prefersGrabberVisible":true,"preferredCornerRadius":10}}]]),
    ]);
    let page = |i: usize| {
        &rows[i]["content"]
            .as_array()
            .expect("content")
            .last()
            .expect("sheet")["content"][0]
    };
    assert!(page(0)["control"].get("numbers").is_none());
    assert_eq!(
        page(1)["control"]["numbers"],
        json!({"fraction":0.56,"undimmed":1,"grabber":1,"corner":20})
    );
    assert_eq!(
        page(1)["slots"]["background"][0]["style"]["background"],
        "#0000ff"
    );
    assert!(page(1).get("open").is_none());
    assert_eq!(
        rows[2]["control"]["numbers"],
        json!({"full":1,"fraction":0.56,"grabber":1,"corner":10})
    )
}
#[test]
fn legacy_knob_proportions_follow_visible_bars() {
    fn bars(node: &V, out: &mut [Option<f64>; 2]) {
        if node["type"] == "AppKit.NSScroller" {
            let args = &node["arguments"];
            out[usize::from(args["isAcross"] == true)] =
                Some(args["knobProportion"].as_f64().unwrap_or_default());
        } else if let Some(children) = node["children"].as_array() {
            for child in children {
                bars(child, out)
            }
        }
    }
    let view = |size: [i32; 2], across: bool, hides: bool, style: &str| {
        let rule = json!({"scrollers":{"down":"down","across":"across","hides":"hides","frame":"frame","document":"document"}});
        json!(["windowScroll",[style,rule,{"frame":[200,120],"document":{"arguments":{"frame":size}},"down":true,"across":across,"hides":hides}]])
    };
    let rows = run(vec![
        view([100, 300], false, false, ".legacy"),
        view([100, 60], false, false, ".legacy"),
        view([400, 300], true, false, ".legacy"),
        view([100, 115], true, false, ".legacy"),
        view([100, 60], true, true, ".legacy"),
        view([100, 115], true, true, ".legacy"),
        view([100, 300], true, true, ".legacy"),
        view([400, 300], true, true, ".legacy"),
        view([400, 300], true, false, ".overlay"),
    ]);
    let both = [Some(103. / 300.), Some(183. / 400.)];
    for (row, expected) in rows.iter().zip([
        [Some(0.4), None],
        [Some(0.), None],
        both,
        [Some(103. / 115.), Some(0.)],
        [None, None],
        [None, None],
        [Some(0.4), None],
        both,
        [None, None],
    ]) {
        let mut seen = [None, None];
        bars(row, &mut seen);
        assert_eq!(seen, expected)
    }
}

#[test]
fn localized_pages_keep_empty_rows_arrows_and_only_offered_widths() {
    let row = |text: &str| {
        node(
            "material.DataRow",
            json!({"cells":[node("material.DataCell",json!({"child":text}))]}),
        )
    };
    let page =
        |source: V, given: V, locale: &str| json!(["tablePage",[source,given,{"locale":locale}]]);
    let middle = json!({"rowCount":5,"rows":[row("c"),row("d")]});
    let last = json!({"rowCount":3,"rows":[row("c")]});
    let opts = json!({"rowsPerPage":2,"initialFirstRowIndex":2,"onRowsPerPageChanged":"f"});
    let sizes = json!({"onRowsPerPageChanged":"f"});
    let rows = run(vec![
        json!(["tablePage", [middle, opts, {}]]),
        page(middle.clone(), opts.clone(), "de"),
        page(
            json!({"rowCount":5,"isRowCountApproximate":true,"rows":[row("c"),row("d")]}),
            opts,
            "ko",
        ),
        page(
            last.clone(),
            json!({"rowsPerPage":2,"initialFirstRowIndex":2}),
            "en",
        ),
        page(
            last,
            json!({"rowsPerPage":2,"initialFirstRowIndex":2,"showEmptyRows":false}),
            "en",
        ),
        page(
            json!({"rowCount":2,"isRowCountApproximate":true}),
            json!({"rowsPerPage":2}),
            "en",
        ),
        page(json!({"rowCount":120}), sizes.clone(), "en"),
        page(json!({"rowCount":60}), sizes, "en"),
        page(
            json!({"rowCount":120}),
            json!({"onRowsPerPageChanged":"f","availableRowsPerPage":[10,25]}),
            "en",
        ),
        page(json!({"rows":[]}), json!({}), "en"),
        page(
            json!({"rowCount":5}),
            json!({"initialFirstRowIndex":1,"rowsPerPage":2}),
            "en",
        ),
        page(middle, json!({"rowsPerPage":1}), "en"),
    ]);
    let slots = |i: usize| &rows[i]["found"]["slots"];
    assert_eq!(rows[0]["found"]["numbers"], json!({"lines-below":1}));
    assert_eq!(slots(0)["page-size"], json!(["2"]));
    assert!(slots(0).get("page-size-label").is_none());
    assert_eq!(slots(0)["content"][0]["content"][0], "c");
    assert_eq!(slots(0)["content"][1]["content"][0], "d");
    for (i, words) in [
        "3–4 of 5",
        "3–4 von 5",
        "약 5행 중 3~4행",
        "3–3 of 3",
        "3–3 of 3",
        "1–2 of about 2",
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(slots(i)["page-range"][0], words)
    }
    assert_eq!(slots(1)["page-size-label"][0], "Zeilen pro Seite:");
    assert_eq!(slots(2)["page-size-label"][0], "페이지당 행 수:");
    for i in [3, 4] {
        assert_eq!(
            rows[i]["found"]["numbers"],
            json!({"lines-below":1,"at-end":1})
        );
        assert!(slots(i).get("page-size").is_none());
        assert_eq!(slots(i)["content"][0]["content"][0], "c");
    }
    assert_eq!(slots(3)["content"][1]["content"], json!([]));
    assert_eq!(slots(4)["content"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        rows[5]["found"]["numbers"],
        json!({"lines-below":1,"at-start":1})
    );
    for i in [0, 1] {
        assert_eq!(slots(5)["content"][i]["content"], json!([]))
    }
    assert_eq!(slots(6)["page-size-label"][0], "Rows per page:");
    assert_eq!(slots(6)["page-size-widest"][0], "100");
    for i in [7, 8] {
        assert!(slots(i).get("page-size-widest").is_none())
    }
    for entry in &rows[9..] {
        assert_eq!(entry["result"], false)
    }
}
