//! Widget visibility, current frames and conditional content.
use super::*;

fn converted(kind: &str, args: V) -> V {
    json!(["convertWidget", ["gtk", node(kind, args)]])
}

#[test]
fn revealers_start_closed_and_bars_start_open() {
    let mut calls = vec![];
    for mut args in [
        json!({}),
        json!({"reveal-child":false}),
        json!({"reveal-child":true,"child-revealed":true}),
    ] {
        args["child"] = node("GtkLabel", json!({"label":"A"}));
        calls.push(converted("GtkRevealer", args));
    }
    for kind in ["GtkActionBar", "GtkInfoBar"] {
        for args in [
            json!({}),
            json!({"revealed":true}),
            json!({"revealed":false}),
        ] {
            calls.push(converted(kind, args));
        }
    }
    let shown: Vec<_> = run(calls)
        .iter()
        .map(|v| v["style"]["display"] != "none")
        .collect();
    assert_eq!(
        shown,
        [false, false, true, true, true, false, true, true, false]
    );
}

#[test]
fn streams_and_animated_svg_need_a_current_frame() {
    let picture = |kind, args| converted("GtkPicture", json!({"paintable":node(kind,args)}));
    let results = run(vec![
        picture(
            "GtkMediaFile",
            json!({"file":"a.webm","playing":true,"frame":"a.png"}),
        ),
        picture("GtkMediaFile", json!({"file":"a.webm"})),
        picture(
            "GtkSvg",
            json!({"resource":"a.svg","state":0,"playing":false}),
        ),
        picture(
            "GtkSvg",
            json!({"resource":"a.svg","state":2,"playing":true,"frame":"b.png"}),
        ),
        picture("GtkSvg", json!({"resource":"a.svg","state":2})),
        picture("GtkSvg", json!({"resource":"a.svg","playing":true})),
        converted(
            "GtkSvgWidget",
            json!({"resource":"a.svg","state":1,"frame":"b.png"}),
        ),
    ]);
    for (result, count) in results.iter().zip([0, 1, 0, 0, 1, 1]) {
        assert_eq!(rows(&result["open"]).count(), count, "{result}");
    }
    assert_eq!(results[0]["image"], "a.png");
    assert!(results[1].get("image").is_none());
    assert_eq!(results[2]["image"], "a.svg");
    assert_eq!(results[3]["image"], "b.png");
    assert_eq!(results[6]["image"], "b.png");
}

#[test]
fn named_shortcut_sections_open_dialogs_and_edited_cells() {
    let shortcuts = |mut args: V, names: &[&str]| {
        args["children"] = names
            .iter()
            .map(|name| {
                node(
                    "GtkShortcutsSection",
                    json!({"section-name":name,"title":name,"children":[]}),
                )
            })
            .collect();
        converted("GtkShortcutsWindow", args)
    };
    let heading = json!({"heading":"Open with","apps":[{"name":"Alpha"}]});
    let mut open = heading.clone();
    open["isDialogOpen"] = json!(true);
    let results = run(vec![
        shortcuts(json!({}), &["basics", "more"]),
        shortcuts(json!({"section-name":"more"}), &["basics", "more"]),
        shortcuts(json!({"section-name":"other"}), &["basics"]),
        converted("GtkAppChooserButton", open),
        converted("GtkAppChooserButton", heading),
        converted("GtkCellRendererSpin", json!({"text":"3","digits":2})),
        converted(
            "GtkCellRendererSpin",
            json!({"text":"3","digits":2,"editing":true}),
        ),
    ]);
    for (tree, expected) in results
        .iter()
        .zip([json!(["basics"]), json!(["more"]), json!([])])
    {
        let titles: V = rows(&tree["content"])
            .map(|section| section["slots"]["title"][0].clone())
            .collect();
        assert_eq!(titles, expected);
    }
    let dialog = &results[3]["content"][0]["content"][0];
    assert_eq!(dialog["control"]["kind"], "app-picker");
    assert_eq!(dialog["control"]["variant"], "dialog");
    assert_eq!(dialog["slots"]["heading"], json!(["Open with"]));
    assert!(results[4].get("content").is_none());
    for (cell, (kind, text)) in results[5..]
        .iter()
        .zip([("text-label", "3"), ("number-field", "3.00")])
    {
        assert_eq!(cell["control"]["kind"], kind);
        assert_eq!(cell["slots"]["text"], json!([text]));
    }
}

#[test]
fn tooltip_parts_can_shrink_for_wrapping() {
    for look in ["adwaita", "gtk"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../rules/controls/{look}.v1.json"));
        let rules: V = serde_json::from_reader(std::fs::File::open(path).expect("look file"))
            .expect("look rules");
        let root = &rules["controls"]["tooltip"]["root"];
        assert!(
            root["style"]["maxWidth"].as_f64().expect("maxWidth") > 0.0,
            "{look}"
        );
        for part in list(&root["parts"]) {
            assert_eq!(part["style"]["shrink"], 1, "{look} {part}");
            assert_eq!(part["style"]["minWidth"], 0, "{look} {part}");
        }
    }
}
