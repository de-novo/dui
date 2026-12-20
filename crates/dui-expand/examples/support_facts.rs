use dui_core::source_model as sm;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Write};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SupportFacts {
    model_properties: Vec<ModelCssFact>,
    chrome_properties: Vec<ChromeCssFact>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelCssFact {
    property: String,
    css_property: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChromeCssFact {
    css_property: String,
    handled: bool,
    model_properties: Vec<sm::StyleProperty>,
    affected_model_properties: Vec<sm::StyleProperty>,
    decomposed_css_properties: Vec<String>,
    logical_competitors: Vec<String>,
    effective_model_properties: Vec<sm::StyleProperty>,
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
        properties.push((name.to_owned(), property));
    }
    Ok(properties)
}

fn decomposed_css_properties(css_property: &str) -> Vec<String> {
    let from = sm::StyleSource {
        syntax: sm::StyleSyntax::Stylesheet,
        text: format!("{css_property}: initial;"),
        location: sm::Location {
            file: "<support-facts>".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 0,
        },
    };
    let declaration = dui_css::expand_declaration(css_property, "initial", false, from);
    declaration
        .longhands
        .iter()
        .chain(declaration.omitted_longhand_resets.iter())
        .map(|longhand| longhand.css_property.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn collect_effective_model_properties(
    css_property: &str,
    seen: &mut BTreeSet<String>,
    out: &mut BTreeSet<sm::StyleProperty>,
) {
    if !seen.insert(css_property.to_owned()) {
        return;
    }
    out.extend(dui_expand::model_properties_for_css_property(css_property));
    out.extend(dui_expand::font_shaping_model_properties_for_css_property(
        css_property,
    ));
    out.extend(dui_css::properties::affected(css_property));
    for competitor in dui_expand::logical_competitors_for_css_property(css_property) {
        out.extend(dui_expand::model_properties_for_css_property(&competitor));
        out.extend(dui_expand::font_shaping_model_properties_for_css_property(
            &competitor,
        ));
    }
    for decomposed in decomposed_css_properties(css_property) {
        collect_effective_model_properties(&decomposed, seen, out);
    }
}

fn effective_model_properties(css_property: &str) -> Vec<sm::StyleProperty> {
    let mut seen = BTreeSet::new();
    let mut out = BTreeSet::new();
    collect_effective_model_properties(css_property, &mut seen, &mut out);
    out.into_iter().collect()
}

fn chrome_property_names(chrome_text: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let chrome: Value = serde_json::from_str(chrome_text)?;
    let properties = chrome
        .get("properties")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid_data("Chrome support data has no properties object"))?;
    let mut names = Vec::with_capacity(properties.len());
    for (name, measured) in properties {
        if !measured.is_boolean() {
            return Err(
                invalid_data(format!("Chrome support entry {name} is not a boolean")).into(),
            );
        }
        names.push(name.clone());
    }
    names.sort();
    Ok(names)
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let (schema_path, chrome_path) = match (args.next(), args.next()) {
        (Some(schema_path), Some(chrome_path)) => (schema_path, chrome_path),
        _ => {
            return Err(invalid_data(
                "usage: support-facts <source-model-schema.json> <browser-chromium-support.json>",
            )
            .into());
        }
    };
    let schema_text = fs::read_to_string(schema_path)?;
    let chrome_text = fs::read_to_string(chrome_path)?;
    let model_properties = schema_style_properties(&schema_text)?
        .into_iter()
        .map(|(property_name, property)| ModelCssFact {
            property: property_name,
            css_property: dui_expand::style_css_property(property),
        })
        .collect();
    let chrome_properties = chrome_property_names(&chrome_text)?
        .into_iter()
        .map(|css_property| ChromeCssFact {
            handled: dui_expand::is_handled_css_property(&css_property),
            model_properties: dui_expand::model_properties_for_css_property(&css_property),
            affected_model_properties: dui_css::properties::affected(&css_property),
            decomposed_css_properties: decomposed_css_properties(&css_property),
            logical_competitors: dui_expand::logical_competitors_for_css_property(&css_property),
            effective_model_properties: effective_model_properties(&css_property),
            css_property,
        })
        .collect();
    let output = SupportFacts {
        model_properties,
        chrome_properties,
    };
    let stdout = io::stdout();
    let mut out = stdout.lock();
    serde_json::to_writer_pretty(&mut out, &output)?;
    writeln!(out)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    run()
}
