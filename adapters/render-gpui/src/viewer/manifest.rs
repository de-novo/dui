use serde_json::Value;
use std::collections::BTreeSet;

/// One project or saved run entry inside a multi-project manifest (`projects.json` or `runs.json`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectEntry {
    pub key: String,
    pub name: String,
    pub branch: Option<String>,
    pub version: Option<String>,
    pub archive: String,
    pub source_inputs: Option<String>,
    pub diff: Option<String>,
    pub comments: Option<String>,
    /// `dui open` marks runs whose comments accept `POST /api/comments`.
    /// Static hosts never set it, so the viewer stays read-only there.
    pub writable_comments: bool,
    /// `dui open` marks the runs of which it answers `/api/live`: with `--server` the one whose
    /// screens come from the developer's own server, else those whose sources it can see.
    pub follows_server: bool,
    /// Why `dui open` cannot show this run as the given server has it.
    pub cannot_follow: Option<String>,
    /// A saved run with an attached local project can execute the selected screen.
    pub built_execution: bool,
    /// `dui open` can give a font of the computer for a character the viewer's fonts lack.
    pub glyph_fonts: bool,
}

impl ProjectEntry {
    /// Whether the pages come from the developer's own server, not from a local execution.
    pub fn has_server(&self) -> bool {
        self.follows_server && !self.built_execution
    }
}

/// Multi-project / multi-run manifest loaded from `projects.json`, `runs.json`, or built-in showcase.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProjectManifest {
    pub projects: Vec<ProjectEntry>,
}

/// Only allow relative archive members without traversal, schemes, queries, or control characters.
pub fn validate_relative_path(path: &str) -> Result<(), String> {
    if path.is_empty() || path.trim() != path || path.chars().any(char::is_control) {
        return Err(format!("Invalid relative path: {path}"));
    }
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(format!("Invalid relative path: {path}"));
    }
    for part in trimmed.split('/') {
        if part.is_empty() || part == ".." || part.contains([':', '%', '?', '#', '\\']) {
            return Err(format!("Invalid relative path: {path}"));
        }
    }
    Ok(())
}

fn optional_path(item: &Value, key: &str) -> Result<Option<String>, String> {
    match item.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => {
            if text.is_empty() {
                return Ok(None);
            }
            validate_relative_path(text)?;
            Ok(Some(text.clone()))
        }
        Some(_) => Err(format!("Expected string path for '{key}'")),
    }
}

