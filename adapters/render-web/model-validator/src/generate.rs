//! Writes the fixtures of every cell and the web column `rules/render/web.json`.
//! Rust draws nested layers, motion and placeholders. The remaining scenes still use dist/generate.js.
mod fixture;
mod motion;
mod node;
mod placeholder;
mod replaced;
mod rows;
pub fn scene_pictures() -> crate::Result<serde_json::Value> {
    let mut pictures = rows::formula_pictures()?;
    rows::add_wrap_pictures(&mut pictures["files"])?;
    rows::insets::pictures(&mut pictures["files"])?;
    Ok(pictures)
}
mod scroll;
use crate::{
    Result, adapter_root,
    cells::{self, Cell, Derived},
    column::column_cells,
    read_json, repo_root, shown,
    store::FixtureWriter,
    unproven::Unproven,
    verdicts::Verdicts,
};
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    env, fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};

/// How `gpui-pictures cells` checks every cell that has a fixture.
const MAPPING: &str = "dui's picture of the cell's model is compared with Chrome's picture of the cell's reference page";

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
/// first other keyword, so the words normally follow column order.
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
                let index = place
                    .get(format!("style.{property}={word}").as_str())
                    .copied()
                    .unwrap_or_default();
                // Without a change in math depth, math gives the inherited size.
                // Keep it available but prefer ordinary sizes for contrast.
                (property == "fontSize" && word == "math", index)
            });
        }
        let own = json!({
            "freeText": accepted.takes("freeText"),
            "keywords": accepted.keywords,
        });
        acceptance.insert(property.clone(), own);
    }
    let drawn: Vec<Value> = drawn
        .iter()
        .map(|cell| {
            let mut row = cell.to_json();
            if let Some(expected) = replaced::expectations(cell) {
                row["replaced"] = expected;
            }
            row
        })
        .collect();
    json!({ "cells": drawn, "acceptance": acceptance })
}

fn typescript(request: &Value) -> Result<std::process::Child> {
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
        .write_all(request.to_string().as_bytes())?;
    Ok(child)
}

