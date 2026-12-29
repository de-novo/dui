//! Every part that a toolkit input names is a part of the model, or listed as open.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

type Table = BTreeMap<String, V>;
/// The live alias and bundle tables of the inputs. All platforms share them.
fn tables() -> &'static (Table, Table) {
    static TABLES: OnceLock<(Table, Table)> = OnceLock::new();
    TABLES.get_or_init(|| {
        let tables = json!([{"reader":{"op":"tables"}}]);
        let rows = run(vec![call("rust.call", tables)]);
        let names = &value(&rows[0])[0];
        let table = |name: &str| -> Table {
            let entries = names[name].as_object().expect("a table").iter();
            entries
                .map(|(key, entry)| (key.clone(), entry.clone()))
                .collect()
        };
        let found = (table("aliases"), table("bundles"));
        assert!(!found.0.is_empty() && !found.1.is_empty());
        found
    })
}
fn word(value: &V, key: &str) -> Option<String> {
    value.get(key).and_then(V::as_str).map(str::to_owned)
}
/// The part that an input or its alias names.
fn name_of(path: &str, own: &BTreeMap<String, Option<String>>, depth: usize) -> Option<String> {
    let (aliases, bundles) = tables();
    let Some(alias) = aliases.get(path).or_else(|| bundles.get(path)) else {
        return own.get(path).cloned().flatten();
    };
    if let Some(part) = word(alias, "part") {
        return Some(part);
    }
    let next = word(alias, "as")
        .filter(|_| depth < 6)
        .and_then(|next| name_of(&next, own, depth + 1));
    let names: Vec<_> = [word(alias, "on"), next]
        .into_iter()
        .flatten()
        .filter(|name| !name.is_empty())
        .collect();
    (!names.is_empty()).then(|| names.join("/"))
}
/// `child`, `item` and `row-2` are widgets of their own, and `ElevatedButton`
/// is a whole one.
fn is_widget(on: &str) -> bool {
    let whole = on.starts_with(|first: char| first.is_ascii_uppercase());
    let place = match on.rsplit_once('-') {
        Some((place, number))
            if !number.is_empty() && number.bytes().all(|c| c.is_ascii_digit()) =>
        {
            place
        }
        Some(_) | None => on,
    };
    whole || ["page", "child", "item", "cell", "sliver", "row"].contains(&place)
}
/// Every input of a toolkit that speaks of a part of a widget, as `(path, part)`.
fn part_inputs(platform: &str) -> Vec<(String, String)> {
    let own: BTreeMap<String, Option<String>> = list(&rules("input/native.v1.json")["entries"])
        .iter()
        .map(|entry| (written(&entry["input"]), word(entry, "on")))
        .collect();
    let (aliases, bundles) = tables();
    let paths: BTreeSet<&String> = own
        .keys()
        .chain(aliases.keys())
        .chain(bundles.keys())
        .collect();
    paths
        .into_iter()
        .filter_map(|path| {
            let short = path.strip_prefix(platform)?.strip_prefix('/')?;
            let on = name_of(path, &own, 0)?;
            (!on.is_empty() && !is_widget(&on)).then(|| (short.to_owned(), on))
        })
        .collect()
}
/// The class of an input path, without its last member.
fn class_of(path: &str) -> &str {
    let name = path.split('(').next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(class, _)| class)
}
fn widget_of(class: &str) -> &str {
    ["ThemeData", "Theme", "Style"]
        .iter()
        .find_map(|end| class.strip_suffix(end))
        .unwrap_or(class)
}
/// The kinds that the rules bind to these classes.
fn bound_kinds(platform: &str, classes: BTreeSet<&str>) -> BTreeMap<String, String> {
    let rows = run(classes
        .iter()
        .map(|class| call("@catalog.binding", json!([platform, class])))
        .collect());
    classes
        .iter()
        .zip(&rows)
        .filter_map(|(class, row)| Some(((*class).to_owned(), word(value(row), "kind")?)))
        .collect()
}
fn truthy(value: Option<&V>) -> bool {
    value.is_some_and(|value| ![V::Null, json!(false), json!(""), json!(0)].contains(value))
}
/// `owners` are the classes that carry the style of another widget. `alone` are
/// classes with a part that is not one of a control: routes, the colors of a
/// whole app and the bars of the device.
pub(super) fn check(toolkit: &str, owners: &[(&str, &str)], alone: &[&str]) {
    let platform = toolkit.to_lowercase();
    let inputs = part_inputs(toolkit);
    assert!(!inputs.is_empty(), "no parts of {toolkit}");
    let classes = inputs
        .iter()
        .flat_map(|(path, _)| [class_of(path), widget_of(class_of(path))])
        .collect();
    let bound = bound_kinds(&platform, classes);
    let table = rules("input/control-parts.v1.json");
    let kinds = &table["platforms"][&platform]["kinds"];
    assert!(kinds.is_object(), "no kinds of {toolkit}");
    let mut missing = BTreeSet::new();
    let mut homeless = BTreeSet::new();
    for (path, on) in &inputs {
        let class = class_of(path);
        let base = class.rsplit('.').next().unwrap_or(class);
        let kind = owners
            .iter()
            .find_map(|(owner, kind)| (*owner == base).then_some(*kind))
            .or_else(|| bound.get(class).map(String::as_str))
            .or_else(|| bound.get(widget_of(class)).map(String::as_str));
        let Some(kind) = kind.filter(|kind| !kind.is_empty()) else {
            homeless.insert(base);
            continue;
        };
        let known = &kinds[kind];
        let ends: Vec<_> = path.rsplitn(3, '.').take(2).collect();
        let short = ends.into_iter().rev().collect::<Vec<_>>().join(".");
        let open = known["open"]
            .as_array()
            .is_some_and(|open| open.iter().any(|one| one == on));
        if !truthy(known["names"].get(on))
            && !truthy(known["inputs"].get(&short))
            && !truthy(known["sizes"].get(&short))
            && !open
        {
            missing.insert(format!("{kind} {on} {base}"));
        }
    }
    assert_eq!(missing, BTreeSet::new());
    assert_eq!(homeless.into_iter().collect::<Vec<_>>(), alone);
}

