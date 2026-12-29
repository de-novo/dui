//! Inventory controls drawn by the immediate parent look, retaining host case order.
use crate::Result;
use serde::{Deserialize, Serialize, de};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    path::Path,
};

const KNOWN: &str = "scripts/platforms/borrowed-controls.json";
type Kinds = BTreeSet<String>;
type Proofs = BTreeMap<String, Vec<String>>;
type Inventory = BTreeMap<String, Evidence>;

#[derive(Debug, Deserialize, Serialize, PartialEq)]
struct Evidence {
    proven: Proofs,
    unchecked: Vec<String>,
}

#[derive(Deserialize)]
struct Table {
    look: String,
    extends: Option<String>,
    controls: BTreeMap<String, Value>,
}

fn read<T: de::DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?)
}

fn each(value: &Value, visit: &mut impl FnMut(&Value)) {
    match value {
        Value::Object(fields) => {
            visit(value);
            for child in fields.values() {
                each(child, visit);
            }
        }
        Value::Array(items) => {
            for child in items {
                each(child, visit);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn kinds_in_use(root: &Path) -> Result<BTreeMap<String, Kinds>> {
    #[derive(Deserialize)]
    struct Bindings {
        platforms: BTreeMap<String, Value>,
    }
    #[derive(Deserialize)]
    struct Fixtures {
        cases: Vec<Value>,
    }

    let mut used = BTreeMap::<String, Kinds>::new();
    let mut add = |look: &Value, kind: &Value| {
        if let (Some(look), Some(kind)) = (look.as_str(), kind.as_str()) {
            used.entry(look.to_owned())
                .or_default()
                .insert(kind.to_owned());
        }
    };
    let bindings: Bindings = read(&root.join("rules/controls/bindings.v1.json"))?;
    for binding in bindings.platforms.values() {
        each(binding, &mut |obj| add(&binding["look"], &obj["kind"]));
    }
    for file in fs::read_dir(root.join("fixtures/native-content"))? {
        let fixtures: Fixtures = read(&file?.path())?;
        for case in fixtures.cases {
            each(&case["gives"], &mut |obj| {
                let control = &obj["control"];
                add(&control["look"], &control["kind"]);
            });
        }
    }
    Ok(used)
}

// Reading through Value would sort the keys of named cases. Hosts also supply
// arrays, where the case id defaults to the decimal index.
#[derive(Deserialize)]
struct Record {
    #[serde(deserialize_with = "ordered_cases")]
    cases: Vec<(String, Case)>,
}

#[derive(Deserialize)]
struct Case {
    id: Option<String>,
    look: Option<String>,
    kind: Option<String>,
    #[serde(default)]
    slots: Value,
}

fn ordered_cases<'de, D: de::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Vec<(String, Case)>, D::Error> {
    struct Cases;
    impl<'de> de::Visitor<'de> for Cases {
        type Value = Vec<(String, Case)>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a list or map of measured cases")
        }
        fn visit_map<M: de::MapAccess<'de>>(
            self,
            mut map: M,
        ) -> std::result::Result<Self::Value, M::Error> {
            let mut cases = Vec::new();
            while let Some(entry) = map.next_entry()? {
                cases.push(entry);
            }
            Ok(cases)
        }
        fn visit_seq<S: de::SeqAccess<'de>>(
            self,
            mut seq: S,
        ) -> std::result::Result<Self::Value, S::Error> {
            let mut cases = Vec::new();
            while let Some(case) = seq.next_element()? {
                cases.push((cases.len().to_string(), case));
            }
            Ok(cases)
        }
    }
    d.deserialize_any(Cases)
}

fn collect(record: Record, named: Option<&str>, drawn: &mut Proofs) {
    for (key, case) in record.cases {
        if case.look.as_deref() != named {
            continue;
        }
        let id = case.id.unwrap_or(key);
        let mut kinds: Kinds = case.kind.into_iter().collect();
        each(&case.slots, &mut |obj| {
            if let Some(kind) = obj["kind"].as_str() {
                kinds.insert(kind.to_owned());
            }
        });
        for kind in kinds {
            drawn.entry(kind).or_default().push(id.clone());
        }
    }
}

fn proofs(folder: &Path, look: &str) -> Result<Proofs> {
    let (hosts, named): (&[&str], _) = match look {
        "flutter" => (&["flutter"], Some("material3")),
        "compose" => (&["compose"], Some("compose")),
        "android-material" | "android-material2" => (std::slice::from_ref(&look), None),
        "uikit" => (&["uikit", "uikit-phone", "ios-panels", "ipad-panels"], None),
        _ => (&[], None),
    };
    let mut drawn = Proofs::new();
    for host in hosts {
        collect(
            read(&folder.join(format!("measured/{host}.v1.json")))?,
            named,
            &mut drawn,
        );
    }
    Ok(drawn)
}

fn borrowed(table: &Table, base: &Table, mut used: Kinds) -> Kinds {
    for control in table.controls.values() {
        each(control, &mut |obj| {
            if let Some(kind) = obj["use"]["kind"].as_str() {
                used.insert(kind.to_owned());
            }
        });
    }
    used.retain(|kind| base.controls.contains_key(kind) && !table.controls.contains_key(kind));
    used
}

