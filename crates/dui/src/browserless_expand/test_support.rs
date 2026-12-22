//! Fixtures shared by the unit tests of these modules.

use dui_core::source_model::SourceModel;
use serde_json::{Value, json};

pub(super) fn screens_model(screens: &[(&str, &str)]) -> SourceModel {
    let location = json!({"file":"src/app.ts","line":1,"column":1,"start":0,"end":1});
    let screens: Vec<Value> = screens
        .iter()
        .enumerate()
        .map(|(index, (route, component))| {
            json!({"id":format!("s{index}"),"name":route,"route":route,"component":component,"origin":"syntax","location":location})
        })
        .collect();
    let Ok(model) = serde_json::from_value(json!({
        "schemaVersion":1,
        "extractor":{"name":"test","version":"0"},
        "files":[],"screens":screens,"components":[],"motion":[],"itemSchemas":[],
        "tokens":[],"edges":[],"diagnostics":[],"mockValues":[]
    })) else {
        panic!("test source model is schema-v1")
    };
    model
}
