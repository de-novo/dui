//! Owns printing a stored JSON artifact for people.

use crate::ports::{Reply, failure};
use serde_json::{Value, json};
use std::{fs, path::Path};

pub(super) fn show_json_file(path: &Path) -> Reply {
    let bytes = fs::read(path).map_err(|e| failure(3, &e.to_string()))?;
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|e| failure(2, &format!("{} is not valid JSON: {e}", path.display())))?;
    let mut pretty =
        serde_json::to_string_pretty(&value).map_err(|e| failure(3, &e.to_string()))?;
    pretty.push('\n');
    Ok(json!({ "__rawStdout": pretty }))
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
