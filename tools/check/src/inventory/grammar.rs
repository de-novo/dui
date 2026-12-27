//! Names in a grammar are links to more grammar, not a list of all the
//! permitted values. In particular, don't multiply shorthand resets by
//! every unit of the corresponding longhand, or union overloads by name.
use super::{Map, Set, facts::Declaration};
use crate::Result;
use serde::Serialize;
use serde_json::Value;
use std::{fs, path::Path};

#[derive(Default)]
pub struct Grammar {
    by_name: Map<(String, String), Vec<String>>,
    rows: Map<String, Definition>,
}
#[derive(Default)]
struct Definition {
    terms: Vec<(String, String)>,
    families: Vec<String>,
    prose: bool,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Production {
    references: Set<String>,
    unit_families: Set<String>,
    ambiguous: Map<String, Vec<String>>,
    missing: Set<String>,
    needs_prose: Set<String>,
}

fn read_names(attr: &Value, field: &str) -> impl Iterator<Item = String> {
    attr[field]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
}

impl Grammar {
    pub fn insert(&mut self, d: &Declaration) {
        if d.platform != "Web" {
            return;
        }
        self.by_name
            .entry((d.kind.clone(), d.path.clone()))
            .or_default()
            .push(d.id.clone());
        let a = &d.attributes;
        let mut definition = Definition {
            prose: a["requiresProse"] == true,
            ..Definition::default()
        };
        for term in read_names(a, "terms") {
            let kind = if term.ends_with("()") {
                "css-function"
            } else {
                "css-type"
            };
            definition.terms.push((kind.to_owned(), term));
        }
        for name in
            read_names(a, "propertyTerms").chain(a["legacyAliasOf"].as_str().map(str::to_owned))
        {
            definition.terms.push(("css-property".into(), name));
        }
        if let Some(groups) = a["unitFamilies"].as_array() {
            definition.families.extend(
                groups
                    .iter()
                    .filter_map(|v| v["basis"].as_str().map(str::to_owned)),
            );
        }
        self.rows.insert(d.id.clone(), definition);
    }

    fn resolve(&self, id: &str) -> Production {
        let mut result = Production::default();
        let mut pending = vec![id];
        let mut visited = Set::new();
        while let Some(item) = pending.pop() {
            if !visited.insert(item) {
                continue;
            }
            let d = &self.rows[item];
            if d.prose {
                result.needs_prose.insert(item.to_owned());
            }
            result.unit_families.extend(d.families.iter().cloned());
            for key in &d.terms {
                match self.by_name.get(key).map(Vec::as_slice) {
                    Some([only]) => {
                        result.references.insert(only.clone());
                        pending.push(only);
                    }
                    None | Some([]) => {
                        result.missing.insert(format!("{}:{}", key.0, key.1));
                    }
                    Some(many) => {
                        result
                            .ambiguous
                            .insert(format!("{}:{}", key.0, key.1), many.to_vec());
                    }
                }
            }
        }
        result.references.remove(id);
        result
    }

    pub fn write(&self, out: &Path) -> Result {
        let graph: Map<_, _> = self.rows.keys().map(|id| (id, self.resolve(id))).collect();
        fs::write(out.join("web-grammar.json"), serde_json::to_vec(&graph)?)?;
        Ok(())
    }
}

#[test]
fn resolve_local_names_cycles_and_ambiguous_grammar_separately() {
    let mut graph = Grammar::default();
    for (kind, name, id, attributes) in [
        (
            "css-property",
            "mix",
            "a",
            serde_json::json!({"terms":["mix","size","f()","other"]}),
        ),
        (
            "css-type",
            "mix",
            "b",
            serde_json::json!({"propertyTerms":["mix"]}),
        ),
        (
            "css-type",
            "size",
            "c",
            serde_json::json!({"unitFamilies":[{"basis":"absolute"}],"requiresProse":true}),
        ),
        (
            "css-function",
            "f()",
            "d",
            serde_json::json!({"terms":["time"]}),
        ),
        ("css-function", "f()", "e", serde_json::json!({})),
        (
            "css-type",
            "time",
            "f",
            serde_json::json!({"unitFamilies":[{"basis":"time"}]}),
        ),
    ] {
        graph.insert(&Declaration {
            id: id.into(),
            platform: "Web".into(),
            kind: kind.into(),
            path: name.into(),
            identity: id.into(),
            source: "index".into(),
            attributes,
            mapping: None,
            binding: None,
        });
    }
    let result = graph.resolve("a");
    assert_eq!(result.references, Set::from(["b".into(), "c".into()]));
    assert_eq!(result.unit_families, Set::from(["absolute".into()]));
    assert_eq!(result.needs_prose, Set::from(["c".into()]));
    assert_eq!(result.ambiguous["css-function:f()"], ["d", "e"]);
    assert_eq!(result.missing, Set::from(["css-type:other".into()]));
}
