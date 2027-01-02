use super::*;
fn convert(kind: &str, args: V) -> V {
    json!(["convertWidget", ["android", node(kind, args)]])
}
fn text(s: &str) -> V {
    node("TextView", json!({"text":s}))
}
#[test]
fn included_views_and_complete_dimensions() {
    let root = node(
        "FrameLayout",
        json!({"layout_width":10,"layout_height":20,"layout_margin":4,"padding":2}),
    );
    let layout = |mut args: V| {
        args["layout"] = root.clone();
        json!(["@tree.layout", ["android", node("include", args)]])
    };
    let rows = run(vec![
        convert("include", json!({"layout":text("Hi")})),
        convert("include", json!({"layout":"@layout/row"})),
        convert("ViewStub", json!({"layout":text("Hi")})),
        convert("ViewStub", json!({"layout":text("Hi"),"isInflated":true})),
        layout(json!({"layout_width":50,"layout_gravity":"end"})),
        layout(json!({"layout_width":{"$undefined":true},"layout_height":60})),
        layout(json!({"layout_width":50,"layout_height":60,"visibility":"gone"})),
    ]);
    assert_eq!(rows[0]["tag"], "TextView");
    assert_eq!(
        rows[1]["open"],
        json!(["The views in the layout of include are not among the facts"])
    );
    assert_eq!(rows[2]["style"]["display"], "none");
    assert_eq!(rows[3]["tag"], "TextView");
    for i in [4, 5] {
        assert_eq!(rows[i]["arguments"], root["arguments"])
    }
    assert_eq!(
        rows[6]["arguments"],
        json!({"padding":2,"layout_width":50,"layout_height":60,"visibility":"gone"})
    );
}
#[test]
fn clock_formats_missing_facts_and_elapsed_time() {
    let clock = |args: V| {
        let mut given = json!({"is24HourFormat":false,"time":"2026-12-24T09:05:07"});
        for (k, v) in args.as_object().expect("arguments") {
            given[k] = v.clone()
        }
        convert("TextClock", given)
    };
    let rows = run(vec![
        clock(json!({})),
        clock(json!({"is24HourFormat":true})),
        clock(json!({"format12Hour":"EEEE, d. MMMM yyyy 'at' h:mm a"})),
        clock(json!({"format12Hour":"MM/dd/yy KK''kk"})),
        clock(json!({"format12Hour":null,"format24Hour":"HH.mm.ss"})),
        clock(
            json!({"time":"2026-12-24T23:30:00Z","timeZone":"Asia/Seoul","format12Hour":"E h:mm"}),
        ),
        convert("Chronometer", json!({})),
        convert(
            "Chronometer",
            json!({"elapsed":3725,"format":"Run %s of %s"}),
        ),
        convert("Chronometer", json!({"elapsed":-65})),
        convert("TextClock", json!({})),
        convert("TextClock", json!({"time":"2026-12-24T09:05:07"})),
        clock(json!({"timeZone":"Asia/Seoul"})),
        clock(json!({"format12Hour":"h:mm z"})),
    ]);
    for (row, expected) in rows.iter().zip([
        "9:05 AM",
        "09:05",
        "Thursday, 24. December 2026 at 9:05 AM",
        "12/24/26 09'09",
        "09.05.07",
        "Fri 8:30",
        "00:00",
        "Run 1:02:05 of %s",
        "−01:05",
    ]) {
        assert_eq!(row["slots"]["text"][0], expected)
    }
    for (row, reason) in rows[9..].iter().zip([
        "the time on show",
        "24-hour clock",
        "the instant on show",
        "name of the time zone",
    ]) {
        assert!(row["open"][0].as_str().expect("gap").contains(reason))
    }
}
#[test]
fn menu_placement_overflow_and_start_window() {
    let item = |args| node("MenuItem", args);
    let menu = json!([
        item(json!({"title":"Search mail","titleCondensed":"Search","showAsAction":"ifRoom"})),
        item(json!({"title":"Edit","icon":"e","showAsAction":"always"})),
        item(json!({"title":"Gone","visible":false})),
        item(json!({"title":"Settings","icon":"s"}))
    ]);
    let bar = |args| convert("android.widget.Toolbar", args);
    let action = |flags: &str| json!(["convertWidget",["android",{"type":"android.widget.ActionMenuView","arguments":{},"children":[item(json!({"title":"Search","showAsAction":flags,"actionLayout":text("Find")}))]}]]);
    let splash = |mut args: V| {
        args["windowSplashScreenAnimatedIcon"] = json!("i");
        convert("android.window.SplashScreenView", args)
    };
    let rows = run(vec![
        bar(json!({"menu":menu,"shownActions":1})),
        bar(json!({"menu":menu,"shownActions":0})),
        bar(json!({"menu":menu})),
        bar(
            json!({"menu":[item(json!({"title":"B","showAsAction":"always","orderInCategory":2})),item(json!({"title":"A","showAsAction":"always","orderInCategory":1}))]}),
        ),
        bar(json!({"menu":menu,"shownActions":0,"isOverflowMenuShowing":true})),
        action("always"),
        action("always|collapseActionView"),
        splash(json!({})),
        splash(
            json!({"windowSplashScreenBackground":"#112233","windowSplashScreenIconBackgroundColor":"#112233"}),
        ),
        splash(json!({"windowSplashScreenIconBackgroundColor":"#FFFFFF"})),
    ]);
    let actions = |i: usize| &rows[i]["slots"]["actions"];
    for (i, n) in [(0, 3), (1, 2)] {
        let buttons = actions(i).as_array().expect("actions");
        assert_eq!(buttons.len(), n);
        for button in &buttons[..n - 1] {
            assert_eq!(button["control"]["kind"], "toolbar-button")
        }
        assert_eq!(buttons[n - 2]["slots"]["icon"][0], "e");
        assert_eq!(buttons[n - 1]["control"]["kind"], "menu-button");
        assert!(
            buttons[n - 1]["slots"]["label"][0].is_null()
                && buttons[n - 1]["slots"]["icon"][0].is_null()
        );
    }
    assert_eq!(actions(0)[0]["slots"]["label"][0], "Search");
    assert!(
        rows[2]["open"][0]
            .as_str()
            .expect("missing room")
            .contains("shownActions")
    );
    for (i, label) in ["A", "B"].iter().enumerate() {
        assert_eq!(actions(3)[i]["slots"]["label"][0], *label)
    }
    let list = actions(4)[1]["content"][0]["content"][0]["content"]
        .as_array()
        .expect("overflow");
    assert_eq!(list.len(), 2);
    for (row, label) in list.iter().zip(["Search mail", "Settings"]) {
        assert_eq!(row["slots"], json!({"label":[label]}))
    }
    assert_eq!(rows[5]["content"][0]["tag"], "TextView");
    assert_eq!(rows[6]["content"][0]["tag"], "MenuItem.action");
    for (row, w) in rows[7..].iter().zip([192, 192, 160]) {
        assert_eq!(row["content"][0]["style"]["width"], w)
    }
}
#[test]
fn measured_action_titles_and_layout_parts() {
    for file in [
        include_str!("../../../../../rules/controls/android-material.v1.json"),
        include_str!("../../../../../rules/controls/android-material2.v1.json"),
    ] {
        let look: V = serde_json::from_str(file).expect("control look");
        let label = look["controls"]["toolbar-button"]["root"]["parts"]
            .as_array()
            .expect("parts")
            .iter()
            .find(|part| part["name"] == "label")
            .expect("label");
        assert_eq!(label["style"]["textTransform"], "uppercase");
        assert_eq!(label["style"]["letterSpacing"], 0);
    }
    let xml = |s: &str| json!(["androidLayout",["bar.xml",format!("<{s} xmlns:android=\"http://schemas.android.com/apk/res/android\"/>"),{"direction":"ltr"}]]);
    let rows = run(vec![
        xml(r#"Toolbar android:title="Page" android:contentInsetStart="40dp""#),
        xml(r##"SearchView android:queryHint="Find" android:queryBackground="#ff0000""##),
    ]);
    assert_eq!(rows[0][0]["control"]["numbers"], json!({"inset-start":40}));
    assert!(rows[0][0].get("parts").is_none());
    let parts = rows[1][0]["control"]["parts"].as_array().expect("parts");
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0]["part"], "surface");
    assert_eq!(parts[0]["style"][0]["value"]["value"], "#ff0000ff");
}