fn inventory(root: &Path) -> Result<(Inventory, String)> {
    let folder = root.join("rules/controls");
    let mut tables = BTreeMap::new();
    let mut paths = fs::read_dir(&folder)?
        .map(|f| f.map(|f| f.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    paths.sort();
    for path in paths {
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".v1.json") && !n.starts_with("bindings"))
        {
            let table: Table = read(&path)?;
            tables.insert(table.look.clone(), table);
        }
    }
    let mut used = kinds_in_use(root)?;
    let mut found = Inventory::new();
    let mut summary = String::new();
    for (look, table) in &tables {
        let Some(base) = table.extends.as_ref().and_then(|name| tables.get(name)) else {
            continue;
        };
        let kinds = borrowed(table, base, used.remove(look).unwrap_or_default());
        if kinds.is_empty() {
            continue;
        }
        let mut proven = proofs(&folder, look)?;
        proven.retain(|kind, _| kinds.contains(kind));
        let unchecked: Vec<_> = kinds
            .into_iter()
            .filter(|k| !proven.contains_key(k))
            .collect();
        summary.push_str(&format!(
            "{look} takes from {}: {} proven ({}), {} unchecked ({})\n",
            base.look,
            proven.len(),
            proven.keys().cloned().collect::<Vec<_>>().join(", "),
            unchecked.len(),
            unchecked.join(", ")
        ));
        found.insert(look.clone(), Evidence { proven, unchecked });
    }
    Ok((found, summary))
}

fn check(found: &Inventory, known: &Inventory) -> Result {
    let mut added = Vec::new();
    for (look, evidence) in found {
        for kind in &evidence.unchecked {
            if !known
                .get(look)
                .is_some_and(|old| old.unchecked.contains(kind))
            {
                added.push(format!("{look}: {kind}"));
            }
        }
    }
    if !added.is_empty() {
        return Err(format!(
            "No host of the look has a picture of these; draw one there first: {}",
            added.join(", ")
        )
        .into());
    }
    Ok(())
}

pub(super) fn run(write: bool) -> Result {
    let (found, summary) = inventory(Path::new("."))?;
    check(&found, &read(Path::new(KNOWN))?)?;
    if write {
        fs::write(
            KNOWN,
            format!("{}\n", serde_json::to_string_pretty(&found)?),
        )?;
    }
    print!("{summary}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn recorded_inventory_matches_all_hosts() -> Result {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (found, _) = inventory(&root)?;
        assert_eq!(
            format!("{}\n", serde_json::to_string_pretty(&found)?),
            fs::read_to_string(root.join(KNOWN))?
        );
        Ok(())
    }

    #[test]
    fn only_used_controls_missing_from_the_child_are_borrowed() -> Result {
        let base = serde_json::from_value(
            json!({"look":"cupertino","controls":{"label":{},"badge":{},"unused":{}}}),
        )?;
        let mut child: Table = serde_json::from_value(
            json!({"look":"uikit","extends":"cupertino","controls":{"row":{"children":[{"use":{"kind":"badge"}}]}}}),
        )?;
        let used = Kinds::from(["label".into(), "unknown".into()]);
        assert_eq!(
            borrowed(&child, &base, used.clone()),
            Kinds::from(["badge".into(), "label".into()])
        );
        child.controls.insert("label".into(), json!({}));
        assert_eq!(borrowed(&child, &base, used), Kinds::from(["badge".into()]));
        Ok(())
    }

    #[test]
    fn filter_hosts_and_keep_slot_proofs_once_per_case_in_record_order() -> Result {
        let mut drawn = Proofs::new();
        collect(
            serde_json::from_str(
                r#"{"cases":{
            "z":{"look":"compose","kind":"switch"},
            "other":{"look":"other","kind":"switch"},
            "a":{"look":"compose","id":"row+badge","kind":"row","slots":{"trailing":[{"kind":"badge"},{"kind":"badge"},{"kind":"switch"}]}}
        }}"#,
            )?,
            Some("compose"),
            &mut drawn,
        );
        assert_eq!(drawn["switch"], ["z", "row+badge"]);
        assert_eq!(drawn["badge"], ["row+badge"]);
        collect(
            serde_json::from_str(r#"{"cases":[{"kind":"badge"},{"kind":"badge","id":"named"}]}"#)?,
            None,
            &mut drawn,
        );
        assert_eq!(drawn["badge"], ["row+badge", "0", "named"]);
        Ok(())
    }

    #[test]
    fn missing_or_lost_proof_blocks_refresh() -> Result {
        let found = serde_json::from_value(json!({"compose":{"proven":{},"unchecked":["card"]}}))?;
        let old =
            serde_json::from_value(json!({"compose":{"proven":{"card":["card"]},"unchecked":[]}}))?;
        check(&found, &found)?;
        for known in [old, Inventory::new()] {
            assert!(
                check(&found, &known)
                    .expect_err("new unchecked kind")
                    .to_string()
                    .ends_with("compose: card")
            );
        }
        Ok(())
    }
}
