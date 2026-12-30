//! Writes the fixtures of every cell and the web column `rules/render/web.json`.
//!
//! The scenes of the cells are still written in TypeScript: `dist/generate.js` reads the
//! plan on stdin and answers with one line of model, spec and mapping for each cell it draws.
use crate::{
    Result, adapter_root,
    cells::{self, Cell, Derived},
    column::column_cells,
    read_json, repo_root, shown,
    store::FixtureWriter,
    unproven::Unproven,
    verdicts::{Verdict, Verdicts},
};
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    env, fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};

/// The first line a command prints, or why it printed none.
fn output(command: &str, args: &[&str]) -> Result<String> {
    let done = Command::new(command)
        .args(args)
        .current_dir(repo_root())
        .stderr(Stdio::null())
        .output()
        .map_err(|error| format!("{command}: {error}"))?;
    if !done.status.success() {
        return Err(format!("{command} {}: {}", args.join(" "), done.status).into());
    }
    Ok(String::from_utf8(done.stdout)?.trim().to_owned())
}

fn chrome_version() -> String {
    let named = ["DUI_CHROME", "CHROME_PATH"]
        .into_iter()
        .filter_map(|name| env::var(name).ok());
    let usual = [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/usr/bin/google-chrome",
        "/usr/bin/google-chrome-stable",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
    ];
    let chrome = named
        .chain(usual.map(str::to_owned))
        .find(|path| path.contains('/') && Path::new(path).exists())
        .unwrap_or_else(|| "google-chrome".to_owned());
    match output(&chrome, &["--version"]) {
        Ok(version) => version.trim_start_matches("Google Chrome ").to_owned(),
        Err(_) => "unknown".to_owned(),
    }
}

/// The renderer and machine a new column is recorded with.
fn renderer() -> Result<Value> {
    let platform = if cfg!(target_os = "macos") {
        format!("macOS {}", output("sw_vers", &["-productVersion"])?)
    } else {
        format!(
            "{} {}",
            output("uname", &["-s"])?,
            output("uname", &["-r"])?
        )
    };
    let machine = output("uname", &["-m"])?;
    Ok(json!({
        "name": "Google Chrome",
        "version": chrome_version(),
        "environment": format!(
            "{platform} {machine}; Chrome headless PNG capture at device scale factor 1; \
             fixture font scale 1.5; viewports 390x844 and 1440x920"
        ),
    }))
}

fn source_model_commit() -> Result<String> {
    output("git", &["rev-parse", "origin/main"])
        .or_else(|_| output("git", &["rev-parse", "HEAD"]))
        .map_err(|_| "unable to resolve git commit for sourceModelCommit".into())
}

/// The values of every `--drop <cell>` of the call, and whether it asks for new metadata.
fn options(args: &[String]) -> Result<(Vec<String>, bool)> {
    let (mut dropped, mut refresh) = (Vec::new(), false);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--drop" => dropped.push(args.next().ok_or("--drop needs a cell")?.clone()),
            "--refresh-metadata" => refresh = true,
            _ => return Err(format!("unknown option {arg}").into()),
        }
    }
    Ok((dropped, refresh))
}

/// What the scenes need to know: the cells to draw in the order of the column, and for each
/// property whether it takes any text and its words. The contrast of a keyword cell is the
/// first other keyword, so the words stand in the order of the column too.
fn plan(derived: &mut Derived, cells: &[Cell], drawn: &[&Cell]) -> Value {
    let place: HashMap<&str, usize> = cells
        .iter()
        .enumerate()
        .map(|(index, cell)| (cell.id.as_str(), index))
        .collect();
    let mut acceptance = Map::new();
    for property in &derived.properties {
        let Some(accepted) = derived.acceptance.get_mut(property) else {
            continue;
        };
        // Its cells are listed by hand, in another order than its words.
        if property != "whiteSpace" {
            accepted.keywords.sort_by_key(|word| {
                place
                    .get(format!("style.{property}={word}").as_str())
                    .copied()
                    .unwrap_or_default()
            });
        }
        let own = json!({
            "freeText": accepted.takes("freeText"),
            "keywords": accepted.keywords,
        });
        acceptance.insert(property.clone(), own);
    }
    let drawn: Vec<Value> = drawn.iter().map(|cell| cell.to_json()).collect();
    json!({ "cells": drawn, "acceptance": acceptance })
}

