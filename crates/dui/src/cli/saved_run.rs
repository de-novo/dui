//! Owns the commands that read or prune saved runs.

use crate::{
    archive, inspect,
    ports::{Reply, failure},
};
use serde_json::{Value, json};
use std::{
    ffi::{OsStr, OsString},
    fs,
    path::Path,
};

pub(super) fn show_command(tail: &[OsString]) -> Reply {
    match tail {
        [file] => show_json_file(Path::new(file)),
        [run, file] => show_json_file(&Path::new(run).join(file)),
        _ => Err(failure(2, "expected show FILE | RUN_DIR FILE")),
    }
}

fn show_json_file(path: &Path) -> Reply {
    let bytes = fs::read(path).map_err(|e| failure(3, &e.to_string()))?;
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|e| failure(2, &format!("{} is not valid JSON: {e}", path.display())))?;
    let mut pretty =
        serde_json::to_string_pretty(&value).map_err(|e| failure(3, &e.to_string()))?;
    pretty.push('\n');
    Ok(json!({ "__rawStdout": pretty }))
}

pub(super) fn inspect_command(run: &Path, selection: &OsStr) -> Reply {
    let selection = selection
        .to_str()
        .and_then(|s| serde_json::from_str(s).ok())
        .ok_or_else(|| failure(2, "expected inspect RUN_DIRECTORY SELECTION_JSON"))?;
    inspect::archive(run, selection)
}

pub(super) fn prune_command(tail: &[OsString]) -> Reply {
    let max_bytes = match tail {
        [] => None,
        [flag, value] if flag == "--max-bytes" => Some(
            value
                .to_str()
                .and_then(|s| s.parse::<u64>().ok())
                .ok_or_else(|| failure(2, "invalid --max-bytes"))?,
        ),
        _ => return Err(failure(2, "expected prune [--max-bytes BYTES]")),
    };
    archive::prune(max_bytes)
}

#[cfg(test)]
mod tests {
    use crate::cli::run_with;

    #[test]
    fn show_prints_stored_json_in_human_readable_form() {
        let dir = tempfile::tempdir().expect("dir");
        let file = dir.path().join("graph.json");
        let compact = br#"{"nodes":[{"id":"route:/","kind":"screen"}],"edges":[]}"#;
        std::fs::write(&file, compact).expect("write");
        let body = run_with(vec!["show".into(), file.into_os_string()]).expect("show");
        let text = body["__rawStdout"].as_str().expect("raw stdout");
        assert!(text.contains("\n  \"nodes\": ["), "{text}");
        assert!(text.ends_with('\n'), "{text}");
        let parsed: serde_json::Value = serde_json::from_str(text).expect("valid json");
        assert_eq!(
            parsed,
            serde_json::json!({"nodes":[{"id":"route:/","kind":"screen"}],"edges":[]})
        );
    }
}
