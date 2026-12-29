//! Exercise public control conversion with the original source positions.
use super::*;
fn tree(platform: &str, kind: &str, args: V) -> V {
    let mut widget = node(kind, args);
    widget["platform"] = json!(platform);
    widget["location"] = json!({"file":"app","line":1,"column":1});
    json!(["controlTree",[widget,{"$callback":{"style":[],"unresolvedStyle":[]}}]])
}
fn prop<'a>(node: &'a V, key: &str) -> Option<&'a V> {
    node["style"]
        .as_array()?
        .iter()
        .find(|item| item["property"] == key)
        .map(|item| &item["value"])
}
fn style<'a>(node: &'a V, key: &str) -> &'a V {
    prop(node, key).expect("style")
}
fn reported(v: &V) -> Vec<&str> {
    v["unresolvedStyle"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| r["reason"].as_str().expect("reason"))
        .collect()
}
#[test]
fn swipes_preserve_layers_direction_and_unknown_progress() {
    let swipe = |state: V, rtl: bool| {
        let mut args = json!({"state":node("SwipeToDismissBoxState",state),"backgroundContent":"Delete","content":"Mail"});
        if rtl {
            args["layoutDirection"] = json!("LayoutDirection.Rtl")
        }
        tree("compose", "SwipeToDismissBox", args)
    };
    let rows = run(vec![
        swipe(json!({}), false),
        swipe(
            json!({"currentValue":"SwipeToDismissBoxValue.StartToEnd"}),
            false,
        ),
        swipe(
            json!({"initialValue":"SwipeToDismissBoxValue.EndToStart"}),
            false,
        ),
        swipe(
            json!({"targetValue":"SwipeToDismissBoxValue.EndToStart","progress":0.25}),
            false,
        ),
        swipe(json!({"currentValue":"StartToEnd"}), true),
        swipe(
            json!({"targetValue":"SwipeToDismissBoxValue.EndToStart"}),
            false,
        ),
    ]);
    let content = |i: usize| {
        rows[i]["children"]
            .as_array()
            .expect("layers")
            .last()
            .expect("row")
    };
    assert!(rows[0]["children"][0].to_string().contains("Delete"));
    assert!(content(0).to_string().contains("Mail"));
    assert!(prop(content(0), "left").is_none());
    for (i, n) in [(1, 100), (2, -100), (3, -25)] {
        assert_eq!(style(content(i), "left")["value"], n)
    }
    assert_eq!(style(content(4), "right")["value"], 100);
    assert!(reported(&rows[5])[0].contains("backgroundContent"))
}
#[test]
fn pull_clipping_and_sheet_visibility_use_current_state() {
    let state = |n: f64| node("PullToRefreshState", json!({"distanceFraction":n}));
    let disc = |args| tree("compose", "PullToRefreshDefaults.IndicatorBox", args);
    let sheet = |key: &str| {
        tree(
            "compose",
            "ModalBottomSheet",
            json!({"content":"a","sheetState":node("SheetState",json!({(key):"SheetValue.Hidden"}))}),
        )
    };
    let rows = run(vec![
        disc(json!({"content":"·","isRefreshing":true})),
        disc(json!({"content":"·","isRefreshing":false,"state":state(0.25)})),
        disc(json!({"content":"·","isRefreshing":false})),
        tree(
            "compose",
            "PullToRefreshBox",
            json!({"isRefreshing":false,"content":"a","state":state(0.5)}),
        ),
        tree(
            "compose",
            "PullToRefreshBox",
            json!({"isRefreshing":true,"content":"a"}),
        ),
        sheet("initialValue"),
        sheet("currentValue"),
    ]);
    for (i, n) in [(0, 40), (1, -20)] {
        assert_eq!(
            style(&rows[i], "transform")["operations"][0]["translate"]["y"]["value"],
            n
        )
    }
    assert!(prop(&rows[0], "clipShape").is_none());
    for (i, n) in [(1, 20), (2, 40)] {
        assert_eq!(
            style(&rows[i], "clipShape")["clips"][0]["shape"]["inset"]["top"]["value"],
            n
        )
    }
    assert_eq!(style(&rows[1], "elevation")["value"], 3);
    assert!(prop(&rows[2], "elevation").is_none());
    assert!(reported(&rows[3])[0].contains("distanceFraction"));
    assert!(reported(&rows[4]).is_empty());
    assert!(prop(&rows[5], "display").is_none());
    assert_eq!(style(&rows[6], "display")["value"], "none");
    assert!(reported(&rows[6]).is_empty())
}
#[test]
fn long_titles_fall_back_to_back() {
    let bar = |name: &str, title: &str| tree("flutter", name, json!({"previousPageTitle":title}));
    let nav = "cupertino.CupertinoNavigationBar";
    let rows = run(vec![
        bar(nav, "Twelve chars"),
        bar(nav, "Thirteen char"),
        bar(
            "cupertino.CupertinoNavigationBarBackButton",
            "Thirteen char",
        ),
    ]);
    assert!(rows[0].to_string().contains("Twelve chars"));
    for row in &rows[1..] {
        assert!(row.to_string().contains("\"Back\""))
    }
    assert!(!rows[1].to_string().contains("Thirteen"))
}
fn slot<'a>(v: &'a V, key: &str) -> Vec<&'a V> {
    v["control"]["slots"][key]
        .as_array()
        .into_iter()
        .flatten()
        .map(|id| {
            v["children"]
                .as_array()
                .expect("children")
                .iter()
                .find(|child| child["id"] == *id)
                .expect("slot content")
        })
        .collect()
}
#[test]
fn share_preview_width_boundary_and_omissions() {
    let picture = |w| {
        node(
            "SwiftUICore.Image",
            json!({"_":"mark","size":{"width":w,"height":20}}),
        )
    };
    let plain = node("SwiftUICore.Image", json!({"_":"mark"}));
    let link = |mut details: V, shown: bool| {
        details["_"] = json!("Title");
        let mut args = json!({"item":"Hello","preview":node("SwiftUI.SharePreview",details)});
        if shown {
            args["isPresented"] = json!(true)
        }
        let mut request = tree("ios", "SwiftUI.ShareLink", args);
        request[1][0]["location"]["file"] = json!("a.swift");
        request
    };
    let rows = run(vec![
        link(json!({"icon":picture(63)}), true),
        link(json!({"icon":picture(64)}), true),
        link(json!({"image":plain,"icon":picture(20)}), true),
        link(json!({"image":plain}), false),
        link(json!({}), true),
        link(json!({"icon":plain}), true),
    ]);
    let sheet = |i: usize| {
        rows[i]["children"]
            .as_array()
            .expect("children")
            .iter()
            .find(|v| v["tag"] == "overlay")
            .map(|v| &v["children"][0])
    };
    let width = |i| style(slot(sheet(i).expect("sheet"), "image")[0], "width");
    assert_eq!(width(0)["value"], 32);
    assert_eq!(width(1)["value"], 100);
    assert_eq!(width(2)["unit"], "percent");
    for i in 3..6 {
        assert!(sheet(i).is_none())
    }
    for row in &rows[4..] {
        assert!(reported(row)[0].contains("preview"))
    }
}
fn omitted(v: &V) -> Vec<String> {
    let mut out = v["control"]["numbers"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect::<Vec<_>>();
    out.sort();
    out
}
#[test]
fn window_buttons_use_the_requested_side_and_header_override() {
    let buttons = |side: &str, layout: V| {
        let mut v = tree(
            "gtk",
            "GtkWindowControls",
            json!({"side":side,"decoration-layout":layout}),
        );
        v[1][1] = json!({"$callback":{}});
        v
    };
    let header = |mut args: V| {
        args["title-widget"] = node("GtkLabel", json!({"label":"Inbox"}));
        let mut v = tree("gtk", "GtkHeaderBar", args);
        v[1][0]["environment"] = json!({"gtk-decoration-layout":"menu:close"});
        v[1][1] = json!({"$callback":{}});
        v
    };
    let rows = run(vec![
        buttons("end", json!("menu:minimize,maximize,close")),
        buttons("end", json!("close:minimize")),
        buttons("GTK_PACK_START", json!("close:minimize")),
        buttons("end", json!(":close,minimize")),
        buttons("start", json!("icon:close")),
        buttons("end", json!(3)),
        header(json!({})),
        header(json!({"decoration-layout":"minimize:"})),
        header(json!({"show-title-buttons":false})),
    ]);
    assert!(omitted(&rows[0]).is_empty());
    assert_eq!(omitted(&rows[1]), ["without-close", "without-maximize"]);
    assert_eq!(omitted(&rows[2]), ["without-maximize", "without-minimize"]);
    for row in &rows[3..6] {
        assert_eq!(reported(row).len(), 1)
    }
    for (i, key) in [
        (6, "leading"),
        (7, "trailing"),
        (8, "leading"),
        (8, "trailing"),
    ] {
        assert!(slot(&rows[i], key).is_empty())
    }
    for (i, key, expected) in [(6, "trailing", 2), (7, "leading", 1)] {
        let side = slot(&rows[i], key);
        assert_eq!(side.len(), 1);
        assert_eq!(side[0]["tag"], "GtkWindowControls");
        assert_eq!(omitted(side[0]), omitted(&rows[expected]))
    }
}
fn converted(mut widget: V, platform: &str) -> V {
    widget["location"] = json!({"file":"List.swift","line":1,"column":1});
    widget["platform"] = json!(platform);
    json!(["controlTree",[widget,{"$callback":{}}]])
}
fn values(node: &V) -> V {
    let mut style = json!({});
    for row in node["style"].as_array().into_iter().flatten() {
        style[row["property"].as_str().expect("property")] = row["value"]["value"].clone();
    }
    style
}
#[test]
fn identity_targeting_stops_at_nested_scroll_views() {
    let row = |id| json!({"type":"SwiftUICore.Text","arguments":{"_":format!("Row {id}")},"modifiers":[{"name":"id","arguments":{"_":id}}]});
    let view = |given: V, content: V| {
        converted(
            json!({"type":"SwiftUI.ScrollView","arguments":{"content":content},"modifiers":[{"name":"scrollPosition","arguments":given}]}),
            "ios",
        )
    };
    let single = |given: V| view(given, json!([row(1)]));
    let rows = run(vec![
        single(json!({"id":7})),
        view(
            json!({"id":2}),
            json!([
                node("SwiftUI.ScrollView", json!({"content":[row(2)]})),
                row(2)
            ]),
        ),
        single(json!({"id":null,"anchor":".center"})),
        single(json!({"id":1,"anchor":".middle"})),
        single(json!({"_":node("SwiftUICore.ScrollPosition",json!({"edge":".middle"}))})),
        single(json!({"_":node("SwiftUICore.ScrollPosition",json!({"page":2}))})),
    ]);
    assert_eq!(
        reported(&rows[0]),
        ["What scrollPosition does to SwiftUI.ScrollView is not converted"]
    );
    assert_eq!(values(&rows[0]["children"][0]), json!({}));
    assert_eq!(values(&rows[1]["children"][0]["children"][0]), json!({}));
    assert_eq!(
        values(&rows[1]["children"][1]),
        json!({"initialScrollTarget":"nearest","scrollSnapAlign":"end end"})
    );
    assert!(reported(&rows[2]).is_empty());
    assert_eq!(values(&rows[2]), json!({}));
    assert_eq!(values(&rows[2]["children"][0]), json!({}));
    for row in &rows[3..] {
        assert_eq!(reported(row).len(), 1)
    }
}
#[test]
fn offsets_include_leading_insets_and_preserve_other_configuration() {
    let scroll = |y: i32, inset: bool| {
        let mut v = node("UIKit.UIScrollView", json!({"contentOffset":{"x":0,"y":y}}));
        if inset {
            v["facts"] = json!([{"path":"UIKit.UIScrollView.contentInset","value":{"top":{"value":20,"unit":"pt"}}}])
        }
        converted(v, "ios")
    };
    let config = node(
        "SwiftUI._ScrollViewConfig",
        json!({"contentOffset":{"x":0,"y":75},"isScrollEnabled":false}),
    );
    let rows = run(vec![
        scroll(-20, true),
        scroll(30, true),
        scroll(-20, false),
        converted(
            node("SwiftUI._ScrollView", json!({"config":config})),
            "macos",
        ),
    ]);
    for (i, y) in [(0, 0), (1, 50), (3, 75)] {
        assert_eq!(
            values(&rows[i]),
            json!({"initialScrollOffsetX":0,"initialScrollOffsetY":y})
        )
    }
    assert_eq!(
        reported(&rows[2]),
        ["What contentOffset does to UIKit.UIScrollView is not converted"]
    );
    assert_eq!(reported(&rows[3]).len(), 1)
}
#[test]
fn a_table_that_scrolls_and_an_image_in_a_frame_convert() {
    let cell = node("UIKit.UITableViewCell", json!({"text":"A"}));
    let table = json!({"contentOffset":{"x":0,"y":20},"subviews":[cell]});
    let image = json!({"image":"photo.png","imageFrameStyle":"photo"});
    let rows = run(vec![
        tree("ios", "UIKit.UITableView", table),
        tree("macos", "AppKit.NSImageView", image),
    ]);
    assert_eq!(rows[0]["control"]["kind"], "list");
    assert_eq!(style(&rows[0], "initialScrollOffsetX")["value"], 0);
    assert_eq!(style(&rows[0], "initialScrollOffsetY")["value"], 20);
    let row = &rows[0]["children"][0];
    assert_eq!(row["control"]["kind"], "list-row");
    assert_eq!(row["children"][0]["parts"][0]["value"], "A");
    let frame = &rows[1]["control"];
    assert_eq!(frame["kind"], "image-view");
    assert_eq!(frame["variant"], "photo");
    let icon = &rows[1]["children"][0];
    assert_eq!(icon["props"]["src"]["value"], "photo.png");
    assert!(reported(&rows[0]).is_empty() && reported(&rows[1]).is_empty());
}
#[test]
fn a_page_with_too_many_empty_rows_is_an_error_and_not_a_shorter_page() {
    let page = |size: u32| {
        let cell = node("material.DataCell", json!({"child":"A"}));
        let row = node("material.DataRow", json!({"cells":[cell]}));
        let column = node("material.DataColumn", json!({"label":"L"}));
        let source = json!({"arguments":{"rowCount":1,"rows":[row]}});
        let table = json!({"columns":[column],"rowsPerPage":size,"source":source});
        let whole = tree("flutter", "material.PaginatedDataTable", table);
        json!(["$call", [null, {"$export":"content-host.controlTree"}, whole[1]]])
    };
    let rows = run(vec![page(3), page(1_000_000)]);
    let shown = rows[0]["value"]["children"].as_array().expect("rows");
    // The names, the row with data, two without, and the text of the page.
    assert_eq!(shown.len(), 5);
    assert_eq!(shown[1]["children"][0]["parts"][0]["value"], "A");
    for row in &shown[2..4] {
        assert_eq!(row["control"]["kind"], "table-row");
        assert!(row.get("children").is_none());
    }
    let failed = &rows[1]["error"];
    assert_eq!(failed["name"], "RangeError");
    assert_eq!(failed["message"], "999999 empty rows are too many");
}