#[test]
fn the_tables_of_the_toolkits_use_the_names_of_the_model() {
    let table = rules("input/control-parts.v1.json");
    let shared = rules("control-parts.v1.json");
    let mut checked = 0;
    for (platform, toolkit) in table["platforms"].as_object().expect("platforms") {
        for (kind, entry) in toolkit["kinds"].as_object().expect("kinds") {
            let items = entry.get("items");
            let of_items = items.map_or(&[][..], |items| list(&items["parts"]));
            let item_kind = items.map(|items| items["kind"].as_str().expect("an item kind"));
            for target in targets(entry) {
                let end = target
                    .find(|c: char| !c.is_ascii_lowercase() && c != '-')
                    .unwrap_or(target.len());
                let part = &target[..end];
                assert!(!part.is_empty(), "{platform} {kind}: {target}");
                assert!(
                    truthy(shared["parts"].get(part)),
                    "{platform} {kind}: {part}"
                );
                let owner = item_kind
                    .filter(|_| of_items.iter().any(|one| one == part))
                    .unwrap_or(kind);
                assert!(
                    truthy(shared["kinds"][owner].get(part)),
                    "{kind} has no {part}"
                );
                checked += 1;
            }
            for part in of_items {
                let owner = item_kind.expect("an item kind");
                let part = part.as_str().expect("a part");
                assert!(
                    truthy(shared["kinds"][owner].get(part)),
                    "{owner} has no {part}"
                );
            }
        }
    }
    assert!(checked > 0);
}
/// The model parts that the names and inputs of a kind write to.
fn targets(entry: &V) -> Vec<&str> {
    fn many(value: &V) -> Vec<&V> {
        match value {
            V::Array(items) => items.iter().collect(),
            V::Null | V::Bool(_) | V::Number(_) | V::String(_) | V::Object(_) => vec![value],
        }
    }
    ["names", "inputs"]
        .iter()
        .filter_map(|key| entry.get(key)?.as_object())
        .flat_map(|names| names.values())
        .flat_map(many)
        .filter_map(|one| {
            if one.is_string() {
                Some(one)
            } else {
                one.get("to")
            }
        })
        .flat_map(many)
        .map(|target| target.as_str().expect("a target"))
        .collect()
}
