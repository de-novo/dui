use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
pub(super) fn file(path: &str) -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
    .expect("inventory")
}
pub(super) fn read(path: &str) -> V {
    serde_json::from_str(&file(path)).expect("inventory JSON")
}
pub(super) fn fields(v: &V) -> impl Iterator<Item = (&String, &V)> {
    v.as_object().into_iter().flatten()
}
#[test]
fn all_published_icons_have_font_families() {
    let mut names = vec![];
    for (table, platform, prefix) in [
        ("flutter-material-icons", "flutter", "Icons."),
        ("cupertino-icons", "flutter", "CupertinoIcons."),
        ("material-symbols", "material-symbols", ""),
    ] {
        let inventory = read(&format!("rules/icons/{table}.v1.json"));
        for (name, points) in inventory["icons"].as_object().expect("icons") {
            if !points.as_str().expect("points").starts_with('-') {
                names.push((platform, format!("{prefix}{name}")));
            }
        }
    }
    let icons = run(names
        .iter()
        .map(|(platform, name)| json!(["iconSymbol", [platform, name]]))
        .collect());
    for ((platform, name), icon) in names.iter().zip(icons) {
        assert!(
            !list(&icon["symbol"]["glyph"]["families"]).is_empty(),
            "{platform} {name}"
        );
    }
}
fn claim(seen: &mut BTreeMap<String, bool>, file: &str, key: &str, depth: usize, value: &V) {
    if depth == 2 && value.is_array() {
        return;
    }
    let joined = value.is_object() && depth < 4;
    if let Some(previous) = seen.insert(key.into(), joined) {
        assert!(joined && previous, "{file} {key}");
    }
    if joined {
        for (name, child) in fields(value) {
            if name != "$also" {
                claim(seen, file, &format!("{key} {name}"), depth + 1, child);
            }
        }
    }
}
#[test]
fn each_argument_has_one_owner() {
    let tables = run(vec![json!([
        "adapters/native-map/content.mts#conceptTables",
        []
    ])]);
    let mut seen = BTreeMap::new();
    let mut add = |name: &str, table: &V| {
        for (platform, sections) in table["platforms"].as_object().expect("platforms") {
            claim(&mut seen, name, platform, 1, sections);
        }
    };
    add("content.v1.json", &read("rules/input/content.v1.json"));
    for pair in list(&tables[0]) {
        add(pair[0].as_str().expect("table"), &pair[1]);
    }
}
#[test]
fn each_non_naming_rule_has_one_action() {
    let tables = run(vec![
        json!(["adapters/native-map/content-host.mts#ACTIONS", []]),
        json!(["keys",[{"$reply":[0]}]]),
        json!(["adapters/native-map/content.mts#platforms", []]),
        json!(["readContent",[{"platform":"plan9","type":"x","arguments":{"a":1}}]]),
    ]);
    assert_eq!(tables[3]["rest"], json!({"a":1}));
    let actions: BTreeSet<_> = list(&tables[1])
        .iter()
        .map(|k| k.as_str().expect("action"))
        .collect();
    let mut rules = vec![];
    for (platform, table) in tables[2].as_object().expect("platforms") {
        for (kind, arguments) in fields(&table["types"]).chain(fields(&table["kinds"])) {
            for (name, rule) in fields(arguments) {
                if !name.starts_with('$') && !rule.is_null() {
                    rules.push((format!("{platform} {kind} {name}"), rule));
                }
            }
        }
    }
    let named = run(rules
        .iter()
        .map(|(_, rule)| {
            json!([
                "adapters/native-map/content-host.mts#content",
                ["widgets.naming", rule]
            ])
        })
        .collect());
    for ((path, rule), naming) in rules.iter().zip(named) {
        let count = fields(rule)
            .filter(|(key, _)| actions.contains(key.as_str()))
            .count();
        assert_eq!(
            count,
            usize::from(!naming.as_bool().expect("naming")),
            "{path}"
        );
    }
}
