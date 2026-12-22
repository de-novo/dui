//! Owns measuring how faithfully a run's HTML snapshots draw its screens.

use super::{install::executable, render_back::Mismatch};
use dui_ports::RenderBackJob;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Instant, UNIX_EPOCH},
};

/// A captured screen whose snapshot and PNG are in this run.
struct Snapshot {
    cell: usize,
    /// Path, state, scenario and locale: what the widths of one screen share.
    screen: Value,
    width: u32,
    html: String,
    png: String,
}

/// One snapshot to draw at `to` and compare with the PNG of that width.
struct Comparison {
    /// The cell whose fidelity this is; `None` when the widths differ.
    cell: Option<usize>,
    screen: Value,
    from: u32,
    html: String,
    to: u32,
    png: String,
}

/// Results measured before. Snapshot and PNG names are hashes of their content, so a pair measured
/// with the same dui and Chromium build has the same result: it is read back instead of rendered
/// again.
struct ResultCache {
    dir: Option<PathBuf>,
    build: Value,
}

impl ResultCache {
    fn open() -> Self {
        let browser = executable();
        let modified = fs::metadata(&browser)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|age| age.as_secs());
        Self {
            dir: crate::archive::home_dir()
                .ok()
                .map(|home| home.join("reflow")),
            build: json!([crate::update::VERSION, browser.to_string_lossy(), modified]),
        }
    }

    fn file(&self, pair: &Comparison) -> Option<PathBuf> {
        let key = json!([self.build, pair.html, pair.to, pair.png]).to_string();
        let name = format!("{:x}.json", Sha256::digest(key.as_bytes()));
        Some(self.dir.as_ref()?.join(name))
    }

    fn read(&self, pair: &Comparison) -> Option<f64> {
        let bytes = fs::read(self.file(pair)?).ok()?;
        serde_json::from_slice::<Value>(&bytes).ok()?["mismatch"].as_f64()
    }

    fn write(&self, pair: &Comparison, mismatch: f64) {
        if let (Some(dir), Some(file)) = (&self.dir, self.file(pair))
            && fs::create_dir_all(dir).is_ok()
        {
            let _ = fs::write(file, json!({"mismatch": mismatch}).to_string());
        }
    }
}

/// A comparison's result and whether it was read back from the cache.
struct Measured {
    pair: Comparison,
    result: Mismatch,
    reused: bool,
}

