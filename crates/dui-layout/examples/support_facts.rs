use dui_core::source_model as sm;
use serde::Serialize;
use serde_json::Value;
use std::error::Error;
use std::io::{self, Write};

const SOURCE_MODEL_SCHEMA: &str = include_str!("../../../schemas/source-model.v1.schema.json");

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SupportFacts {
    model_properties: Vec<ModelLayoutFact>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelLayoutFact {
    property: String,
    affects_geometry: bool,
    inherited: bool,
}

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn schema_style_properties(
    schema_text: &str,
) -> Result<Vec<(String, sm::StyleProperty)>, Box<dyn Error>> {
    let schema: Value = serde_json::from_str(schema_text)?;
    let values = schema
        .get("$defs")
        .and_then(|defs| defs.get("styleProperty"))
        .and_then(|property| property.get("enum"))
        .and_then(Value::as_array)
        .ok_or_else(|| invalid_data("schema has no $defs.styleProperty.enum array"))?;
    let mut properties = Vec::with_capacity(values.len());
    for value in values {
        let name = value
            .as_str()
            .ok_or_else(|| invalid_data("$defs.styleProperty.enum contains a non-string"))?;
        let property: sm::StyleProperty = serde_json::from_value(Value::String(name.to_owned()))?;
        if serde_json::to_value(property)? != Value::String(name.to_owned()) {
            return Err(
                invalid_data(format!("serde round-trip changed style property {name}")).into(),
            );
        }
        // The schema keeps a retired style for saved maps. Nothing supports it.
        if !property.retired() {
            properties.push((name.to_owned(), property));
        }
    }
    Ok(properties)
}

fn run() -> Result<(), Box<dyn Error>> {
    let model_properties = schema_style_properties(SOURCE_MODEL_SCHEMA)?
        .into_iter()
        .map(|(property_name, property)| ModelLayoutFact {
            property: property_name,
            affects_geometry: dui_layout::property_affects_geometry(property),
            inherited: dui_layout::inherited(property),
        })
        .collect();
    let output = SupportFacts { model_properties };
    let stdout = io::stdout();
    let mut out = stdout.lock();
    serde_json::to_writer_pretty(&mut out, &output)?;
    writeln!(out)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    run()
}
