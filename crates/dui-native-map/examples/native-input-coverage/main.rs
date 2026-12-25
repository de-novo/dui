//! Run by the platform converter tests after building the native-map Wasm bridge.
//! One successful removal comparison per linked spelling proves reachability only.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

mod inputs;
mod output;

use inputs::{Case, Catalog};
use output::Element;
use serde::de::DeserializeOwned;
use std::{
    env,
    io::Write,
    process::{Command, Stdio},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// Keep the existing sample generator and converter as the only JavaScript entry points.
const SAMPLES: &str = r#"
import { sampleRows } from "./scripts/platforms/native-samples.mjs";
process.stdout.write(JSON.stringify(sampleRows().map(row => row.facts)));
"#;
const CONVERT: &str = r#"
import { readFileSync } from "node:fs";
import { convertElements } from "./scripts/platforms/convert.mjs";
process.stdout.write(JSON.stringify(convertElements(JSON.parse(readFileSync(0, "utf8")))));
"#;

fn node<T: DeserializeOwned>(script: &str, input: &[u8]) -> Result<T> {
    let mut child = Command::new(env::args_os().nth(1).unwrap_or_else(|| "node".into()))
        .args(["--input-type=module", "-e", script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("missing converter stdin")?
        .write_all(input)?;
    let result = child.wait_with_output()?;
    if !result.status.success() {
        return Err(format!("native converter exited with {}", result.status).into());
    }
    Ok(serde_json::from_slice(&result.stdout)?)
}

fn main() -> Result<()> {
    let catalog = Catalog::read()?;
    let mut cases = inputs::cases(&catalog, node(SAMPLES, &[])?)?;
    let controls = cases.len();
    let expected: Vec<_> = inputs::controls()
        .map(|(case, expected)| {
            cases.push(case);
            expected
        })
        .collect();
    let mut missing = catalog.destinations.clone();
    // Send the full list and the identical list minus exactly one occurrence. In
    // particular, a group may need its subject in the middle, not at the end.
    let pairs: Vec<_> = cases.iter().flat_map(Case::pair).collect();
    let results: Vec<Element> = node(CONVERT, &serde_json::to_vec(&pairs)?)?;
    if results.len() != pairs.len() {
        return Err("native converter did not return one result per element".into());
    }
    for (index, (case, pair)) in cases.iter().zip(results.chunks_exact(2)).enumerate() {
        let properties = &catalog.destinations[&case.id];
        let changes = output::changes(&pair[0], &pair[1], properties, catalog.defaults(&case.id))?;
        if index >= controls {
            assert_eq!(
                changes,
                expected[index - controls].into_iter().collect(),
                "negative control for {}",
                case.id
            );
        } else if !changes.is_empty() {
            missing.remove(&case.id);
        }
    }
    if !missing.is_empty() {
        for (id, props) in &missing {
            let count = cases[..controls].iter().filter(|c| c.id == *id).count();
            eprintln!("{id}: no attributable typed change in {count} cases for {props:?}");
        }
        return Err(format!("{} native inputs lack a witness", missing.len()).into());
    }
    println!(
        "{} linked native inputs ({} aliases) changed accepted v1 values in removal comparisons",
        catalog.destinations.len(),
        catalog
            .destinations
            .keys()
            .filter(|id| catalog.aliases.contains_key(*id))
            .count()
    );
    Ok(())
}
