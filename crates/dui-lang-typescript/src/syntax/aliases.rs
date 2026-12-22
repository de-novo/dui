//! Reads the path aliases of the nearest `tsconfig.json`.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) struct Alias {
    pattern: String,
    replacements: Vec<PathBuf>,
}

fn jsonc_lenient(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut string = false;
    let mut escape = false;
    while let Some(c) = chars.next() {
        if string {
            out.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                string = false;
            }
            continue;
        }
        match c {
            '"' => {
                string = true;
                out.push(c);
            }
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut last = '\0';
                for c in chars.by_ref() {
                    if last == '*' && c == '/' {
                        break;
                    }
                    if c == '\n' {
                        out.push('\n');
                    }
                    last = c;
                }
            }
            _ => out.push(c),
        }
    }
    let bytes = out.as_bytes();
    let mut compact = String::with_capacity(out.len());
    let mut string = false;
    let mut escape = false;
    for (index, &b) in bytes.iter().enumerate() {
        let c = b as char;
        if string {
            compact.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                string = false;
            }
            continue;
        }
        if c == '"' {
            string = true;
            compact.push(c);
            continue;
        }
        if c == ',' {
            let mut rest = &out[index + 1..];
            rest = rest.trim_start();
            if rest.starts_with('}') || rest.starts_with(']') {
                continue;
            }
        }
        compact.push(c);
    }
    compact
}

/// Resolve direct path declarations in the nearest project configuration for this importer.
pub(super) fn importer_aliases(
    root: &Path,
    file: &str,
    cache: &mut BTreeMap<PathBuf, Arc<[Alias]>>,
) -> Arc<[Alias]> {
    let path = root.join(file);
    let mut visited = Vec::new();
    let mut aliases = Arc::default();
    for dir in path
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(root))
    {
        if let Some(found) = cache.get(dir) {
            aliases = Arc::clone(found);
            break;
        }
        visited.push(dir.to_owned());
        if let Some(config) = ["tsconfig.json", "jsconfig.json"]
            .into_iter()
            .map(|name| dir.join(name))
            .find(|path| path.is_file())
        {
            // A nearer config starts a distinct scope, even if its declarations cannot be read.
            if config.canonicalize().is_ok_and(|p| p.starts_with(root)) {
                aliases = path_aliases(dir, &config).into();
            }
            break;
        }
    }
    for dir in visited {
        cache.insert(dir, Arc::clone(&aliases));
    }
    aliases
}

fn path_aliases(dir: &Path, path: &Path) -> Vec<Alias> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(config) = serde_json::from_str::<serde_json::Value>(&jsonc_lenient(&text)) else {
        return Vec::new();
    };
    let Some(options) = config.get("compilerOptions") else {
        return Vec::new();
    };
    let base = dir.join(
        options
            .get("baseUrl")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("."),
    );
    let Some(paths) = options.get("paths").and_then(serde_json::Value::as_object) else {
        return Vec::new();
    };
    paths
        .iter()
        .filter_map(|(pattern, targets)| {
            let targets: Vec<PathBuf> = targets
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_str)
                .map(|target| base.join(target))
                .collect();
            (!targets.is_empty()).then(|| Alias {
                pattern: pattern.clone(),
                replacements: targets,
            })
        })
        .collect()
}

/// The paths the matching declarations put a request at, in declaration order.
pub(super) fn aliased_paths(request: &str, aliases: &[Alias]) -> Vec<PathBuf> {
    aliases
        .iter()
        .filter_map(|alias| Some((alias, alias_match(&alias.pattern, request)?)))
        .flat_map(|(alias, matched)| {
            alias.replacements.iter().map(move |target| {
                let text = target.to_string_lossy();
                if text.contains('*') {
                    PathBuf::from(text.replacen('*', matched, 1))
                } else {
                    target.clone()
                }
            })
        })
        .collect()
}

fn alias_match<'a>(pattern: &str, request: &'a str) -> Option<&'a str> {
    if let Some((prefix, suffix)) = pattern.split_once('*') {
        if request.len() >= prefix.len() + suffix.len()
            && request.starts_with(prefix)
            && request.ends_with(suffix)
        {
            return Some(&request[prefix.len()..request.len() - suffix.len()]);
        }
        None
    } else {
        (pattern == request).then_some("")
    }
}

pub(super) fn uses_alias(request: &str, aliases: &[Alias]) -> bool {
    aliases
        .iter()
        .any(|alias| alias_match(&alias.pattern, request).is_some())
}
