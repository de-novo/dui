use super::catalog::{fields, file, read};
use super::*;
use std::collections::BTreeSet;
#[test]
fn flutter_library_variants_and_unknown_constants() {
    let control = |kind: &str, args: V| json!(["adapters/native-map/controls.mts#readControl",[{"platform":"flutter","type":kind,"arguments":args}]]);
    let banner = |where_: &str| control("widgets.Banner", json!({"message":"A","location":where_}));
    let r = run(vec![
        control("material.Switch", json!({"value":true,"onChanged":null})),
        control("cupertino.CupertinoSwitch", json!({"value":false})),
        control("material.Checkbox", json!({"value":null})),
        control("material.CircularProgressIndicator", json!({})),
        banner("topEnd"),
        banner("BannerLocation.topEnd"),
        banner("BannerLocation.middle"),
    ]);
    assert_eq!(
        r[0]["control"],
        json!({"kind":"switch","look":"flutter","state":["disabled","checked"]})
    );
    assert_eq!(r[1]["control"]["look"], "cupertino");
    assert_eq!(r[2]["control"]["state"], json!(["mixed"]));
    assert_eq!(r[3]["control"]["state"], json!(["indeterminate"]));
    for row in &r[4..6] {
        assert_eq!(row["control"]["variant"], "top-end");
    }
    assert_eq!(r[6]["unresolved"], json!(["location"]));
    assert_eq!(r[4]["unresolved"], json!([]));
}
#[test]
fn winui_actions_and_flutter_logo_picture() {
    let input = |platform: &str, kind: &str, args: V| {
        let mut value = root(platform, kind, args);
        value["location"]["file"] = json!("A.kt");
        value
    };
    let picture = node(
        "widgets.Image",
        json!({"image":"assets/mark.png","width":166,"height":202}),
    );
    let r = trees([
        input(
            "winui",
            "ContentDialog",
            json!({"$ordered":[["Title","Delete?"],["PrimaryButtonText","Delete"],["CloseButtonText","Cancel"]]}),
        ),
        input(
            "flutter",
            "widgets.FlutterLogo",
            json!({"size":48,"style":"stacked","picture":picture}),
        ),
        input("flutter", "widgets.FlutterLogo", json!({})),
    ]);
    assert_eq!(
        r[0]["control"]["slots"],
        json!({"actions":["root.0","root.1"],"title":["root.2"]})
    );
    assert_eq!(
        r[0]["children"][0]["control"],
        json!({"kind":"button","look":"winui","variant":"accent"})
    );
    assert_eq!(
        r[1]["control"],
        json!({"kind":"brand-logo","look":"flutter","variant":"stacked","numbers":{"size":48},"slots":{"mark":["root.0"]}})
    );
    assert!(r[1].get("unresolvedStyle").is_none());
    assert_eq!(
        r[2]["control"],
        json!({"kind":"brand-logo","look":"flutter"})
    );
}
fn kinds(v: &V, look: &str, out: &mut BTreeSet<(String, String)>) {
    if v.get("kind").is_some() && v.get("value").is_some() {
        return;
    }
    let inside = v["look"].as_str().unwrap_or(look);
    for child in rows(v) {
        kinds(child, inside, out);
    }
    for (key, value) in fields(v) {
        let names = if key == "kindWhen" && !value.is_string() {
            fields(value).map(|(_, v)| v).chain(rows(value)).collect()
        } else {
            vec![value]
        };
        if matches!(
            key.as_str(),
            "kind" | "kindWhen" | "draws" | "shows" | "item"
        ) && names.iter().all(|n| n.is_string())
        {
            for name in names {
                out.insert((inside.into(), name.as_str().expect("kind").into()));
            }
        } else if !matches!(key.as_str(), "box" | "gives") {
            kinds(value, inside, out);
        }
    }
}
#[test]
fn bound_kinds_are_drawn_or_documented() {
    let bindings = read("rules/controls/bindings.v1.json");
    let tables = run(vec![json!([
        "adapters/native-map/content.mts#platforms",
        []
    ])]);
    let mut names = BTreeSet::new();
    let mut looks = BTreeSet::new();
    for (platform, table) in bindings["platforms"].as_object().expect("platforms") {
        let look = table["look"].as_str().expect("look");
        looks.insert(look);
        kinds(&table["classes"], look, &mut names);
        kinds(&tables[0][platform], look, &mut names);
    }
    let mut calls = vec![json!(["adapters/native-map/proof-host.mts#lookTables", []])];
    for (look, kind) in &names {
        calls.push(
            json!(["adapters/native-map/proof-host.mts#controlOf",[{"$reply":[0]},look,kind]]),
        );
    }
    let results = run(calls);
    for look in looks {
        assert!(results[0][look].is_object(), "{look}");
    }
    let docs = file("docs/en/platform-inventory.md");
    for ((look, kind), control) in names.iter().zip(&results[1..]) {
        if control.is_null() || control["$undefined"] == true || control == false {
            let prefix = format!("| `{look}` |");
            let row = docs
                .lines()
                .find(|s| s.starts_with(&prefix))
                .unwrap_or_default();
            assert!(row.contains(&format!("`{kind}`")), "{look}/{kind}");
        }
    }
}
fn strange(value: &V, style: bool, out: &mut Vec<String>) {
    for child in rows(value) {
        strange(child, false, out);
    }
    for (name, child) in fields(value) {
        if let Some(word) = child.as_str() {
            if style
                && (matches!(name.as_str(), "background" | "color") || name.ends_with("Color"))
                && !word.starts_with(['$', '#'])
                && word != "inherit"
            {
                out.push(format!("{name}: {word}"));
            }
        } else {
            strange(child, matches!(name.as_str(), "style" | "selection"), out);
        }
    }
}
fn references(v: &V, glyphs: &BTreeSet<&str>, look: &str) {
    for (key, child) in fields(v) {
        if key == "glyph"
            && let Some(glyph) = child.as_str()
            && !glyph.is_empty()
            && !glyph.contains('{')
        {
            assert!(glyphs.contains(glyph), "{look} {glyph}");
        }
        references(child, glyphs, look);
    }
    for child in rows(v) {
        references(child, glyphs, look);
    }
}
#[test]
fn declared_colors_and_drawings_resolve_through_inheritance() {
    let mut invalid = vec![];
    strange(
        &json!({"style":{"background":"transparent","width":"auto"}}),
        false,
        &mut invalid,
    );
    assert_eq!(invalid, ["background: transparent"]);
    let results = run(vec![json!([
        "adapters/native-map/proof-host.mts#lookTables",
        []
    ])]);
    let looks = &results[0];
    for (name, table) in looks.as_object().expect("look tables") {
        let mut invalid = vec![];
        strange(&table["controls"], false, &mut invalid);
        assert!(invalid.is_empty(), "{name}: {invalid:?}");
        let mut colors = BTreeSet::new();
        let mut glyphs = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut next = Some(name.as_str());
        while let Some(key) = next {
            assert!(visited.insert(key), "cyclic look {key}");
            let parent = looks.get(key).expect("base look");
            colors.extend(fields(&parent["colors"]).map(|(k, _)| k.as_str()));
            glyphs.extend(fields(&parent["glyphs"]).map(|(k, _)| k.as_str()));
            next = parent["extends"].as_str().filter(|s| !s.is_empty());
        }
        let text = table["controls"].to_string();
        for rest in text.split('$').skip(1) {
            let color = rest
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()
                .unwrap_or_default();
            if color
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic)
            {
                assert!(colors.contains(color), "{name} {color}");
            }
        }
        references(&table["controls"], &glyphs, name);
        for (glyph, description) in fields(&table["glyphs"]) {
            assert!(description["viewBox"].is_string(), "{name} {glyph}");
        }
    }
}
#[test]
fn gtk_group_membership_changes_check_button_kind() {
    let read = |args: V| json!(["adapters/native-map/controls.mts#readControl",[{"platform":"gtk","type":"GtkCheckButton","arguments":args}]]);
    let r = run(vec![
        read(json!({"active":true})),
        read(json!({"group":"other"})),
    ]);
    assert_eq!(r[0]["control"]["kind"], "checkbox");
    assert_eq!(r[1]["control"]["kind"], "radio-button");
}