fn optional_string(item: &Value, key: &str) -> Option<String> {
    item.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

impl ProjectManifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        Self::from_value(&value)
    }

    pub fn from_value(value: &Value) -> Result<Self, String> {
        let items = if let Some(arr) = value.as_array() {
            arr
        } else if let Some(arr) = value.get("projects").and_then(Value::as_array) {
            arr
        } else if let Some(arr) = value.get("runs").and_then(Value::as_array) {
            arr
        } else {
            return Err("Manifest must be an array or an object with 'projects' or 'runs'".into());
        };
        if items.is_empty() {
            return Err("Manifest contains no projects".into());
        }
        let mut seen = BTreeSet::new();
        let mut projects = Vec::with_capacity(items.len());
        for item in items {
            if item["comparisonOnly"] == true || item["captureOnly"] == true {
                continue;
            }
            let key = optional_string(item, "key")
                .or_else(|| optional_string(item, "id"))
                .ok_or("Manifest entry missing 'key' or 'id'")?;
            if !seen.insert(key.clone()) {
                return Err(format!("Duplicate manifest project key '{key}'"));
            }
            let name = optional_string(item, "name")
                .or_else(|| optional_string(item, "project"))
                .unwrap_or_else(|| key.clone());
            let archive = if let Some(builtin) = optional_string(item, "builtin") {
                if builtin == "demo" {
                    "builtin:demo".to_owned()
                } else {
                    return Err(format!("Unsupported builtin archive '{builtin}'"));
                }
            } else if let Some(explicit) = optional_path(item, "archive")? {
                explicit
            } else if let Some(path) = optional_path(item, "path")? {
                path
            } else if let Some(overview) = optional_path(item, "overview")? {
                overview
            } else {
                validate_relative_path(&key)?;
                format!("{key}/graph.json")
            };
            let source_inputs = optional_path(item, "sourceInputs")?;
            let diff = if let Some(explicit) = optional_path(item, "diff")? {
                Some(explicit)
            } else if let Some(before) = item
                .get("diffWith")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                validate_relative_path(before)?;
                validate_relative_path(&key)?;
                Some(format!("diffs/{before}__{key}.json"))
            } else {
                None
            };
            let comments = optional_path(item, "comments")?;
            projects.push(ProjectEntry {
                key,
                name,
                branch: optional_string(item, "branch"),
                version: optional_string(item, "version"),
                archive,
                source_inputs,
                diff,
                writable_comments: comments.is_some() && item["writableComments"] == true,
                glyph_fonts: item["glyphFonts"] == true,
                comments,
                follows_server: item["followsServer"] == true,
                cannot_follow: optional_string(item, "cannotFollow"),
                built_execution: item["builtExecution"] == true && item["followsServer"] == true,
            });
        }
        Ok(Self { projects })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_projects_json_and_pages_runs_json() {
        let manifest = ProjectManifest::parse(
            r#"{
              "projects": [
                {
                  "key": "dispatch",
                  "name": "Dispatch",
                  "branch": "main",
                  "version": "v1",
                  "archive": "dispatch/overview.json",
                  "diff": "dispatch/diff.json",
                  "comments": "dispatch/comments.json"
                }
              ]
            }"#,
        )
        .expect("projects manifest");
        assert_eq!(manifest.projects.len(), 1);
        assert_eq!(manifest.projects[0].archive, "dispatch/overview.json");
        assert_eq!(
            manifest.projects[0].diff.as_deref(),
            Some("dispatch/diff.json")
        );
        assert_eq!(
            manifest.projects[0].comments.as_deref(),
            Some("dispatch/comments.json")
        );

        let runs = ProjectManifest::parse(
            r#"[
              {
                "key": "dui-site",
                "project": "de-novo/dui",
                "diffWith": ["dui-site-baseline"]
              },
              {
                "key": "dui-site-baseline",
                "project": "de-novo/dui",
                "diffWith": []
              }
            ]"#,
        )
        .expect("runs manifest");
        assert_eq!(runs.projects.len(), 2);
        assert_eq!(runs.projects[0].archive, "dui-site/graph.json");
        assert_eq!(
            runs.projects[0].diff.as_deref(),
            Some("diffs/dui-site-baseline__dui-site.json")
        );
        assert_eq!(runs.projects[1].diff, None);
    }

    #[test]
    fn only_dui_open_runs_with_comments_are_writable() {
        let runs = ProjectManifest::parse(
            r#"[
              {"key":"live","comments":"live/comments.json","writableComments":true},
              {"key":"pages","comments":"pages/comments.json","liveAvailable":false},
              {"key":"flag-only","writableComments":true},
              {"key":"string","comments":"string/comments.json","writableComments":"true"}
            ]"#,
        )
        .expect("runs manifest");
        let writable: Vec<_> = runs
            .projects
            .iter()
            .map(|p| (p.key.as_str(), p.writable_comments))
            .collect();
        assert_eq!(
            writable,
            [
                ("live", true),
                ("pages", false),
                ("flag-only", false),
                ("string", false)
            ]
        );
        let committed = ProjectManifest::parse(include_str!("../../fixtures/showcase/runs.json"))
            .expect("showcase runs.json");
        assert!(committed.projects.iter().all(|p| !p.writable_comments));
    }

    #[test]
    fn skips_comparison_only_and_capture_only_runs_before_resolving_paths() {
        let runs = ProjectManifest::parse(
            r#"{"runs":[
            {"key":"pixels","comparisonOnly":true,"archive":"capture.png"},
            {"key":"native-shots","captureOnly":true,"archive":"shots/graph.json"},
            {"key":"workspace","project":"Workspace"},
            {"key":"dispatch","comparisonOnly":false,"captureOnly":false}
        ]}"#,
        )
        .expect("Pages manifest");
        assert_eq!(runs.projects.len(), 2);
        assert_eq!(runs.projects[0].archive, "workspace/graph.json");
        assert_eq!(runs.projects[1].key, "dispatch");
    }

    #[test]
    fn rejects_traversal_urls_and_duplicates() {
        assert!(validate_relative_path("../secret.json").is_err());
        assert!(validate_relative_path("https://evil.example/a.json").is_err());
        assert!(validate_relative_path("/abs/path.json").is_err());
        assert!(validate_relative_path("run/graph.json?x=1").is_err());
        assert!(validate_relative_path("run/graph.json").is_ok());
        assert!(validate_relative_path("run/").is_ok());

        let dup = r#"[{"key":"a","archive":"a/graph.json"},{"key":"a","archive":"b/graph.json"}]"#;
        assert!(ProjectManifest::parse(dup).is_err());
        assert!(ProjectManifest::parse(r#"{"projects":[]}"#).is_err());
        assert!(ProjectManifest::parse(r#"{"other":1}"#).is_err());
    }

    #[test]
    fn parses_committed_showcase_manifests() {
        let projects =
            ProjectManifest::parse(include_str!("../../fixtures/showcase/projects.json"))
                .expect("showcase projects.json");
        assert_eq!(projects.projects.len(), 3);
        assert_eq!(projects.projects[0].key, "workspace");
        assert_eq!(projects.projects[0].archive, "workspace/overview.json");
        assert_eq!(projects.projects[1].key, "dispatch");
        assert_eq!(projects.projects[2].archive, "builtin:demo");

        let runs = ProjectManifest::parse(include_str!("../../fixtures/showcase/runs.json"))
            .expect("showcase runs.json");
        assert_eq!(runs.projects.len(), 2);
        assert_eq!(runs.projects[0].archive, "workspace/overview.json");
        assert_eq!(runs.projects[1].archive, "dispatch/graph.json");
    }
}
