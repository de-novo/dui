//! Independent Window observations. Imported evidence contains text only.
//! The adapter never runs code or follows a URL from a reference file.
use super::{capture::decode, cases::Cases, records::text};
use crate::Result;
use serde::Deserialize;
use serde_json::Value;

pub(super) struct Reference {
    pub browser: String,
    pub base: String,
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

// Avoid attributing evidence to an engine family without a build number.
fn versioned(product: &str) -> bool {
    let Some((engine, version)) = product.rsplit_once(' ') else {
        return false;
    };
    engine.chars().any(char::is_alphabetic)
        && version
            .split('.')
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

pub(super) fn recorded(
    bytes: &[u8],
    assets: &Value,
    count: usize,
    cases: &Cases,
) -> Result<Reference> {
    // Serde structs also accept positional arrays. Require named objects
    // and reject duplicate keys before converting to the typed envelope.
    let input = super::evidence::from_str(std::str::from_utf8(bytes)?)?;
    if !input.is_object()
        || !input["cells"]
            .as_array()
            .is_some_and(|cells| cells.iter().all(Value::is_object))
    {
        return Err("expected a Web API reference object with named cells".into());
    }
    let file: Recorded = serde_json::from_value(input)?;
    let base = "https://dui.invalid/";
    if file.version != 1
        || file.origin != base
        || !versioned(&file.browser)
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
            || observation["origin"] != base.trim_end_matches('/')
        {
            return Err("reference context does not match the recorded viewport or origin".into());
        }
        observations.push(observation);
    }
    Ok(Reference {
        browser: file.browser,
        base: base.into(),
        observations,
    })
}

pub(super) fn chromium(capture: &Value, count: usize, cases: &Cases) -> Result<Reference> {
    let browser = text(&capture["browser"], "product")?.to_owned();
    if !versioned(&browser) {
        return Err("reference browser name and version required".into());
    }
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
    let mut base = None;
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
        // Capture serves the build on an ephemeral loopback port. Replay
        // that exact origin, without accepting an arbitrary server address.
        let origin = text(&reference, "origin")?;
        let port: u16 = origin
            .strip_prefix("http://127.0.0.1:")
            .ok_or("expected a local capture origin")?
            .parse()?;
        let url = format!("http://127.0.0.1:{port}/");
        if port == 0
            || origin != url.trim_end_matches('/')
            || reference["secure"] != true
            || base.as_ref().is_some_and(|previous| previous != &url)
        {
            return Err("inconsistent local reference origin".into());
        }
        base = Some(url);
        observations.push(reference);
    }
    Ok(Reference {
        browser,
        base: base.ok_or("missing capture origin")?,
        observations,
    })
}
