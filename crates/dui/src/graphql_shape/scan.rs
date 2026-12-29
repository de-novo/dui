//! Read project artifacts in the same UTF-16 directory order as the original
//! scanner. A partial search cannot prove that all candidate schemas agree.
use regex::Regex;
use serde_json::{Value, json};
use std::{fs, io::Read, path::Path, sync::LazyLock};

const PROBE: usize = 8192;
const MAX_FILES: usize = 8192;
const MAX_BYTES: usize = 128 * 1024 * 1024;

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Candidate {
    pub path: String,
    pub kind: String,
    #[serde(skip)]
    pub source: Value,
}

#[derive(Default)]
struct Scan {
    files: usize,
    bytes: usize,
    schemas: Vec<Candidate>,
}

fn ignored(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}
fn possible(probe: &[u8]) -> bool {
    if probe.is_empty() || probe.contains(&0) {
        return false;
    }
    let text = String::from_utf8_lossy(probe);
    let mut s = text.as_ref();
    loop {
        s = s.trim_start_matches(|c| ignored(c) || c == ',');
        if !s.starts_with('#') {
            break;
        }
        s = s.find(['\r', '\n']).map_or("", |i| &s[i..]);
    }
    if s.is_empty() {
        return probe.len() == PROBE;
    }
    if s.starts_with(['{', '"']) {
        return true;
    }
    matches!(
        s.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '$'))
            .next(),
        Some(
            "schema"
                | "type"
                | "interface"
                | "union"
                | "enum"
                | "input"
                | "scalar"
                | "directive"
                | "extend"
                | "query"
                | "mutation"
                | "subscription"
                | "fragment"
        )
    )
}
// JSON keys can spell __schema with Unicode escapes. Only charge an
// otherwise unrelated JSON artifact when the decoded key supplies a candidate.
fn other_json(bytes: &[u8]) -> bool {
    let prefix = String::from_utf8_lossy(&bytes[..bytes.len().min(PROBE)]);
    prefix
        .trim_start_matches(ignored)
        .strip_prefix('{')
        .is_some_and(|s| s.trim_start_matches(ignored).starts_with(['"', '}']))
        && !bytes.windows(10).any(|w| w == b"\"__schema\"")
}
// Skip unrelated JSON subtrees without constructing a recursive Value. In
// particular a deep extensions field cannot hide a conflicting valid schema.
fn introspection(text: &str) -> Option<Value> {
    use serde_json::value::RawValue;
    type Fields<'a> = std::collections::BTreeMap<String, &'a RawValue>;
    let text = text.trim_start_matches(ignored);
    if !text.starts_with('{') {
        return None;
    }
    let root: Fields<'_> = serde_json::from_str(text).ok()?;
    let schema = root
        .get("__schema")
        .filter(|v| v.get().starts_with('{'))
        .copied()
        .or_else(|| {
            let data: Fields<'_> = serde_json::from_str(root.get("data")?.get()).ok()?;
            data.get("__schema")
                .filter(|v| v.get().starts_with('{'))
                .copied()
        })?;
    Some(json!({"introspection":schema.get()}))
}

static SDL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(^|[^\p{L}_$])(schema|type|interface|union|enum|input|scalar|directive)([\s\x{feff}@={]|$)").expect("GraphQL declaration")
});
impl Scan {
    fn file(&mut self, root: &Path, path: &Path) -> Result<(), String> {
        self.files += 1;
        if self.files > MAX_FILES {
            return Err(format!(
                "GraphQL schema scan stopped at {MAX_FILES} regular files"
            ));
        }
        let Ok(mut f) = fs::File::open(path) else {
            return Ok(());
        };
        let mut prefix = [0; PROBE];
        let Ok(n) = f.read(&mut prefix) else {
            return Ok(());
        };
        if !possible(&prefix[..n]) {
            return Ok(());
        }
        let Ok(bytes) = fs::read(path) else {
            return Ok(());
        };
        let Ok(text) = std::str::from_utf8(&bytes) else {
            return Ok(());
        };
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let other = other_json(&bytes);
        if other && !text.contains(r"\u") {
            return Ok(());
        }
        let schema = introspection(text);
        if other && schema.is_none() {
            return Ok(());
        }
        self.bytes += bytes.len();
        if self.bytes > MAX_BYTES {
            return Err(format!(
                "GraphQL schema scan stopped at {MAX_BYTES} bytes of possible schemas"
            ));
        }
        let relative = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        if let Some(source) = schema {
            self.schemas.push(Candidate {
                path: relative.clone(),
                kind: "introspection".into(),
                source,
            });
        }
        if SDL.is_match(text) {
            self.schemas.push(Candidate {
                path: relative,
                kind: "sdl".into(),
                source: json!({"sdl":text}),
            });
        }
        Ok(())
    }
    fn walk(&mut self, root: &Path, dir: &Path) -> Result<(), String> {
        let Ok(entries) = fs::read_dir(dir) else {
            return Ok(());
        };
        let mut entries = entries.flatten().collect::<Vec<_>>();
        entries.sort_by_cached_key(|e| {
            e.file_name()
                .to_string_lossy()
                .encode_utf16()
                .collect::<Vec<_>>()
        });
        for entry in entries {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_file() {
                self.file(root, &entry.path())?;
            } else if kind.is_dir()
                && !matches!(
                    entry.file_name().to_str(),
                    Some(".git" | ".hg" | ".svn" | "node_modules" | "target")
                )
            {
                self.walk(root, &entry.path())?;
            }
        }
        Ok(())
    }
}
pub(super) fn candidates(root: &Path) -> Result<Vec<Candidate>, String> {
    let mut scan = Scan::default();
    scan.walk(root, root)?;
    Ok(scan.schemas)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deeply_nested_extensions_cannot_mask_schema_evidence() {
        let deep = format!("{}0{}", "[".repeat(160), "]".repeat(160));
        for body in [
            r#"{"__schema":{"types":[]}}"#,
            r#"{"data":{"__schema":{"types":[]}}}"#,
        ] {
            let input = format!("{{\"extensions\":{deep},{}", &body[1..]);
            assert_eq!(
                introspection(&input),
                Some(json!({"introspection":r#"{"types":[]}"#}))
            );
        }
    }
}
