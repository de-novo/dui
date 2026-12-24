//! Owns reading where TypeScript puts its output.

use super::project_files::{MAX_SOURCE_BYTES, normalize_lexical};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub(super) struct TsConfig {
    pub(super) root_dir: PathBuf,
    pub(super) out_dir: Option<PathBuf>,
}

fn strip_jsonc(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut no_comments = String::with_capacity(src.len());
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;
    while i < bytes.len() {
        if in_string {
            let Some(ch) = src[i..].chars().next() else {
                break;
            };
            no_comments.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            i += ch.len_utf8();
            continue;
        }
        if bytes[i] == b'"' {
            in_string = true;
            no_comments.push('"');
            i += 1;
            continue;
        }
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/') {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                if bytes[i] == b'\n' {
                    no_comments.push('\n');
                }
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        let Some(ch) = src[i..].chars().next() else {
            break;
        };
        no_comments.push(ch);
        i += ch.len_utf8();
    }

    let bytes = no_comments.as_bytes();
    let mut cleaned = String::with_capacity(no_comments.len());
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;
    while i < bytes.len() {
        let Some(ch) = no_comments[i..].chars().next() else {
            break;
        };
        if in_string {
            cleaned.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            i += ch.len_utf8();
            continue;
        }
        if ch == '"' {
            in_string = true;
            cleaned.push(ch);
            i += 1;
            continue;
        }
        if ch == ',' {
            let mut look = i + 1;
            while look < bytes.len() && bytes[look].is_ascii_whitespace() {
                look += 1;
            }
            if matches!(bytes.get(look), Some(b'}' | b']')) {
                i += 1;
                continue;
            }
        }
        cleaned.push(ch);
        i += ch.len_utf8();
    }
    cleaned
}

fn load_tsconfig(root: &Path, candidate: &Path) -> Option<(PathBuf, TsConfig)> {
    let config_path = if candidate.is_dir() {
        candidate.join("tsconfig.json")
    } else {
        candidate.to_path_buf()
    };
    let canonical = config_path.canonicalize().ok()?;
    if !canonical.starts_with(root) || !canonical.is_file() {
        return None;
    }
    let meta = fs::metadata(&canonical).ok()?;
    if meta.len() > MAX_SOURCE_BYTES {
        return None;
    }
    let raw = fs::read_to_string(&canonical).ok()?;
    let value: Value = serde_json::from_str(&strip_jsonc(&raw)).ok()?;
    let dir = canonical.parent()?.to_path_buf();
    let compiler_options = value.get("compilerOptions");
    let root_dir = compiler_options
        .and_then(|opts| opts.get("rootDir"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .and_then(|rel| normalize_lexical(&dir.join(rel)))
        .filter(|p| p.starts_with(root))
        .unwrap_or_else(|| dir.clone());
    let out_dir = compiler_options
        .and_then(|opts| opts.get("outDir"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .and_then(|rel| normalize_lexical(&dir.join(rel)))
        .filter(|p| p.starts_with(root));
    Some((canonical, TsConfig { root_dir, out_dir }))
}

pub(super) fn collect_tsconfigs(root: &Path, extra_paths: &[PathBuf]) -> Vec<TsConfig> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let defaults = [root.join("tsconfig.json"), root.join("tsconfig.app.json")];
    for candidate in defaults.iter().chain(extra_paths.iter()) {
        if let Some((canonical, cfg)) = load_tsconfig(root, candidate)
            && seen.insert(canonical)
        {
            out.push(cfg);
        }
    }
    out
}
