//! Reads compiler facts for a manifest and adds the CSV mocks it declares.

use crate::{Reply, failure, ports::TypeOracle, typescript::TypeScript};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};

pub fn analyze(project: &Path, spec: &Path) -> Reply {
    if let Ok(bytes) = fs::read(spec)
        && let Ok(manifest) = serde_json::from_slice::<Value>(&bytes)
    {
        let surface_id = dui_core::surface::resolve_surface_id(&manifest);
        if surface_id != dui_core::surface::SURFACE_VITE_WEB {
            let registry = crate::surface::default_registry();
            if let Some(adapter) = registry.find(surface_id) {
                return analyze_with_oracle(adapter.oracle(), project, spec);
            }
        }
    }
    analyze_with_oracle(&TypeScript, project, spec)
}

pub fn analyze_with_oracle(oracle: &dyn TypeOracle, project: &Path, spec: &Path) -> Reply {
    let mut result = oracle.facts(project, spec)?;
    let manifest: Value =
        serde_json::from_slice(&fs::read(spec).map_err(|e| failure(2, &e.to_string()))?)
            .map_err(|e| failure(2, &e.to_string()))?;
    if let Some(tables) = manifest.get("csvMocks") {
        let tables: BTreeMap<String, dui_core::tabular::CsvMock> =
            serde_json::from_value(tables.clone()).map_err(|e| failure(2, &e.to_string()))?;
        let root = project
            .canonicalize()
            .map_err(|e| failure(2, &e.to_string()))?;
        for (path, table) in tables {
            if !path.starts_with('/') || path.starts_with("//") {
                return Err(failure(2, "CSV mock requires a same-origin request path"));
            }
            let sample = root
                .join(&table.sample)
                .canonicalize()
                .map_err(|e| failure(2, &e.to_string()))?;
            if !sample.starts_with(&root) {
                return Err(failure(2, "CSV sample must be inside project"));
            }
            let bytes = fs::read(sample).map_err(|e| failure(2, &e.to_string()))?;
            let body = table
                .generate(&bytes)
                .map_err(|e| failure(2, &e.to_string()))?;
            result["autoMocks"]["csv"][path] = json!(body);
        }
    }
    Ok(result)
}
