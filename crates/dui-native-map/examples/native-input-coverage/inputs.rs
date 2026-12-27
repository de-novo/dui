//! Matrix routes define the obligations. Samples and compound facts only supply inputs.
mod desktop;

use super::Result;
use dui_native_map::inputs::INPUTS;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    property: String,
    source_inputs: BTreeMap<String, Vec<String>>,
}

pub struct Catalog {
    pub destinations: BTreeMap<String, BTreeSet<String>>,
    pub bundles: BTreeMap<String, String>,
    pub aliases: BTreeMap<String, String>,
    defaults: BTreeMap<String, Vec<(String, Value)>>,
}

impl Catalog {
    pub fn read() -> Result<Self> {
        let mut matrix: Value = serde_json::from_slice(&fs::read("rules/support-matrix.v1.json")?)?;
        let rows: Vec<Row> = serde_json::from_value(matrix["modelProperties"].take())?;
        let aliases: BTreeMap<String, String> =
            serde_json::from_value(matrix["inputConverters"]["native"]["aliases"].take())?;
        let bundles =
            serde_json::from_value(matrix["inputConverters"]["native"]["bundles"].take())?;
        let mut destinations = BTreeMap::<String, BTreeSet<String>>::new();
        for row in rows {
            for (platform, ids) in row.source_inputs {
                if platform == "Web" {
                    continue;
                }
                for id in ids {
                    destinations
                        .entry(id)
                        .or_default()
                        .insert(row.property.clone());
                }
            }
        }
        if destinations.is_empty() {
            return Err("no linked native style inputs".into());
        }
        let inputs = INPUTS
            .as_ref()
            .map_err(|e| format!("input registry: {e:?}"))?;
        for id in destinations.keys() {
            if inputs.lookup(id).2 != *aliases.get(id).unwrap_or(id) {
                return Err(format!("matrix and converter disagree on alias {id}").into());
            }
        }
        Ok(Self {
            destinations,
            bundles,
            aliases,
            defaults: constant_defaults()?,
        })
    }

    pub fn defaults(&self, id: &str) -> &[(String, Value)] {
        let key = self.aliases.get(id).map_or(id, String::as_str);
        self.defaults.get(key).map_or(&[], Vec::as_slice)
    }
}

// Fixed fallback writes (e.g. border-box from a dimension) are not evidence for
// the supplied value. A variable default, e.g. Qt implicitWidth, is a real input.
fn constant_defaults() -> Result<BTreeMap<String, Vec<(String, Value)>>> {
    let registry: Value = serde_json::from_slice(&fs::read("rules/input/native.v1.json")?)?;
    let mut all = BTreeMap::<String, Vec<_>>::new();
    for entry in registry["entries"].as_array().ok_or("missing registry")? {
        for w in entry["writes"].as_array().into_iter().flatten() {
            if w["default"] == true && w["kind"] == "constant" {
                let v = &w["constant"];
                let typed = match v {
                    Value::String(_) => json!({"kind":"keyword","value":v}),
                    Value::Number(_) => json!({"kind":"number","value":v}),
                    Value::Object(_) => v.clone(),
                    Value::Array(_) | Value::Bool(_) | Value::Null => {
                        return Err(format!("unexpected default {w}").into());
                    }
                };
                let id = entry["input"].as_str().ok_or("missing input")?;
                let property = w["property"].as_str().ok_or("missing default property")?;
                all.entry(id.to_owned())
                    .or_default()
                    .push((property.to_owned(), typed));
            }
        }
    }
    Ok(all)
}

pub struct Case {
    pub id: String,
    facts: Vec<Value>,
    at: usize,
    pub expected: Option<&'static [&'static str]>,
}

impl Case {
    pub fn isolated(&self) -> bool {
        self.facts.len() == 1
    }

    pub fn pair(&self) -> [Vec<&Value>; 2] {
        let full: Vec<_> = self.facts.iter().collect();
        let mut control = full.clone();
        control.remove(self.at);
        [full, control]
    }
}

