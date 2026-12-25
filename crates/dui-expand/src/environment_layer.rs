//! The environment facts a screen is expanded in: language, resources, scrollbars and font
//! minimums.

use crate::environment;
use crate::options::{ExpandError, InputEnvironment, ResourceAvailability, error};
use dui_core::source_model as sm;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Select Chromium's measured default font-size minimums for one host platform and
/// browser UI language. The values and their applicability live in the versioned
/// Chromium UA baseline rather than in expansion code. This is only the default
/// resource selection: an explicit state `fontMinimums` input is the profile override
/// and wins over this value.
pub fn chromium_font_size_minimums(
    platform: &str,
    ui_language: Option<&str>,
) -> Option<sm::FontSizeMinimums> {
    let baseline: Value = serde_json::from_str(dui_css::ua::CHROMIUM_UA_BASELINE).ok()?;
    let data = baseline.get("fontSizeMinimums")?;
    let platform_data = data.get("platformDefaults")?.get(platform)?;
    let integer = |object: &Value, key: &str| -> Option<u32> {
        let value = object.get(key)?.as_u64()?;
        u32::try_from(value).ok()
    };
    let mut minimums = sm::FontSizeMinimums {
        hard_px: integer(platform_data, "hardPx")?,
        logical_px: integer(platform_data, "logicalPx")?,
    };
    if let Some(language) = ui_language
        && let Some(primary) = language.split('-').next()
        && let Some(overrides) = data
            .get("uiLanguageLogicalOverridesPx")
            .and_then(Value::as_object)
    {
        for (language_override, logical) in overrides {
            if primary.eq_ignore_ascii_case(language_override)
                && let Some(logical) = logical.as_u64().and_then(|value| u32::try_from(value).ok())
            {
                minimums.logical_px = logical;
            }
        }
    }
    Some(minimums)
}

pub fn valid_bcp47_language_tag(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let Some(primary) = parts.next() else {
        return false;
    };
    if !(2..=8).contains(&primary.len()) || !primary.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    parts.all(|part| {
        (1..=8).contains(&part.len()) && part.chars().all(|c| c.is_ascii_alphanumeric())
    })
}

pub(crate) fn layer_environment(
    entry: &Map<String, Value>,
    selected: &str,
    environment: &mut InputEnvironment,
) -> Result<(), ExpandError> {
    let Some(raw) = entry.get("environment") else {
        return Ok(());
    };
    let object = raw.as_object().ok_or_else(|| {
        error(format!(
            "sourceInputs state {selected:?}.environment must be an object"
        ))
    })?;
    for key in object.keys() {
        if !matches!(
            key.as_str(),
            "language"
                | "operatingSystem"
                | "resources"
                | "fontMinimums"
                | "scrollbar"
                | "safeArea"
        ) {
            return Err(error(format!(
                "sourceInputs state {selected:?}.environment has unknown field {key:?}"
            )));
        }
    }
    if let Some(language) = object.get("language") {
        match language {
            Value::Null => {
                environment.language = None;
                environment.language_source = sm::LanguageSource::State;
            }
            Value::String(tag) if valid_bcp47_language_tag(tag) => {
                environment.language = Some(tag.clone());
                environment.language_source = sm::LanguageSource::State;
            }
            _ => {
                return Err(error(format!(
                    "sourceInputs state {selected:?}.environment.language must be a BCP 47 tag or null"
                )));
            }
        }
    }
    if let Some(minimums) = object.get("fontMinimums") {
        environment.font_minimums = Some(font_minimums(minimums, selected)?);
    }
    if let Some(scrollbar) = object.get("scrollbar") {
        environment.scrollbar = Some(scrollbar_environment(scrollbar, selected)?);
    }
    if let Some(raw) = object.get("operatingSystem") {
        let system = serde_json::from_value(raw.clone()).map_err(|_| {
            error(format!(
                "sourceInputs state {selected:?}.environment.operatingSystem must be \"macos\", \"windows\" or \"linux\""
            ))
        })?;
        environment.operating_system = Some(system);
    }
    if let Some(raw) = object.get("safeArea") {
        environment.safe_area = Some(environment::safe_area_input(raw).map_err(|problem| {
            error(format!(
                "sourceInputs state {selected:?}.environment.safeArea {problem}"
            ))
        })?);
    }
    if let Some(resources) = object.get("resources") {
        layer_resources(resources, selected, &mut environment.resources)?;
    }
    Ok(())
}