/// Renders this run's HTML snapshots back after capture (docs/en/web-viewer.md#html-cards).
/// Each snapshot is rendered at its own width and the share of pixels that differ from its PNG
/// becomes its `fidelity`. With `reflow` (docs/en/web-viewer.md#width-preview), each snapshot is
/// also rendered at every other captured width of the same screen, state, scenario and locale and
/// compared with that width's PNG: agreement means the screen adapts with CSS alone, while layout
/// chosen by scripts shows up as a mismatch. `measure` renders the pairs not measured before.
/// Returns the fidelity summary and, with `reflow`, the reflow pairs.
pub(crate) fn snapshot_render_back(
    cells: &mut [Value],
    out: &Path,
    reflow: bool,
    measure: impl FnOnce(&[RenderBackJob<'_>]) -> Vec<Mismatch>,
) -> (Value, Option<Value>) {
    let started = Instant::now();
    let snapshots = snapshots_in(cells, out);
    let mut comparisons = own_width_comparisons(cells, &snapshots);
    if reflow {
        comparisons.extend(other_width_comparisons(&snapshots));
    }
    let measured = measure_new(comparisons, out, measure);
    let ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    // Work done for the snapshots' own widths, or for their other widths.
    let count = |own_width: bool, reused: bool| {
        measured
            .iter()
            .filter(|m| m.pair.cell.is_some() == own_width && m.reused == reused)
            .count()
    };
    let mut fidelity = json!({
        "measured": count(true, false),
        "reused": count(true, true),
        "ms": ms,
    });
    if let Some(error) = measured.iter().find_map(|m| m.result.as_ref().err()) {
        fidelity["error"] = json!(error);
    }
    let reflow = reflow.then(|| {
        json!({
            "pairs": measured.iter().filter(|m| m.pair.cell.is_none()).map(reflow_pair).collect::<Vec<_>>(),
            "measured": count(false, false),
            "reused": count(false, true),
            "ms": ms,
        })
    });
    for Measured { pair, result, .. } in &measured {
        let Some(cell) = pair.cell else {
            continue;
        };
        let snapshot = &mut cells[cell]["observation"]["htmlSnapshot"];
        match result {
            Ok(mismatch) => snapshot["fidelity"] = rounded(*mismatch),
            Err(error) => snapshot["fidelityError"] = json!(error),
        }
    }
    (fidelity, reflow)
}

fn snapshots_in(cells: &[Value], out: &Path) -> Vec<Snapshot> {
    cells
        .iter()
        .enumerate()
        .filter_map(|(index, cell)| {
            let html = cell["observation"]["htmlSnapshot"]["file"].as_str()?;
            let png = cell["image"].as_str()?;
            let width = u32::try_from(cell["width"].as_u64()?).ok()?;
            (out.join(html).is_file() && out.join(png).is_file()).then(|| Snapshot {
                cell: index,
                screen: json!([
                    cell["path"],
                    cell["state"],
                    cell["scenario"],
                    cell["locale"]
                ]),
                width,
                html: html.to_owned(),
                png: png.to_owned(),
            })
        })
        .collect()
}

fn own_width_comparisons(cells: &[Value], snapshots: &[Snapshot]) -> Vec<Comparison> {
    snapshots
        .iter()
        .filter(|s| cells[s.cell]["observation"]["htmlSnapshot"]["fidelity"].is_null())
        .map(|s| Comparison {
            cell: Some(s.cell),
            ..compare(s, s)
        })
        .collect()
}

/// Every ordered pair of different widths of the same screen.
fn other_width_comparisons(snapshots: &[Snapshot]) -> Vec<Comparison> {
    let mut screens: BTreeMap<String, Vec<&Snapshot>> = BTreeMap::new();
    for snapshot in snapshots {
        screens
            .entry(snapshot.screen.to_string())
            .or_default()
            .push(snapshot);
    }
    let mut comparisons = Vec::new();
    for mut widths in screens.into_values() {
        widths.sort_by_key(|s| (s.width, &s.html, &s.png));
        for from in &widths {
            for to in widths.iter().filter(|to| to.width != from.width) {
                comparisons.push(compare(from, to));
            }
        }
    }
    comparisons
}

fn compare(from: &Snapshot, to: &Snapshot) -> Comparison {
    Comparison {
        cell: None,
        screen: from.screen.clone(),
        from: from.width,
        html: from.html.clone(),
        to: to.width,
        png: to.png.clone(),
    }
}

/// Reads known results back and measures the others in one batch.
fn measure_new(
    comparisons: Vec<Comparison>,
    out: &Path,
    measure: impl FnOnce(&[RenderBackJob<'_>]) -> Vec<Mismatch>,
) -> Vec<Measured> {
    let cache = ResultCache::open();
    let known: Vec<Option<f64>> = comparisons.iter().map(|pair| cache.read(pair)).collect();
    let files: Vec<(PathBuf, u32, PathBuf)> = comparisons
        .iter()
        .zip(&known)
        .filter(|(_, known)| known.is_none())
        .map(|(pair, _)| (out.join(&pair.html), pair.to, out.join(&pair.png)))
        .collect();
    let batch: Vec<RenderBackJob<'_>> = files
        .iter()
        .map(|(html, width, png)| RenderBackJob {
            html,
            width: *width,
            png,
        })
        .collect();
    let mut new_results = if batch.is_empty() {
        Vec::new()
    } else {
        measure(&batch)
    }
    .into_iter();
    comparisons
        .into_iter()
        .zip(known)
        .filter_map(|(pair, known)| {
            let result = match known {
                Some(mismatch) => Ok(mismatch),
                None => new_results.next()?,
            };
            if let (None, Ok(mismatch)) = (known, &result) {
                cache.write(&pair, *mismatch);
            }
            Some(Measured {
                pair,
                result,
                reused: known.is_some(),
            })
        })
        .collect()
}

fn reflow_pair(measured: &Measured) -> Value {
    let Comparison {
        screen, from, to, ..
    } = &measured.pair;
    let mut pair = json!({"path": screen[0], "from": from, "to": to});
    for (index, name) in [(1, "state"), (2, "scenario"), (3, "locale")] {
        if !screen[index].is_null() {
            pair[name] = screen[index].clone();
        }
    }
    match &measured.result {
        Ok(mismatch) => pair["mismatch"] = rounded(*mismatch),
        Err(error) => pair["error"] = json!(error),
    }
    pair
}

fn rounded(mismatch: f64) -> Value {
    json!((mismatch * 1e4).round() / 1e4)
}
