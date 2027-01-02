//! Evidence is keyed by its subject. A GPUI success for a model value says
//! nothing about extraction from a particular framework or about its host.
use super::{
    Map, Set,
    facts::{Declaration, MATRIX, PAIRS, SAMPLES},
};
use crate::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::Path;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Property {
    pub property: String,
    pub inherited: bool,
    pub affects_geometry: bool,
    #[serde(default)]
    pub web_reset_only: bool,
    pub gpui_examples: Examples,
    pub renderers: Renderers,
    pub source_inputs: Map<String, Vec<String>>,
    pub host_comparisons: Map<String, Comparison>,
    pub canonical_css_property: Option<String>,
    #[serde(default)]
    pub effect_classes: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub direct: usize,
    pub equivalent: usize,
    pub unequal: usize,
    pub no_visible_effect: usize,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Examples {
    pub unresolved: usize,
    pub chrome: usize,
    pub native_host: usize,
    pub concrete_placeholder: usize,
    pub no_official_proof: usize,
    pub other_unsupported: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pending_comparison: usize,
}

fn is_zero(count: &usize) -> bool {
    *count == 0
}

#[derive(Deserialize, Serialize)]
pub struct Renderers {
    pub gpui: Counts,
}
#[derive(Deserialize, Serialize)]
pub struct Counts {
    pub total: usize,
    pub supported: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Matrix {
    model_properties: Vec<Property>,
    summary: Summary,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    source_platforms: Map<String, Registry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registry {
    pub registered: usize,
    pub linked: usize,
    pub dedicated_properties: usize,
}

#[derive(Deserialize)]
struct Sample {
    input: String,
    style: Vec<(String, Value)>,
    unresolved: usize,
}

#[derive(Deserialize)]
struct Pair {
    input: String,
    properties: Vec<String>,
    values: [String; 2],
}

type Cases = Map<String, Map<String, Vec<usize>>>;

fn compiled(model: &Map<String, Property>, source: &str) -> Result<Cases> {
    let mut pairs = Cases::new();
    for (number, line) in source.lines().enumerate() {
        let pair: Pair = serde_json::from_str(line)?;
        if pair.values[0] == pair.values[1]
            || pair.properties.is_empty()
            || pair.values.iter().any(|v| v.trim().is_empty())
        {
            return Err(format!("Missing compiled input pair at line {}", number + 1).into());
        }
        let routes = pairs.entry(pair.input.clone()).or_default();
        for name in pair.properties {
            let registered = model.get(&name).and_then(|p| p.source_inputs.get("Web"));
            if !registered.is_some_and(|inputs| inputs.contains(&pair.input))
                || routes.insert(name.clone(), vec![number + 1]).is_some()
            {
                return Err(
                    format!("Unknown or repeated compiled pair {} to {name}", pair.input).into(),
                );
            }
        }
    }
    if pairs.is_empty() {
        return Err("Missing compiled input cases".into());
    }
    Ok(pairs)
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Confirmed,
    Partial,
    Unknown,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stages {
    pub official: Status,
    pub model: Status,
    pub source_conversion: Status,
    pub gpui: Status,
    pub original: Status,
    pub regression: Status,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub properties: Set<String>,
    pub inputs: Set<String>,
    pub sample_numbers: Set<usize>,
    pub compiled_lines: Set<usize>,
    pub all_registered_gpui: Set<String>,
    pub some_registered_gpui: Set<String>,
}

impl Link {
    pub fn stages(&self, release: bool) -> Stages {
        // A link provides a candidate destination, not a model value.
        // Native samples are resolved facts; they bypass project extraction.
        // Per-value evidence therefore never promotes the entire SDK property.
        let sampled = if self.sample_numbers.is_empty() && self.compiled_lines.is_empty() {
            Status::Unknown
        } else {
            Status::Partial
        };
        let painted = !self.all_registered_gpui.is_empty() || !self.some_registered_gpui.is_empty();
        Stages {
            official: if release {
                Status::Confirmed
            } else {
                Status::Unknown
            },
            model: sampled,
            source_conversion: if self.compiled_lines.is_empty() {
                Status::Unknown
            } else {
                Status::Partial
            },
            gpui: if painted {
                Status::Partial
            } else {
                Status::Unknown
            },
            original: Status::Unknown,
            regression: sampled,
        }
    }
}

pub struct Evidence {
    pub model: Map<String, Property>,
    pub bindings: Map<String, Value>,
    pub samples: Cases,
    pub compiled: Cases,
    pub platforms: Map<String, Registry>,
}

impl Evidence {
    pub fn load(root: &Path) -> Result<Self> {
        let matrix: Matrix = serde_json::from_slice(&fs::read(MATRIX)?)?;
        let mut model = Map::new();
        for row in matrix.model_properties {
            if row.renderers.gpui.total <= row.gpui_examples.unresolved
                || row.renderers.gpui.supported
                    > row.renderers.gpui.total - row.gpui_examples.unresolved
                || model.insert(row.property.clone(), row).is_some()
            {
                return Err("Inconsistent model coverage".into());
            }
        }
        let bindings = serde_json::from_slice(&fs::read(root.join("binding-details.json"))?)?;
        let samples: Vec<Sample> = serde_json::from_slice(&fs::read(SAMPLES)?)?;
        let mut by_input = Cases::new();
        for (index, sample) in samples.into_iter().enumerate() {
            if sample.unresolved > 0 {
                continue;
            }
            for (prop, val) in sample.style {
                if val["kind"]
                    .as_str()
                    .is_some_and(|kind| kind != "unresolved")
                {
                    by_input
                        .entry(sample.input.clone())
                        .or_default()
                        .entry(prop)
                        .or_default()
                        .push(index + 1);
                }
            }
        }
        Ok(Self {
            compiled: compiled(&model, &fs::read_to_string(PAIRS)?)?,
            platforms: matrix.summary.source_platforms,
            model,
            bindings,
            samples: by_input,
        })
    }

    pub fn links<'a>(&self, candidates: impl IntoIterator<Item = &'a Declaration>) -> Result<Link> {
        let mut result = Link::default();
        for d in candidates {
            let input = if d.platform == "Web" && d.kind == "css" {
                Some(&d.path)
            } else {
                d.binding.as_ref()
            };
            if let Some(name) = input {
                if d.platform != "Web" && !self.bindings.contains_key(name) {
                    return Err(format!("Missing native input {name}").into());
                }
                result.inputs.insert(name.clone());
            }
            for name in d.destinations() {
                let property = self
                    .model
                    .get(name)
                    .ok_or_else(|| format!("No model property {name}"))?;
                let input = input.ok_or_else(|| format!("No input for {}", d.id))?;
                // A shared input can be registered on a sibling platform, for
                // example a macOS declaration in an iOS SwiftUI family.
                let registered = input
                    .split_once('/')
                    .map_or(d.platform.as_str(), |(p, _)| p);
                if !property
                    .source_inputs
                    .get(registered)
                    .is_some_and(|keys| keys.contains(input))
                {
                    return Err(format!("Invalid inventory route {input} to {name}").into());
                }
                result.properties.insert(name.into());
                let counts = &property.renderers.gpui;
                if counts.supported == counts.total - property.gpui_examples.unresolved {
                    result.all_registered_gpui.insert(name.into());
                } else if counts.supported > 0 {
                    result.some_registered_gpui.insert(name.into());
                }
                if registered == "Web"
                    && d.platform == "Web"
                    && let Some(lines) = self.compiled.get(input).and_then(|props| props.get(name))
                {
                    result.compiled_lines.extend(lines);
                }
                if registered == d.platform
                    && let Some(numbers) = self.samples.get(input).and_then(|props| props.get(name))
                {
                    result.sample_numbers.extend(numbers);
                }
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn inventory_preserves_pending_comparisons_and_legacy_output() -> Result {
        let legacy = json!({
            "unresolved":1,"chrome":0,"nativeHost":0,"concretePlaceholder":0,
            "noOfficialProof":0,"otherUnsupported":0
        });
        let mut input = legacy.clone();
        for count in [None, Some(0), Some(37)] {
            if let Some(n) = count {
                input["pendingComparison"] = json!(n);
            }
            let examples: Examples = serde_json::from_value(input.clone())?;
            let output = serde_json::to_value(examples)?;
            let expected = if count == Some(37) { &input } else { &legacy };
            assert_eq!(&output, expected);
        }
        Ok(())
    }
}
