//! Offline index of independent Web sources. No demo input or support verdict.
mod capture;
mod cases;
mod evidence;
mod idl;
mod realms;
mod records;
mod reference;
#[cfg(test)]
mod tests;
mod wpt;

use crate::Result;
use idl::Bindings;
use records::Inventory;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    fs::{self, File},
    io::{BufWriter, Write},
    path::Path,
};

const PIN: &str = include_str!("../../../../scripts/platforms/reference/web-inputs.v1.json");
const SECTIONS: [&str; 8] = [
    "algorithms",
    "cddl",
    "css",
    "dfns",
    "elements",
    "events",
    "idl",
    "idlparsed",
];

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn source_files(root: &Path) -> Result<Vec<String>> {
    let mut files = vec!["index.json".to_owned()];
    for section in SECTIONS {
        for entry in fs::read_dir(root.join(section))? {
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                return Err(format!("unexpected Webref entry {}", entry.path().display()).into());
            }
            let file = entry
                .file_name()
                .into_string()
                .map_err(|_| "non-UTF-8 Webref path")?;
            files.push(format!("{section}/{file}"));
        }
    }
    files.sort();
    Ok(files)
}

fn verify_pin(pin: &Value, files: &Map<String, String>, bcd: &[u8]) -> Result {
    let mut hash = Sha256::new();
    for (path, sha) in files {
        hash.update(format!("{path}\0{sha}\n"));
    }
    let got = format!("{:x}", hash.finalize());
    if pin["version"] != 1
        || pin["webref"]["files"] != files.len()
        || pin["webref"]["sha256"] != got
    {
        return Err(format!(
            "Webref input mismatch ({} files, sha256 {got})",
            files.len()
        )
        .into());
    }
    if pin["bcd"]["sha256"] != digest(bcd) {
        return Err("browser-compat-data input mismatch".into());
    }
    Ok(())
}

fn write_lines(path: &Path, values: impl IntoIterator<Item = impl serde::Serialize>) -> Result {
    let mut out = BufWriter::new(File::create(path)?);
    for row in values {
        serde_json::to_writer(&mut out, &row)?;
        out.write_all(b"\n")?;
    }
    out.flush()?;
    Ok(())
}

enum Replay<'a> {
    Window(&'a Path),
    Worker(&'a Path),
}

enum Mode<'a> {
    Index,
    Fixture,
    Capture,
    Reference(&'a Path),
    Wpt(&'a Path, Option<Replay<'a>>),
}

pub(super) const USAGE: &str = "web-api <webref-ed> <bcd-data.json> <output> [--fixture | --capture | --reference <file> | --wpt <manifest.json> [--run-window <wpt-root> | --run-worker <wpt-root>]]";

pub fn run(args: &[String]) -> Result {
    let usage = format!("usage: dui-check {USAGE}");
    let [root, bcd, output, flags @ ..] = args else {
        return Err(usage.into());
    };
    let mode = match flags {
        [] => Mode::Index,
        [flag] if flag == "--fixture" => Mode::Fixture,
        [flag] if flag == "--capture" => Mode::Capture,
        [flag, file] if flag == "--wpt" => Mode::Wpt(Path::new(file), None),
        [flag, file, run, checkout] if flag == "--wpt" && run == "--run-window" => {
            Mode::Wpt(Path::new(file), Some(Replay::Window(Path::new(checkout))))
        }
        [flag, file, run, checkout] if flag == "--wpt" && run == "--run-worker" => {
            Mode::Wpt(Path::new(file), Some(Replay::Worker(Path::new(checkout))))
        }
        [flag, file] if flag == "--reference" => Mode::Reference(Path::new(file)),
        _ => return Err(usage.into()),
    };
    let root = Path::new(root);
    let output = Path::new(output);
    if output.exists() {
        return Err("use a new output directory to prevent stale evidence".into());
    }
    let pin: Value = serde_json::from_str(PIN)?;
    let mut files = Map::new();
    let mut inventory = Inventory::default();
    let mut bindings = Bindings::default();
    for path in source_files(root)? {
        let bytes = fs::read(root.join(&path))?;
        files.insert(path.clone(), digest(&bytes));
        if path.ends_with(".json") {
            let data: Value = serde_json::from_slice(&bytes)?;
            if path.starts_with("idlparsed/") {
                bindings.read(&mut inventory, &path, &data)?;
            } else {
                inventory.read(&path, &data)?;
            }
        }
    }
    let bytes = fs::read(bcd)?;
    verify_pin(&pin, &files, &bytes)?;
    let data: Value = serde_json::from_slice(&bytes)?;
    if data["__meta"]["version"] != pin["bcd"]["version"] {
        return Err("unexpected browser-compat-data edition".into());
    }
    inventory.compatibility(&data, "", "")?;
    drop((data, bytes));
    let probes = bindings.probes()?;
    drop(bindings);
    let cases = cases::resolve(cases::MANIFEST, &probes)?;
    let (realm_rows, realm_summary) = realms::index(&inventory, &probes)?;
    let tests = if let Mode::Wpt(path, _) = mode {
        Some(wpt::index(&inventory, &fs::read(path)?)?)
    } else {
        None
    };
    let summary = json!({
        "inputs": pin,
        "counts": inventory.counts,
        "specsWithoutCrawl": inventory.uncrawled,
        "specsWithoutTestPaths": inventory.no_tests,
        "realms": realm_summary,
        "windowProbes": probes.len(),
        "behaviorCases": cases.len(),
        "supportDenominator": null,
        "qualification": "blocked",
    });

    // A concurrent run must not be allowed to overwrite any evidence.
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(output)?;
    write_lines(&output.join("inventory.jsonl"), inventory.rows.values())?;
    write_lines(&output.join("realms.jsonl"), realm_rows.iter())?;
    write_lines(&output.join("globals.jsonl"), realm_rows.globals.iter())?;
    drop((inventory, realm_rows));
    fs::write(
        output.join("sources.json"),
        serde_json::to_vec_pretty(&files)?,
    )?;
    fs::write(output.join("window.json"), serde_json::to_vec(&probes)?)?;
    fs::write(
        output.join("cases.json"),
        serde_json::to_vec_pretty(&cases)?,
    )?;
    fs::write(
        output.join("summary.json"),
        serde_json::to_vec_pretty(&summary)?,
    )?;
    let result = match mode {
        Mode::Index => summary,
        Mode::Wpt(_, checkout) => {
            let (sources, report) = tests.ok_or("missing WPT results")?;
            write_lines(&output.join("wpt-sources.jsonl"), sources.iter())?;
            fs::write(
                output.join("wpt-summary.json"),
                serde_json::to_vec_pretty(&report)?,
            )?;
            match checkout {
                Some(Replay::Window(root)) => wpt::run(&sources, root, output)?,
                Some(Replay::Worker(root)) => wpt::run_worker(&sources, root, output)?,
                None => report,
            }
        }
        Mode::Fixture => capture::fixture(output, &probes)?,
        Mode::Capture => capture::run(output, &probes, &cases, None)?,
        Mode::Reference(path) => capture::run(output, &probes, &cases, Some(path))?,
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
