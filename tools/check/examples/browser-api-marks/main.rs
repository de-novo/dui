//! Count unsupported operations in executed route models, never feature probes.
use dui_core::source_model::{SourceModel, UNSUPPORTED_BROWSER_API};
use std::{collections::BTreeMap, env, fs, process::ExitCode};

fn main() -> Result<ExitCode, String> {
    let mut counts = BTreeMap::new();
    let mut routes = 0;
    for path in env::args_os().skip(1) {
        let text = fs::read_to_string(&path).map_err(|error| format!("{path:?}: {error}"))?;
        let model =
            SourceModel::from_json(&text).map_err(|errors| format!("{path:?}: {errors:?}"))?;
        if !model
            .diagnostics
            .iter()
            .any(|note| note.code == "browserless-execution")
        {
            return Err(format!("{path:?}: expected an executed model"));
        }
        routes += 1;
        for note in model.diagnostics {
            if note.code == UNSUPPORTED_BROWSER_API {
                *counts.entry(note.message).or_insert(0usize) += 1;
            }
        }
    }
    if routes == 0 {
        return Err("usage: browser-api-marks MODEL.json ...".into());
    }
    println!("{routes} routes, {} marks", counts.values().sum::<usize>());
    let mut rows: Vec<_> = counts.into_iter().collect();
    rows.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    for (name, count) in &rows {
        println!("{count}  {name}");
    }
    Ok(if rows.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
