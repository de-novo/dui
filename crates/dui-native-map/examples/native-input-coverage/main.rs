//! Run by the platform converter tests after building the native-map Wasm bridge.
//! Require a removal witness per spelling, and per destination for bundles.
//! This proves conversion reachability only.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

mod companions;
mod inputs;
mod output;
#[path = "../samples/mod.rs"]
mod samples;

use inputs::{Case, Catalog};
use output::Element;
use serde::de::DeserializeOwned;
use std::{
    env,
    io::Write,
    process::{Command, Stdio},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const CONVERT: &str = r#"
import { readFileSync } from "node:fs";
import { convertElements } from "./adapters/native-map/offline-styles.mts";
process.stdout.write(JSON.stringify(convertElements(JSON.parse(readFileSync(0, "utf8")))));
"#;

fn node<T: DeserializeOwned>(script: &str, input: &[u8]) -> Result<T> {
    let mut child = Command::new(
        env::args_os()
            .nth(1)
            .filter(|v| !v.to_string_lossy().starts_with("--"))
            .unwrap_or_else(|| "node".into()),
    )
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
    let elements = samples::elements();
    if let Some(mode @ ("--write" | "--dump" | "--facts")) = env::args().nth(1).as_deref() {
        if mode == "--facts" {
            println!("{}", serde_json::to_string(&elements)?);
            return Ok(());
        }
        let results: Vec<serde_json::Value> = node(CONVERT, &serde_json::to_vec(&elements)?)?;
        let data = samples::records(&results);
        if mode == "--write" {
            let mut output = Vec::new();
            let format = serde_json::ser::PrettyFormatter::with_indent(b" ");
            serde::Serialize::serialize(
                &data,
                &mut serde_json::Serializer::with_formatter(&mut output, format),
            )?;
            output.push(b'\n');
            std::fs::write("fixtures/native-styles/samples.json", output)?;
        } else {
            println!("{data}")
        }
        return Ok(());
    }
    let catalog = Catalog::read()?;
    let mut cases = inputs::cases(&catalog, elements)?;
    cases.extend(inputs::controls());
    let mut missing = catalog.destinations.clone();
    // Send the full list and the identical list minus exactly one occurrence. In
    // particular, a group may need its subject in the middle, not at the end.
    let pairs: Vec<_> = cases.iter().flat_map(Case::pair).collect();
    let results: Vec<Element> = node(CONVERT, &serde_json::to_vec(&pairs)?)?;
    if results.len() != pairs.len() {
        return Err("native converter did not return one result per element".into());
    }
    for (case, [full, control]) in cases.iter().zip(results.as_chunks::<2>().0) {
        let properties = catalog
            .destinations
            .get(&case.id)
            .ok_or_else(|| format!("missing matrix route for control {}", case.id))?;
        let changes = output::changes(full, control, properties, catalog.defaults(&case.id))?;
        if let Some(expected) = case.expected {
            assert_eq!(
                changes,
                expected.iter().copied().collect(),
                "negative control for {}",
                case.id
            );
        } else if catalog.bundles.contains_key(&case.id) {
            // One member cannot prove any other property of a bundle. Require
            // each destination to change with only that source present.
            if case.isolated()
                && let Some(needed) = missing.get_mut(&case.id)
            {
                needed.retain(|name| !changes.contains(name.as_str()));
                if needed.is_empty() {
                    missing.remove(&case.id);
                }
            }
        } else if !changes.is_empty() {
            missing.remove(&case.id);
        }
    }
    if !missing.is_empty() {
        for (id, props) in &missing {
            let count = cases
                .iter()
                .filter(|c| c.expected.is_none() && c.id == *id)
                .count();
            eprintln!("{id}: no attributable typed change in {count} cases for {props:?}");
        }
        return Err(format!("{} native inputs lack a witness", missing.len()).into());
    }
    companions::check()?;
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
