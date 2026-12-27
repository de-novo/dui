use super::{Map, Set};
use crate::Result;
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
pub(super) struct Row {
    id: String,
    pub(super) kind: String,
    pub(super) name: String,
    #[serde(skip_serializing_if = "Value::is_null")]
    pub(super) details: Value,
}

#[derive(Default)]
pub(super) struct Inventory {
    pub rows: Map<String, Row>,
    pub counts: Map<String, usize>,
    pub uncrawled: Set<String>,
    pub no_tests: usize,
}

pub(super) fn pointer(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

pub(super) fn text<'a>(row: &'a Value, field: &str) -> Result<&'a str> {
    row[field]
        .as_str()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("missing Web source field {field}").into())
}

impl Inventory {
    pub fn add(&mut self, id: String, kind: &str, name: &str, details: Value) -> Result {
        if self.rows.contains_key(&id) {
            return Err(format!("duplicate Web record {id}").into());
        }
        *self.counts.entry(kind.to_owned()).or_default() += 1;
        let row = Row {
            id: id.clone(),
            kind: kind.to_owned(),
            name: name.to_owned(),
            details,
        };
        self.rows.insert(id, row);
        Ok(())
    }

    pub fn read(&mut self, path: &str, data: &Value) -> Result {
        let section = path.split('/').next().ok_or("missing Webref section")?;
        match section {
            "index.json" => {
                let specs = data["results"].as_array().ok_or("missing results")?;
                if data["stats"]["errors"] != 0 || data["stats"]["crawled"] != specs.len() {
                    return Err("inconsistent Webref crawl".into());
                }
                for (i, spec) in specs.iter().enumerate() {
                    let name = text(spec, "shortname")?;
                    if !spec["crawled"].is_string() {
                        self.uncrawled.insert(name.to_owned());
                    }
                    if !spec["tests"]["testPaths"]
                        .as_array()
                        .is_some_and(|a| !a.is_empty())
                    {
                        self.no_tests += 1;
                    }
                    self.add(format!("{path}#/results/{i}"), "spec", name,
                        json!({"url":spec["url"],"crawled":spec["crawled"],"revision":spec["revision"],
                            "tests":spec["tests"],"cddl":spec["cddl"]}))?;
                }
            }
            "css" => self.css(&format!("{path}#"), data)?,
            "dfns" | "algorithms" | "events" | "elements" => {
                for (i, item) in data[section]
                    .as_array()
                    .ok_or("missing Webref records")?
                    .iter()
                    .enumerate()
                {
                    let id = format!("{path}#/{section}/{i}");
                    let name = item["name"]
                        .as_str()
                        .or_else(|| item["id"].as_str())
                        .or_else(|| item["type"].as_str())
                        .unwrap_or("");
                    self.add(
                        id.clone(),
                        section,
                        name,
                        json!({"href": item["href"], "type":item["type"],
                        "interface":item["interface"]}),
                    )?;
                    if section == "events" {
                        for (j, target) in
                            item["targets"].as_array().into_iter().flatten().enumerate()
                        {
                            self.add(
                                format!("{id}/targets/{j}"),
                                "event-target",
                                target.as_str().ok_or("invalid target")?,
                                json!({"event": name}),
                            )?;
                        }
                    }
                }
            }
            _ => return Err(format!("unexpected Webref path {path}").into()),
        }
        Ok(())
    }

    fn css(&mut self, parent: &str, data: &Value) -> Result {
        for key in [
            "properties",
            "atrules",
            "descriptors",
            "selectors",
            "values",
            "warnings",
        ] {
            let Some(items) = data.get(key) else { continue };
            for (i, item) in items
                .as_array()
                .ok_or("invalid CSS records")?
                .iter()
                .enumerate()
            {
                let id = format!("{parent}/{key}/{i}");
                self.add(
                    id.clone(),
                    &format!("css-{key}"),
                    text(item, "name")?,
                    json!({"href":item["href"],"type":item["type"],"for":item["for"]}),
                )?;
                self.css(&id, item)?;
            }
        }
        Ok(())
    }

    // Keep every feature and subfeature. A compatibility key is a second
    // source for reconciliation and must never be added to an IDL total.
    pub fn compatibility(&mut self, value: &Value, path: &str, label: &str) -> Result {
        let Some(obj) = value.as_object() else {
            return Ok(());
        };
        if let Some(info) = obj.get("__compat") {
            let area = label
                .split('.')
                .next()
                .ok_or("missing compatibility section")?;
            self.add(
                format!("data.json#{path}/__compat"),
                &format!("bcd-{area}"),
                label,
                json!({"spec":info["spec_url"], "status":info["status"]}),
            )?;
        }
        for (key, child) in obj {
            if key != "__compat" {
                let name = if label.is_empty() {
                    key.to_owned()
                } else {
                    format!("{label}.{key}")
                };
                self.compatibility(child, &format!("{path}/{}", pointer(key)), &name)?;
            }
        }
        Ok(())
    }
}