/// Send only the remaining scenes to TypeScript and interleave replies in plan order.
fn draw(plan: &Value, mut store: impl FnMut(Value) -> Result<()>) -> Result<()> {
    let cells = plan["cells"].as_array().ok_or("missing cells")?;
    let native = |cell: &Value| {
        matches!(
            cell["group"].as_str(),
            Some("node" | "motion.trigger" | "motion.easing")
        ) || placeholder::handles(cell)
            || scroll::handles(cell)
            || rows::handles(cell)
    };
    let pending: Vec<_> = cells.iter().filter(|cell| !native(cell)).collect();
    let request = json!({"cells":pending,"acceptance":plan["acceptance"]});
    let mut child = typescript(&request)?;
    let lines = BufReader::new(child.stdout.take().ok_or("the scenes have no output")?);
    let mut lines = lines.lines();
    for cell in cells {
        let id = cell["id"].as_str().ok_or("missing cell id")?;
        if native(cell) {
            let row = if cell["group"] == "node" {
                node::draw(id)
            } else if placeholder::handles(cell) {
                placeholder::draw(cell)?
            } else if scroll::handles(cell) {
                scroll::draw(cell)?
            } else if rows::handles(cell) {
                rows::draw(cell)?
            } else {
                motion::draw(id)?
            };
            store(row)?;
        } else {
            let line = lines.next().ok_or_else(|| format!("no reply for {id}"))??;
            let row: Value = serde_json::from_str(&line)?;
            if row["cell"] != id {
                return Err(format!("expected {id}, got {}", row["cell"]).into());
            }
            store(row)?;
        }
    }
    if lines.next().is_some() {
        return Err("unexpected extra scene".into());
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
    let mut proofs: HashMap<String, String> = HashMap::new();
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
        proofs.insert(id, reference);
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
    let mut unsupported = 0;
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
            } else if let Some(detail) = pictures.failure(cell) {
                unsupported += 1;
                row["status"] = json!("unsupported");
                row["reason"] = json!("picture-check-failed");
                row["detail"] = json!(detail);
            } else if let Some(detail) = pictures.cannot_show(cell) {
                row["detail"] = json!(detail);
            }
            if let Some(fixture) = proofs.remove(&cell.id) {
                row["mapping"] = json!(MAPPING);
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

// Keep comparing against the independent TypeScript generator where it still has a scene.
// The render-web job also checks every generated file against git after generation.
#[test]
fn mixed_rows_match_the_reference_and_saved_fixtures() -> Result<()> {
    let column = read_json(&repo_root().join("rules/render/web.json"))?;
    let rows = column["cells"].as_array().ok_or("missing column")?;
    let order: Vec<_> = rows
        .iter()
        .map(|row| row["cell"].as_str().expect("cell id").to_owned())
        .collect();
    let mut derived = cells::derive()?;
    let cells = column_cells(std::mem::take(&mut derived.cells), &order, &[])?;
    let drawn: Vec<_> = cells
        .iter()
        .zip(rows)
        .filter(|(_, row)| row.get("fixture").is_some())
        .map(|(cell, _)| cell)
        .collect();
    assert_eq!(cells.len(), rows.len());
    let request = plan(&mut derived, &cells, &drawn);
    let saved = |cell: &Value| rows::rust_only(cell) || scroll::handles(cell);
    let mut reference = request.clone();
    reference["cells"]
        .as_array_mut()
        .expect("plan")
        .retain(|c| !saved(c));
    let mut old = typescript(&reference)?;
    let mut lines = BufReader::new(old.stdout.take().ok_or("missing generator output")?).lines();
    let mut sets = HashMap::new();
    let mut count = 0;
    let mut from_disk = 0;
    let mut formula_count = 0;
    let mut wrap_count = 0;
    draw(&request, |actual| {
        let id = drawn[count].id.as_str();
        assert_eq!(actual["cell"], id);
        // Both paths use the same Rust plan, so compare these expectations with disk too.
        if matches!(
            drawn[count].property.as_deref(),
            Some("replacedContentFit" | "replacedContentPosition")
        ) {
            let fixtures = adapter_root().join("fixtures");
            let file = fixtures
                .join("specs")
                .join(crate::store::cell_file_name(id));
            let spec = if file.try_exists()? {
                read_json(&file)?
            } else {
                let set = fixtures
                    .join("cell-sets")
                    .join(crate::store::cell_set_name(id));
                read_json(&set)?["cells"][id]["spec"].take()
            };
            assert_eq!(
                serde_json::to_string(&actual["spec"])?,
                serde_json::to_string(&spec)?,
                "{id} spec"
            );
        }
        let contrast = match id {
            "style.fontSize=medium" => Some("font-size: xx-small;"),
            "style.fontSize=inherit" | "style.fontSize=math" => Some("font-size: medium;"),
            _ => None,
        };
        if let Some(css) = contrast {
            let views = actual["spec"]["views"].as_array().expect("views");
            assert_eq!(views.len(), 2);
            for view in views {
                let baseline = view["baselineHtml"].as_str().expect("baseline");
                assert!(baseline.contains(css), "{id}: {baseline}");
            }
        }
        if saved(&request["cells"][count]) {
            let name = crate::store::cell_set_name(id);
            if name == "style.math.json" {
                formula_count += 1;
            } else if id.starts_with("style.wrapShape") {
                wrap_count += 1;
            }
            let set = match sets.entry(name) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    let path = adapter_root().join("fixtures/cell-sets").join(entry.key());
                    entry.insert(read_json(&path)?)
                }
            };
            for field in ["model", "spec"] {
                assert_eq!(
                    serde_json::to_string(&actual[field])?,
                    serde_json::to_string(&set["cells"][id][field])?,
                    "{id} {field}"
                );
            }
            from_disk += 1;
        } else {
            let expected: Value =
                serde_json::from_str(&lines.next().ok_or("missing original row")??)?;
            assert_eq!(actual, expected, "{id}");
        }
        count += 1;
        Ok(())
    })?;
    assert!(lines.next().is_none());
    assert!(old.wait()?.success());
    assert_eq!(formula_count, 15);
    assert_eq!(wrap_count, 57);
    assert_eq!(count, drawn.len());
    let ids: Vec<_> = drawn.iter().map(|cell| cell.id.as_str()).collect();
    FixtureWriter::open()?.check_coverage(&ids)?;
    eprintln!("{count} matching rows, {from_disk} from saved fixtures");
    Ok(())
}
