use super::*;
fn icon() -> V {
    node("widgets.Icon", json!({"icon":"Icons.home"}))
}
fn fact(path: &str, value: V) -> V {
    json!({"platform":"Flutter","path":path,"value":value,"from":{"syntax":"inline","text":path,"location":location()}})
}
fn sized(path: &str, n: i32) -> V {
    let mut value = fact(path, json!(n));
    value["unit"] = json!("dp");
    value
}
fn styled(mut widget: V, facts: V) -> V {
    widget["facts"] = facts;
    widget
}
fn winner<'a>(widget: &'a V, name: &str) -> Option<&'a V> {
    widget["style"]
        .as_array()?
        .iter()
        .rev()
        .find(|d| d["property"] == name)
        .map(|d| &d["value"])
}
fn icons(v: &V) -> Vec<String> {
    fn visit(widget: &V, out: &mut Vec<String>) {
        if !widget["symbol"].is_null() {
            let control = &widget["control"];
            out.push(if control.is_object() {
                ["look", "kind", "scheme"]
                    .iter()
                    .filter_map(|k| control[*k].as_str())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("/")
            } else {
                winner(widget, "color")
                    .and_then(|v| v["value"].as_str())
                    .unwrap_or("around")
                    .to_owned()
            });
        }
        for child in rows(&widget["children"]) {
            visit(child, out);
        }
    }
    let mut out = vec![];
    visit(v, &mut out);
    out
}
#[test]
fn ambient_icon_color_depends_on_the_slot() {
    let card = node("material.Card", json!({"child":icon()}));
    let step = node("material.Step", json!({"title":"One","content":icon()}));
    let red = node(
        "cupertino.CupertinoThemeData",
        json!({"primaryColor":[255,0,0,255]}),
    );
    let cases = [
        icon(),
        card,
        node("material.Stepper", json!({"steps":[step]})),
        node(
            "material.MaterialApp",
            json!({"theme":node("material.ThemeData.dark",json!({})),"home":icon()}),
        ),
        node("material.IconButton", json!({"icon":icon()})),
        node("material.ListTile", json!({"leading":icon(),"title":"One"})),
        node(
            "material.ToggleButtons",
            json!({"children":[icon()],"isSelected":[true]}),
        ),
        node("material.AlertDialog", json!({"icon":icon()})),
        node("material.AlertDialog", json!({"content":icon()})),
        node("material.AppBar", json!({"leading":icon()})),
        node("material.AppBar", json!({"bottom":icon()})),
        node(
            "material.ExpansionTile",
            json!({"title":icon(),"children":[icon()]}),
        ),
        node("cupertino.CupertinoApp", json!({"home":icon()})),
        node(
            "cupertino.CupertinoApp",
            json!({"home":node("cupertino.CupertinoButton",json!({"child":icon()}))}),
        ),
        node("cupertino.CupertinoApp", json!({"home":icon(),"theme":red})),
    ];
    let r = run(cases.into_iter().map(tree).collect());
    let theme = "flutter/theme-icon";
    for i in [0, 1, 2, 8, 10] {
        assert_eq!(icons(&r[i]), [theme]);
    }
    assert_eq!(icons(&r[3]), ["flutter/theme-icon/dark"]);
    for i in [4, 5, 6, 7, 9, 13] {
        assert_eq!(icons(&r[i]), ["around"]);
    }
    let mut mixed = icons(&r[11]);
    mixed.sort();
    assert_eq!(mixed, ["around", theme]);
    assert_eq!(icons(&r[12]), ["cupertino/theme-icon"]);
    assert_eq!(
        r[14]["children"][0]["control"]["colors"],
        json!({"tint":{"light":"#ff0000","dark":"#ff0000"}})
    );
}
#[test]
fn theme_replacement_merge_and_explicit_color() {
    let color = json!([1, 2, 3, 255]);
    let child = node("widgets.Row", json!({"children":[icon(),"One"]}));
    let theme = |child: V| {
        styled(
            node("widgets.IconTheme", json!({"child":child})),
            json!([fact("widgets.IconThemeData.color", color.clone())]),
        )
    };
    let own = styled(
        icon(),
        json!([fact("widgets.Icon.color", json!([255, 0, 0, 255]))]),
    );
    let size = json!([sized("widgets.IconThemeData.size", 40)]);
    let app = |home: V| {
        let icons = node(
            "widgets.IconThemeData",
            json!({"color":[9,9,9,255],"size":30}),
        );
        node(
            "material.MaterialApp",
            json!({"theme":node("material.ThemeData",json!({"iconTheme":icons})),"home":home}),
        )
    };
    let cases = [
        theme(child.clone()),
        node(
            "widgets.IconTheme",
            json!({"data":node("widgets.IconThemeData",json!({"color":color})),"child":child}),
        ),
        theme(own),
        styled(
            node("widgets.IconTheme", json!({"child":icon()})),
            size.clone(),
        ),
        styled(
            node("widgets.IconTheme.merge", json!({"child":icon()})),
            size,
        ),
        app(node("material.Card", json!({"child":icon()}))),
        app(node("material.IconButton", json!({"icon":icon()}))),
        app(icon()),
    ];
    let r = run(cases.into_iter().map(tree).collect());
    for row in &r[..2] {
        assert_eq!(icons(row), ["#010203ff"]);
        assert!(row.get("style").is_none() && row.get("unresolvedStyle").is_none());
    }
    for (row, color) in r[2..7].iter().zip([
        "#ff0000ff",
        "#000000ff",
        "flutter/theme-icon",
        "#090909ff",
        "around",
    ]) {
        assert_eq!(icons(row), [color]);
    }
    assert_eq!(
        winner(&r[7]["children"][0], "fontSize"),
        Some(&json!({"kind":"length","value":30,"unit":"dp"}))
    );
}
#[test]
fn chip_avatar_theme_and_constraints_are_independent() {
    let chip = |avatar: V, facts: V| {
        tree(styled(
            node("material.Chip", json!({"avatar":avatar,"label":"A"})),
            facts,
        ))
    };
    let app = fact(
        "material.ChipThemeData.iconTheme",
        json!({"size":{"value":15,"unit":"dp"}}),
    );
    let colored = fact(
        "material.Chip.iconTheme",
        json!({"color":{"value":[192,64,32,255]}}),
    );
    let small = fact(
        "material.Chip.iconTheme",
        json!({"size":{"value":12,"unit":"dp"}}),
    );
    let edge = json!({"value":28,"unit":"dp"});
    let bounds = fact(
        "material.Chip.avatarBoxConstraints",
        json!({"minWidth":edge,"maxWidth":edge,"minHeight":edge,"maxHeight":edge}),
    );
    let own = styled(icon(), json!([sized("widgets.Icon.size", 24)]));
    let r = run(vec![
        chip(icon(), json!([])),
        chip(icon(), json!([app])),
        chip(icon(), json!([app, colored])),
        chip(icon(), json!([colored, app])),
        chip(icon(), json!([small])),
        chip(own, json!([small])),
        chip(icon(), json!([small, bounds])),
        chip(json!({"$undefined":true}), json!([small])),
        tree(icon()),
    ]);
    for (i, expected) in [18, 15, 18, 18, 12, 24, 12].into_iter().enumerate() {
        let glyph = rows(&r[i]["children"])
            .find(|node| !node["symbol"].is_null())
            .expect("glyph");
        assert_eq!(winner(glyph, "fontSize").expect("size")["value"], expected);
        if matches!(i, 2 | 3) {
            assert_eq!(winner(glyph, "color").expect("color")["value"], "#c04020ff");
        }
    }
    let parts: Vec<_> = rows(&r[6]["control"]["parts"])
        .filter(|v| v["part"] == "avatar")
        .collect();
    assert_eq!(parts.len(), 1);
    assert_eq!(winner(parts[0], "minWidth").expect("width")["value"], 28);
    assert!(winner(parts[0], "fontSize").is_none());
    assert!(r[7]["control"]["slots"].get("avatar").is_none());
    assert_eq!(winner(&r[8], "fontSize").expect("size")["value"], 24);
}
#[test]
fn input_chip_requires_an_enabled_action() {
    let chip = |args: V| {
        let mut input = json!({"avatar":icon(),"label":"A"});
        input
            .as_object_mut()
            .expect("input")
            .extend(args.as_object().expect("args").clone());
        tree(node("material.InputChip", input))
    };
    let mut cases = vec![
        chip(json!({})),
        chip(json!({"isEnabled":false})),
        chip(json!({"onDeleted":true})),
        chip(json!({"isEnabled":true,"onPressed":null,"onDeleted":null})),
        chip(json!({"onPressed":null,"onDeleted":true})),
    ];
    for key in ["onSelected", "onPressed", "onDeleted"] {
        cases.push(chip(json!({(key):true})));
        cases.push(chip(json!({(key):true,"isEnabled":false})));
    }
    let r = run(cases);
    assert_eq!(r[0]["control"]["numbers"]["no-action"], 1);
    for row in &r[1..3] {
        assert!(row["control"]["numbers"].get("no-action").is_none());
    }
    for i in [0, 3, 6, 8, 10] {
        assert_eq!(r[i]["control"]["state"], json!(["disabled"]));
    }
    for i in [4, 5, 7, 9] {
        let state = &r[i]["control"]["state"];
        assert!(state.is_null() || state == &json!([]));
    }
}