/// Runs the TypeScript scenes and hands each drawn cell to `store`.
fn draw(plan: &Value, mut store: impl FnMut(Value) -> Result<()>) -> Result<()> {
    let mut child = Command::new("node")
        .arg(adapter_root().join("dist/generate.js"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("node: {error}"))?;
    // The scenes read the whole plan before they write.
    child
        .stdin
        .take()
        .ok_or("the scenes have no input")?
        .write_all(plan.to_string().as_bytes())?;
    let lines = BufReader::new(child.stdout.take().ok_or("the scenes have no output")?);
    for line in lines.lines() {
        store(serde_json::from_str(&line?)?)?;
    }
    let status = child.wait()?;
    if !status.success() {
        return Err(format!("dist/generate.js: {status}").into());
    }
    Ok(())
}

/// A cell name as one word of a shell command.
fn quoted(cell: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"._=:-".contains(&byte);
    if cell.bytes().all(plain) {
        cell.to_owned()
    } else {
        format!("'{}'", cell.replace('\'', "'\\''"))
    }
}

pub fn run(args: &[String]) -> Result<()> {
    let (dropped, refresh) = options(args)?;
    let column_path = repo_root().join("rules/render/web.json");
    let committed = if column_path.exists() {
        read_json(&column_path)?
    } else {
        json!({ "cells": [] })
    };
    let order: Vec<String> = committed["cells"]
        .as_array()
        .ok_or("the committed column has no cells")?
        .iter()
        .filter_map(|row| row["cell"].as_str().map(str::to_owned))
        .collect();
    let mut derived = cells::derive()?;
    let cells = column_cells(std::mem::take(&mut derived.cells), &order, &dropped)?;
    let unproven = Unproven::load()?;
    let pictures = Verdicts::load()?;
    if let Some(cell) = pictures.unknown(&cells).first() {
        return Err(format!("picture-check.json: the column has no cell {cell}").into());
    }
    let takes_inherit = |cell: &Cell| {
        cell.property
            .as_ref()
            .and_then(|property| derived.acceptance.get(property))
            .is_some_and(|accepted| accepted.takes("inherit"))
    };
    let verdicts: Vec<(Option<&str>, bool)> = cells
        .iter()
        .map(|cell| {
            let inherit = takes_inherit(cell);
            (
                unproven.reason(cell, inherit),
                unproven.skips_fixture(cell, inherit),
            )
        })
        .collect();
    let drawn: Vec<&Cell> = cells
        .iter()
        .zip(&verdicts)
        .filter(|(_, (_, skipped))| !skipped)
        .map(|(cell, _)| cell)
        .collect();

    let mut fixtures = FixtureWriter::open()?;
    let mut proofs: HashMap<String, (Value, String)> = HashMap::new();
    // The scenes of `shown.rs` come first. TypeScript draws the rest.
    let mut ours = Vec::new();
    let mut rest = Vec::new();
    for cell in &drawn {
        match shown::draw(cell)? {
            Some(built) => ours.push(built),
            None => rest.push(*cell),
        }
    }
    let mut store = |mut built: Value| {
        let id = built["cell"]
            .as_str()
            .ok_or("a drawn cell has no name")?
            .to_owned();
        let reference = fixtures.write(&id, built["model"].take(), built["spec"].take())?;
        proofs.insert(id, (built["mapping"].take(), reference));
        Ok(())
    };
    for built in ours {
        store(built)?;
    }
    draw(&plan(&mut derived, &cells, &rest), store)?;
    if let Some(missing) = drawn.iter().find(|cell| !proofs.contains_key(&cell.id)) {
        return Err(format!("{}: no scene draws the cell", missing.id).into());
    }
    let generated = proofs.len();
    let (mut unsupported, mut unverified) = (0, 0);
    let rows: Vec<Value> = cells
        .iter()
        .zip(verdicts)
        .map(|(cell, (reason, _))| {
            let mut row = json!({ "cell": cell.id });
            row["status"] = json!("supported");
            if let Some(reason) = reason {
                unsupported += 1;
                row["status"] = json!("unsupported");
                row["reason"] = json!(reason);
            } else if let Some(verdict) = pictures.of(cell) {
                let Verdict {
                    status,
                    reason,
                    detail,
                } = verdict;
                unsupported += usize::from(status == "unsupported");
                unverified += usize::from(status == "unverified");
                row["status"] = json!(status);
                row["reason"] = json!(reason);
                row["detail"] = json!(detail);
            }
            if let Some((mapping, fixture)) = proofs.remove(&cell.id) {
                row["mapping"] = mapping;
                row["fixture"] = json!(fixture);
                row["check"] = json!(format!(
                    "cargo run --locked --release -q -p dui-check --example gpui-pictures -- \
                     cells --cell {}",
                    quoted(&cell.id)
                ));
            }
            row
        })
        .collect();
    fixtures.finish()?;

    let kept = |name: &str| committed.get(name).filter(|_| !refresh).cloned();
    let column = json!({
        "schemaVersion": 1,
        "platform": "web",
        "renderer": kept("renderer").map_or_else(renderer, Ok)?,
        "sourceModelCommit": kept("sourceModelCommit")
            .map_or_else(|| source_model_commit().map(Value::from), Ok)?,
        "cells": rows,
    });
    fs::write(
        &column_path,
        format!("{}\n", serde_json::to_string_pretty(&column)?),
    )?;
    println!(
        "{}",
        json!({
            "cells": cells.len(),
            "generated": generated,
            "unsupported": unsupported,
            "unverified": unverified,
        })
    );
    Ok(())
}

/// Every derived cell in the order of the derivation, with the CSS declaration that Chrome
/// does not parse for it, if it is one of those.
pub fn derived_cells() -> Result<Value> {
    let unproven = Unproven::load()?;
    let mut unparsed = Map::new();
    let ids: Vec<String> = cells::derive()?
        .cells
        .into_iter()
        .map(|cell| cell.id)
        .inspect(|id| {
            if let Some(declaration) = unproven.unparsed(id) {
                unparsed.insert(id.clone(), declaration.clone());
            }
        })
        .collect();
    Ok(json!({ "ok": true, "cells": ids, "unparsedByChrome": unparsed }))
}
