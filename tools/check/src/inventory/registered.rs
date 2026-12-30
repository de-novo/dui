//! Finite checks on the registered inputs and concrete model cells. Keep this
//! report separate from the question of completeness of any SDK surface.
use super::{Map, Set, evidence::Evidence, facts};
use crate::Result;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Deserialize, Serialize)]
struct Cell {
    status: String,
    cell: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fixture: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    check: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

#[derive(Deserialize)]
struct Table {
    platform: String,
    cells: Vec<Cell>,
}

#[derive(Deserialize)]
struct Pictures {
    pictures: Map<String, String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Example {
    #[serde(flatten)]
    paint: Cell,
    chrome_equal: bool,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Coverage {
    all: Set<String>,
    partial: Set<String>,
    none: Set<String>,
}

impl Coverage {
    fn insert(&mut self, key: &str, count: usize, total: usize) -> Result {
        if count > total || total == 0 {
            return Err(format!("Invalid registered count for {key}").into());
        }
        let group = if count == total {
            &mut self.all
        } else if count == 0 {
            &mut self.none
        } else {
            &mut self.partial
        };
        if !group.insert(key.to_string()) {
            return Err(format!("Repeated coverage for {key}").into());
        }
        Ok(())
    }
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    inputs: usize,
    linked_inputs: usize,
    properties: usize,
    gpui: Coverage,
    direct_platform: Option<Coverage>,
    // A compiled declaration goes through the stylesheet parser. A
    // parameter sample starts later in the pipeline, at an already known fact.
    compiled_inputs: Set<String>,
    native_samples: Set<String>,
    routes_with_cases: usize,
}

fn cells(path: &str, platform: &str) -> Result<Map<String, Cell>> {
    let table: Table = serde_json::from_slice(&fs::read(path)?)?;
    if table.platform != platform {
        return Err("Renderer mismatch".into());
    }
    let mut result = Map::new();
    for c in table.cells {
        if c.cell.starts_with("style.")
            && !c.cell.ends_with("=unresolved")
            && (!matches!(
                c.status.as_str(),
                "supported" | "unsupported" | "unverified"
            ) || result.insert(c.cell.clone(), c).is_some())
        {
            return Err(format!("Unexpected or repeated cell in {path}").into());
        }
    }
    Ok(result)
}

fn examples() -> Result<Map<String, Vec<Example>>> {
    let mut gpui = cells(facts::GPUI, "gpui")?;
    let web = cells(facts::WEB, "web")?;
    let chrome: Pictures = serde_json::from_slice(&fs::read(facts::PICTURES)?)?;
    let mut result: Map<String, Vec<Example>> = Map::new();
    let mut seen = Set::new();
    for (id, reference) in web {
        let paint = gpui
            .remove(&id)
            .ok_or_else(|| format!("Missing GPUI cell {id}"))?;
        let (property, _) = id["style.".len()..]
            .split_once('=')
            .ok_or("Invalid cell name")?;
        let encoded = id.replace('=', "--").replace(':', "@");
        let chrome_equal = paint.status == "supported"
            && reference.status == "supported"
            && chrome.pictures.get(&encoded).is_some_and(|p| p == "equal");
        if !seen.insert(encoded)
            || (paint.status == "supported"
                && paint
                    .fixture
                    .as_deref()
                    .is_some_and(|f| f.starts_with("adapters/render-web/"))
                && !chrome_equal)
        {
            return Err(format!("Inconsistent Chrome fixture for {id}").into());
        }
        result.entry(property.into()).or_default().push(Example {
            paint,
            chrome_equal,
        });
    }
    if !gpui.is_empty() {
        return Err("Extra GPUI cells".into());
    }
    Ok(result)
}

fn registered(
    evidence: &Evidence,
    rows: &Map<String, Vec<Example>>,
) -> Result<Map<String, Summary>> {
    let mut summary: Map<String, Summary> = Map::new();
    let mut linked: Map<String, Set<&str>> = Map::new();
    let mut hosts = Set::new();
    for p in evidence.model.values() {
        hosts.extend(p.host_comparisons.keys().map(String::as_str));
    }
    for (key, property) in &evidence.model {
        let values = rows
            .get(key)
            .ok_or_else(|| format!("Missing registered examples for {key}"))?;
        let count = values.len();
        let supported = values
            .iter()
            .filter(|v| v.paint.status == "supported")
            .count();
        if count + property.gpui_examples.unresolved != property.renderers.gpui.total
            || supported != property.renderers.gpui.supported
        {
            return Err(format!("Stale GPUI examples for {key}").into());
        }
        for (platform, names) in &property.source_inputs {
            let output = summary.entry(platform.clone()).or_default();
            linked
                .entry(platform.clone())
                .or_default()
                .extend(names.iter().map(String::as_str));
            if platform == "Web" && property.web_reset_only {
                continue;
            }
            output.properties += 1;
            output.gpui.insert(key, supported, count)?;
            let direct = if platform == "Web" {
                Some(values.iter().filter(|v| v.chrome_equal).count())
            } else if hosts.contains(platform.as_str()) {
                Some(
                    property
                        .host_comparisons
                        .get(platform)
                        .map_or(0, |c| c.direct),
                )
            } else {
                None
            };
            if let Some(direct) = direct {
                output
                    .direct_platform
                    .get_or_insert_with(Coverage::default)
                    .insert(key, direct, count)?;
            }
            for input in names {
                let (cases, matched) = if platform == "Web" {
                    (&evidence.compiled, &mut output.compiled_inputs)
                } else {
                    (&evidence.samples, &mut output.native_samples)
                };
                if cases.get(input).is_some_and(|m| m.contains_key(key)) {
                    matched.insert(input.clone());
                    output.routes_with_cases += 1;
                }
            }
        }
    }
    if rows.len() != evidence.model.len() || evidence.platforms.len() != summary.len() {
        return Err("Unexpected registered model scope".into());
    }
    for (platform, record) in &mut summary {
        let registry = evidence
            .platforms
            .get(platform)
            .ok_or("Unknown source platform")?;
        record.inputs = registry.registered;
        record.linked_inputs = linked.get(platform).ok_or("No linked inputs")?.len();
        if record.linked_inputs != registry.linked
            || record.properties != registry.dedicated_properties
            || record.linked_inputs > record.inputs
        {
            return Err(format!("Inconsistent registration totals for {platform}").into());
        }
    }
    Ok(summary)
}

pub fn write(evidence: &Evidence, out: &Path) -> Result {
    let rows = examples()?;
    let summary = registered(evidence, &rows)?;
    fs::write(
        out.join("registered.json"),
        serde_json::to_vec_pretty(&summary)?,
    )?;
    fs::write(out.join("examples.json"), serde_json::to_vec(&rows)?)?;
    Ok(())
}

#[test]
fn partial_and_unknown_counts_cannot_pass() -> Result {
    let mut c = Coverage::default();
    c.insert("tested", 3, 3)?;
    c.insert("not-all", 2, 3)?;
    c.insert("none", 0, 3)?;
    assert_eq!(c.all, Set::from(["tested".to_string()]));
    assert!(c.insert("empty", 0, 0).is_err());
    assert!(c.insert("wrong", 2, 1).is_err());
    assert!(Summary::default().direct_platform.is_none());
    Ok(())
}
