//! Independent Window observations. Imported evidence contains text only.
//! The adapter never runs code or follows a URL from a reference file.
use super::{capture::decode, cases::Cases, records::text};
use crate::Result;
use serde::Deserialize;
use serde_json::Value;

pub(super) struct Reference {
    pub browser: String,
    pub base: &'static str,
    pub observations: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recorded {
    version: u32,
    browser: String,
    origin: String,
    assets: Value,
    cells: Vec<Cell>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cell {
    width: u32,
    height: u32,
    errors: Vec<String>,
    fragments: Vec<String>,
}

pub(super) fn recorded(
    bytes: &[u8],
    assets: &Value,
    count: usize,
    cases: &Cases,
) -> Result<Reference> {
    let file: Recorded = serde_json::from_slice(bytes)?;
    let base = "https://dui.invalid/";
    if file.version != 1
        || file.origin != base
        || file.browser.trim().is_empty()
        || file.cells.is_empty()
    {
        return Err("invalid Web API reference metadata".into());
    }
    if &file.assets != assets {
        return Err("Web API reference uses different build artifacts".into());
    }
    let mut observations = Vec::new();
    for cell in file.cells {
        if !cell.errors.is_empty() || cell.fragments.iter().any(|part| !part.starts_with("DUI_")) {
            return Err("reference reported an error or unrelated text".into());
        }
        let observation = decode(cell.fragments.iter().map(String::as_str), count, cases)?;
        if observation["width"] != cell.width
            || observation["height"] != cell.height
            || observation["secure"] != true
        {
            return Err("reference context does not match the recorded viewport or origin".into());
        }
        observations.push(observation);
    }
    Ok(Reference {
        browser: file.browser,
        base,
        observations,
    })
}

pub(super) fn chromium(capture: &Value, count: usize, cases: &Cases) -> Result<Reference> {
    let browser = text(&capture["browser"], "product")?.to_owned();
    let cells = capture["cells"]
        .as_array()
        .ok_or("no independent reference captures")?;
    if cells.is_empty()
        || ["planned", "captured", "verified"]
            .iter()
            .any(|key| capture["coverage"][*key] != cells.len())
    {
        return Err("incomplete Chromium reference run".into());
    }
    let mut observations = Vec::new();
    for cell in cells {
        if cell["status"] != "verified" || cell["path"] != "/" {
            return Err("no verified root capture for the Web API fixture".into());
        }
        let tree = cell["observation"]["renderTree"]
            .as_array()
            .ok_or("missing reference tree")?;
        let reference = decode(tree.iter().filter_map(|n| n["text"].as_str()), count, cases)?;
        if cell["width"] != reference["width"] {
            return Err("inconsistent reference viewport".into());
        }
        observations.push(reference);
    }
    Ok(Reference {
        browser,
        base: "http://127.0.0.1/",
        observations,
    })
}
