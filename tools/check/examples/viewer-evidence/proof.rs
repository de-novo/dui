//! Independent observations: the shape of a measurement, and how separate files combine.
use crate::{
    Result,
    files::{is_digest, trim},
    json::{Json, obj},
};
use std::collections::HashMap;

pub const INTERACTIONS: [&str; 3] = ["lazyLoad", "scroll", "stateChange"];

pub fn require(ok: bool, message: impl Into<String>) -> Result {
    if ok {
        Ok(())
    } else {
        Err(message.into().into())
    }
}

/// A finite, non-negative quantity.
pub fn quantity(value: &Json) -> Option<f64> {
    value
        .num()
        .filter(|value| value.is_finite() && *value >= 0.0)
}

pub fn named(value: &Json) -> bool {
    value
        .str()
        .is_some_and(|text| !text.is_empty() && trim(text) == text)
}

/// Index items by identity. The identity must be unique.
pub fn unique<'a>(
    items: impl IntoIterator<Item = &'a Json>,
    identity: impl Fn(&Json) -> String,
    label: &str,
) -> Result<HashMap<String, &'a Json>> {
    let mut entries = HashMap::new();
    for item in items {
        let fresh = entries.insert(identity(item), item).is_none();
        require(fresh, format!("Duplicate {label}"))?;
    }
    Ok(entries)
}

pub fn text(value: &Json) -> String {
    value.str().map_or_else(|| value.text(), String::from)
}

pub fn check(row: &Json) -> Result {
    let every = |keys: &[&str], valid: &dyn Fn(&Json) -> bool| -> Result {
        for key in keys {
            require(!row.has(key) || valid(&row[*key]), format!("Invalid {key}"))?;
        }
        Ok(())
    };
    every(&["rendered", "localeMatched"], &|value| {
        value.bool().is_some()
    })?;
    every(&["falseVerified", "criticalMissing"], &|value| {
        value.count().is_some()
    })?;
    let ssim = &row["ssim"];
    require(
        !row.has("ssim") || quantity(ssim).is_some_and(|ssim| ssim <= 1.0),
        "Invalid SSIM",
    )?;
    let errors = row["geometryErrorsPx"].arr();
    let measured = |errors: &[Json]| {
        errors
            .iter()
            .all(|error| error.is_null() || quantity(error).is_some())
    };
    require(
        !row.has("geometryErrorsPx") || errors.is_some_and(measured),
        "Invalid geometry error",
    )?;
    let dynamic = &row["dynamic"];
    let known = |(name, value): &(String, Json)| {
        INTERACTIONS.contains(&name.as_str()) && value.bool().is_some()
    };
    require(
        !row.has("dynamic") || (dynamic.is_object() && dynamic.entries().iter().all(known)),
        "Invalid dynamic observation",
    )
}

/// Pixel comparison, independent observation and load measurement are collected
/// separately. Never let the order of files select a winner.
pub fn combine(parts: &[Json]) -> Result<Json> {
    let campaign = parts.first().map_or(&Json::Undef, |part| &part["campaign"]);
    require(is_digest(campaign), "Missing proof campaign")?;
    let mut order: Vec<String> = Vec::new();
    let mut cases: HashMap<String, Json> = HashMap::new();
    let mut result = obj! { "version" => 1.0, "campaign" => campaign };
    for part in parts {
        require(
            part["version"].num() == Some(1.0)
                && part["campaign"] == *campaign
                && part["cases"].arr().is_some(),
            "Evidence does not match this campaign",
        )?;
        // Timing samples and safety counts describe a single workload. A CPU model and
        // platform string cannot establish that two runs were one.
        if part.has("benchmark") || part.has("workload") {
            require(!result.has("benchmark"), "Multiple benchmark runs")?;
            require(part["benchmark"].is_object(), "Missing benchmark")?;
            result.set("benchmark", &part["benchmark"]);
            result.set("workload", &part["workload"]);
        }
        let rows = part["cases"].items();
        unique(rows, |row| text(&row["evidenceKey"]), "measurement")?;
        for row in rows {
            require(is_digest(&row["evidenceKey"]), "Invalid measurement key")?;
            check(row)?;
            require(
                row.has("geometryErrorsPx") == row.has("probes"),
                "Incomplete geometry evidence",
            )?;
            let id = text(&row["evidenceKey"]);
            let merged = cases.entry(id.clone()).or_insert_with(|| {
                order.push(id.clone());
                obj! { "evidenceKey" => id }
            });
            for (field, value) in row.entries() {
                match field.as_str() {
                    "evidenceKey" => {}
                    "dynamic" => {
                        let mut dynamic = merged["dynamic"].clone();
                        if dynamic.is_undef() {
                            dynamic = obj! {};
                        }
                        for (name, observed) in value.entries() {
                            require(
                                !dynamic.has(name),
                                format!("Duplicate interaction observation {name}"),
                            )?;
                            dynamic.set(name.as_str(), observed);
                        }
                        merged.set("dynamic", dynamic);
                    }
                    _ => {
                        require(
                            !merged.has(field),
                            format!("Duplicate measurement field {field}"),
                        )?;
                        merged.set(field.as_str(), value);
                    }
                }
            }
        }
    }
    let cases: Vec<Json> = order.iter().filter_map(|id| cases.remove(id)).collect();
    result.set("cases", cases);
    Ok(result)
}