fn font_minimums(
    raw_minimums: &Value,
    selected: &str,
) -> Result<sm::FontSizeMinimums, ExpandError> {
    let minimums = raw_minimums.as_object().ok_or_else(|| {
        error(format!(
            "sourceInputs state {selected:?}.environment.fontMinimums must be an object"
        ))
    })?;
    for key in minimums.keys() {
        if key != "hardPx" && key != "logicalPx" {
            return Err(error(format!(
                "sourceInputs state {selected:?}.environment.fontMinimums has unknown field {key:?}"
            )));
        }
    }
    let integer = |key: &str| -> Result<u32, ExpandError> {
        minimums
            .get(key)
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| {
                error(format!(
                    "sourceInputs state {selected:?}.environment.fontMinimums.{key} must be a non-negative integer"
                ))
            })
    };
    Ok(sm::FontSizeMinimums {
        hard_px: integer("hardPx")?,
        logical_px: integer("logicalPx")?,
    })
}

fn scrollbar_environment(
    raw_scrollbar: &Value,
    selected: &str,
) -> Result<sm::ScrollbarEnvironment, ExpandError> {
    let scrollbar = raw_scrollbar.as_object().ok_or_else(|| {
        error(format!(
            "sourceInputs state {selected:?}.environment.scrollbar must be an object"
        ))
    })?;
    for key in scrollbar.keys() {
        if key != "type" && key != "autoThickness" && key != "thinThickness" {
            return Err(error(format!(
                "sourceInputs state {selected:?}.environment.scrollbar has unknown field {key:?}"
            )));
        }
    }
    let Some(kind) = scrollbar.get("type").and_then(Value::as_str) else {
        return Err(error(format!(
            "sourceInputs state {selected:?}.environment.scrollbar.type must be \"classic\" or \"overlay\""
        )));
    };
    let kind = match kind {
        "classic" => sm::ScrollbarType::Classic,
        "overlay" => sm::ScrollbarType::Overlay,
        _ => {
            return Err(error(format!(
                "sourceInputs state {selected:?}.environment.scrollbar.type must be \"classic\" or \"overlay\""
            )));
        }
    };
    let thickness = |key: &str| -> Result<Option<f64>, ExpandError> {
        scrollbar
            .get(key)
            .map(|value| {
                value.as_f64().filter(|number| number.is_finite() && *number > 0.0).ok_or_else(|| {
                    error(format!(
                        "sourceInputs state {selected:?}.environment.scrollbar.{key} must be a positive finite number"
                    ))
                })
            })
            .transpose()
    };
    Ok(sm::ScrollbarEnvironment {
        kind,
        auto_thickness: thickness("autoThickness")?,
        thin_thickness: thickness("thinThickness")?,
    })
}

fn layer_resources(
    resources: &Value,
    selected: &str,
    known: &mut BTreeMap<String, ResourceAvailability>,
) -> Result<(), ExpandError> {
    let resources = resources.as_object().ok_or_else(|| {
        error(format!(
            "sourceInputs state {selected:?}.environment.resources must be an object"
        ))
    })?;
    for (resource, availability) in resources {
        if resource.is_empty() {
            return Err(error(format!(
                "sourceInputs state {selected:?}.environment.resources has an empty resource key"
            )));
        }
        let Some(availability) = availability.as_str().and_then(ResourceAvailability::parse) else {
            return Err(error(format!(
                "sourceInputs state {selected:?}.environment.resources.{resource} must be loaded, failed, or unknown"
            )));
        };
        known.insert(resource.clone(), availability);
    }
    Ok(())
}
