//! Writes the fixtures of every cell and the web column `rules/render/web.json`.
use crate::{
    Result,
    cells::{self, Acceptance, Cell, Derived},
    column::column_cells,
    drawn::Drawn,
    read_json, repo_root, special,
    store::FixtureWriter,
    style_cell,
    unproven::Unproven,
};
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    env, fs,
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

/// Puts the words of each property in the order of the column: the contrast of a keyword cell
/// is the first other keyword.
fn order_words(derived: &mut Derived, cells: &[Cell]) {
    let place: HashMap<&str, usize> = cells
        .iter()
        .enumerate()
        .map(|(index, cell)| (cell.id.as_str(), index))
        .collect();
    for (property, accepted) in &mut derived.acceptance {
        // Its cells are listed by hand, in another order than its words.
        if property != "whiteSpace" {
            accepted.keywords.sort_by_key(|word| {
                place
                    .get(format!("style.{property}={word}").as_str())
                    .copied()
                    .unwrap_or_default()
            });
        }
    }
}

/// Draws the cells and hands each to `store`, in their order.
fn draw(
    cells: &[&Cell],
    acceptance: &HashMap<String, Acceptance>,
    mut store: impl FnMut(&Cell, Drawn) -> Result<()>,
) -> Result<()> {
    for cell in cells {
        let property = cell.property.as_deref().unwrap_or_default();
        let drawn = match special::draw(cell)? {
            Some(drawn) => drawn,
            None => {
                let accepted = acceptance
                    .get(property)
                    .ok_or_else(|| format!("{}: no scene draws the cell", cell.id))?;
                style_cell::draw(cell, property, accepted)
                    .map_err(|error| format!("{}: {error}", cell.id))?
            }
        };
        store(cell, drawn)?;
    }
    Ok(())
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
    let mut proofs: HashMap<String, (String, String)> = HashMap::new();
    order_words(&mut derived, &cells);
    draw(&drawn, &derived.acceptance, |cell, drawn| {
        let reference = fixtures.write(&cell.id, drawn.model, drawn.spec)?;
        proofs.insert(cell.id.clone(), (drawn.mapping, reference));
        Ok(())
    })?;
    let generated = proofs.len();
    let mut unsupported = 0;
    let rows: Vec<Value> = cells
        .iter()
        .zip(verdicts)
        .map(|(cell, (reason, _))| {
            let mut row = json!({ "cell": cell.id });
            row["status"] = json!(if reason.is_some() {
                "unsupported"
            } else {
                "supported"
            });
            if let Some(reason) = reason {
                unsupported += 1;
                row["reason"] = json!(reason);
            }
            if let Some((mapping, fixture)) = proofs.remove(&cell.id) {
                row["mapping"] = json!(mapping);
                row["fixture"] = json!(fixture);
                row["check"] = json!(format!(
                    "npm --prefix adapters/render-web run check -- --cell {}",
                    cell.id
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
        json!({ "cells": cells.len(), "generated": generated, "unsupported": unsupported })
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