pub(super) fn fact(id: &str, mut fields: Value) -> Result<Value> {
    let (platform, path) = id.split_once('/').ok_or("invalid input ID")?;
    let obj = fields.as_object_mut().ok_or("expected fact")?;
    if obj.keys().any(|key| {
        !matches!(
            key.as_str(),
            "value"
                | "unit"
                | "on"
                | "state"
                | "owner"
                | "yAxis"
                | "direction"
                | "parent"
                | "container"
                // A layer list groups attributes by the opening XML tag of each item.
                | "drawableSource"
                | "size"
        )
    }) {
        return Err(format!("{id}: unsupported fixture field").into());
    }
    fields["platform"] = json!(platform);
    fields["path"] = json!(path);
    // One line is one declaration. The converter groups components of a text
    // shadow by source span, so all members must refer to the same declaration.
    fields["from"] = json!({"syntax":"inline","text":"sample","location":{"file":"sample","line":1,"column":1,"start":0,"end":6}});
    Ok(fields)
}

pub fn cases(catalog: &Catalog, samples: Vec<Vec<Value>>) -> Result<Vec<Case>> {
    let mut examples = BTreeMap::<String, Vec<(Vec<Value>, usize)>>::new();
    for facts in samples {
        let last = facts.last().ok_or("empty sample")?;
        let id = format!(
            "{}/{}",
            last["platform"].as_str().ok_or("platform")?,
            last["path"].as_str().ok_or("path")?
        );
        let at = facts.len() - 1;
        examples.entry(id).or_default().push((facts, at));
    }
    let extra = include_str!("compound-inputs.jsonl");
    for line in extra.lines() {
        let mut ids = Vec::new();
        let mut facts = Vec::new();
        for mut fields in serde_json::from_str::<Vec<Value>>(line)? {
            let input = fields
                .as_object_mut()
                .and_then(|m| m.remove("input"))
                .ok_or("missing input")?;
            let id = input.as_str().ok_or("invalid input")?;
            facts.push(fact(id, fields)?);
            ids.push(id.to_owned());
        }
        for (at, id) in ids.into_iter().enumerate() {
            examples.entry(id).or_default().push((facts.clone(), at));
        }
    }
    let mut out = vec![];
    for id in catalog.destinations.keys() {
        let (platform, path) = id.split_once('/').ok_or("invalid matrix ID")?;
        // Keep the alias spelling on the wire, including aliases to another platform.
        for key in std::iter::once(id).chain(catalog.aliases.get(id)) {
            for (template, at) in examples.get(key).into_iter().flatten() {
                let mut facts = template.clone();
                facts[*at]["platform"] = json!(platform);
                facts[*at]["path"] = json!(path);
                out.push(Case {
                    id: id.clone(),
                    facts,
                    at: *at,
                    expected: None,
                });
            }
        }
    }
    Ok(out)
}

pub fn controls() -> impl Iterator<Item = Case> {
    // Invalid, incomplete and inert values cannot establish reachability.
    // A valid value must establish only the destinations it actually changes.
    let cases: [(&str, Value, &[&str]); 8] = [
        (
            "GTK/Label.attributes",
            json!({"value":[{"type":"allow-breaks","value":true}]}),
            &[],
        ),
        (
            "GTK/Label.attributes",
            json!({"value":[{"type":"weight","value":700,"start_index":1}]}),
            &[],
        ),
        (
            "GTK/TextTag.font-desc",
            json!({"value":{"set_fields":9,"family":"Sans"}}),
            &[],
        ),
        (
            "GTK/TextTag.font",
            json!({"value":"Sans Bold 12"}),
            &["fontFamily", "fontWeight", "fontSize"],
        ),
        ("Android/R.attr.layout_width", json!({"value":"bad"}), &[]),
        (
            "GTK/TextTag.underline-rgba",
            json!({"value":[1,2,3,255]}),
            &[],
        ),
        (
            "Compose/androidx.compose.ui.text.AnnotatedString.Builder.withBulletList",
            json!({"value":{}}),
            &[],
        ),
        (
            "Android/R.attr.layout_width",
            json!({"value":33,"unit":"dp"}),
            &["width"],
        ),
    ];
    cases
        .into_iter()
        .map(|(id, fields, expected)| Case {
            id: id.into(),
            facts: vec![fact(id, fields).expect("control fact")],
            at: 0,
            expected: Some(expected),
        })
        .chain(desktop::controls())
}
