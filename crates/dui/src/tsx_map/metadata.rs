//! Owns the entries that a project's own metadata declares.

use super::{
    bundler::{extract_bundler_inputs, identify_bundler},
    project_files::{
        MAX_SOURCE_BYTES, canonical_tsx_in_project, is_dynamic_or_remote_spec, normalize_lexical,
    },
    scripts::{extract_tsc_project_paths, split_shell_commands},
    tsconfig::{TsConfig, collect_tsconfigs},
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

const PRIMARY_SCRIPT_KEYS: &[&str] = &["build", "bundle", "dev", "start", "watch"];

fn try_emitted_to_tsx(root: &Path, normalized: &Path) -> Option<(String, PathBuf)> {
    let ts = normalized.with_extension("ts");
    if ts.is_file() {
        return None;
    }
    let tsx = normalized.with_extension("tsx");
    canonical_tsx_in_project(root, &tsx, false)
}

fn resolve_specifier_to_tsx(
    root: &Path,
    base_dir: &Path,
    specifier: &str,
    tsconfigs: &[TsConfig],
    allow_extensionless: bool,
) -> Option<(String, PathBuf)> {
    let cleaned = specifier.trim();
    if is_dynamic_or_remote_spec(cleaned) {
        return None;
    }
    let candidate = Path::new(cleaned);
    let joined = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        base_dir.join(candidate)
    };
    let normalized = normalize_lexical(&joined)?;
    if !normalized.starts_with(root) {
        return None;
    }
    match normalized.extension().and_then(|ext| ext.to_str()) {
        Some("tsx") => canonical_tsx_in_project(root, &normalized, false),
        Some("js" | "mjs" | "cjs") => {
            if let Some(found) = try_emitted_to_tsx(root, &normalized) {
                return Some(found);
            }
            for cfg in tsconfigs {
                if let Some(out_dir) = &cfg.out_dir
                    && let Ok(rel) = normalized.strip_prefix(out_dir)
                {
                    let mapped = cfg.root_dir.join(rel);
                    if let Some(found) = try_emitted_to_tsx(root, &mapped) {
                        return Some(found);
                    }
                }
            }
            None
        }
        None if allow_extensionless => {
            if let Some(found) = try_emitted_to_tsx(root, &normalized) {
                return Some(found);
            }
            let index_ts = normalized.join("index.ts");
            if !index_ts.is_file()
                && let Some(found) =
                    canonical_tsx_in_project(root, &normalized.join("index.tsx"), false)
            {
                return Some(found);
            }
            for cfg in tsconfigs {
                if let Some(out_dir) = &cfg.out_dir
                    && let Ok(rel) = normalized.strip_prefix(out_dir)
                {
                    let mapped = cfg.root_dir.join(rel);
                    if let Some(found) = try_emitted_to_tsx(root, &mapped) {
                        return Some(found);
                    }
                    if !mapped.join("index.ts").is_file()
                        && let Some(found) =
                            canonical_tsx_in_project(root, &mapped.join("index.tsx"), false)
                    {
                        return Some(found);
                    }
                }
            }
            None
        }
        _ => None,
    }
}

fn html_script_tsx_entries(root: &Path, html_path: &Path, out: &mut BTreeMap<String, PathBuf>) {
    let Ok(canonical) = html_path.canonicalize() else {
        return;
    };
    if !canonical.starts_with(root) || !canonical.is_file() {
        return;
    }
    let Ok(meta) = fs::metadata(&canonical) else {
        return;
    };
    if meta.len() > MAX_SOURCE_BYTES {
        return;
    }
    let Ok(src) = fs::read_to_string(&canonical) else {
        return;
    };
    let Some(html_dir) = canonical.parent() else {
        return;
    };
    let doc = dui_core::html_parser::parse(&src);
    let mut pending = vec![0usize];
    while let Some(idx) = pending.pop() {
        let node = &doc.nodes[idx];
        if node.tag() == Some("template") {
            continue;
        }
        if node.tag() == Some("script") {
            if let Some(Some(raw_src)) = node.attr("src") {
                let stripped = raw_src.trim().split(['?', '#']).next().unwrap_or_default();
                if !is_dynamic_or_remote_spec(stripped) {
                    let resolved = if let Some(from_root) = stripped.strip_prefix('/') {
                        root.join(from_root)
                    } else {
                        html_dir.join(stripped)
                    };
                    if let Some((rel, full)) = canonical_tsx_in_project(root, &resolved, false) {
                        out.insert(rel, full);
                    }
                }
            }
            continue;
        }
        for &child in node.children.iter().rev() {
            pending.push(child);
        }
    }
}

pub(super) fn package_metadata_entries(root: &Path) -> BTreeMap<String, PathBuf> {
    let mut entries = BTreeMap::new();
    let pkg: Value = fs::read(root.join("package.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null);

    let mut script_commands = Vec::new();
    if let Some(scripts) = pkg.get("scripts").and_then(Value::as_object) {
        for key in PRIMARY_SCRIPT_KEYS {
            if let Some(script) = scripts.get(*key).and_then(Value::as_str) {
                script_commands.extend(split_shell_commands(script));
            }
        }
    }

    let mut extra_tsconfigs = Vec::new();
    for tokens in &script_commands {
        extract_tsc_project_paths(root, tokens, &mut extra_tsconfigs);
    }
    let tsconfigs = collect_tsconfigs(root, &extra_tsconfigs);

    // 1. HTML document `<script src="...tsx">` declarations.
    let root_html = root.join("index.html");
    if root_html.is_file() {
        html_script_tsx_entries(root, &root_html, &mut entries);
    } else {
        let public_html = root.join("public/index.html");
        if public_html.is_file() {
            html_script_tsx_entries(root, &public_html, &mut entries);
        }
    }

    // 2. Explicit `package.json` entry fields.
    let mut field_specs = Vec::new();
    for key in ["source", "main", "module", "browser"] {
        if let Some(spec) = pkg.get(key).and_then(Value::as_str) {
            field_specs.push(spec);
        }
    }
    if let Some(exports) = pkg.get("exports") {
        if let Some(spec) = exports.as_str() {
            field_specs.push(spec);
        } else if let Some(spec) = exports.get(".").and_then(Value::as_str) {
            field_specs.push(spec);
        }
    }
    for spec in field_specs {
        if let Some((rel, full)) = resolve_specifier_to_tsx(root, root, spec, &tsconfigs, false) {
            entries.insert(rel, full);
        }
    }

    // 3. Static bundler invocations in primary `package.json` scripts.
    for tokens in &script_commands {
        let Some((bundler, args)) = identify_bundler(tokens) else {
            continue;
        };
        for input in extract_bundler_inputs(bundler, args) {
            if is_dynamic_or_remote_spec(&input) {
                continue;
            }
            let lower = input.to_ascii_lowercase();
            if lower.ends_with(".html") || lower.ends_with(".htm") {
                if let Some(norm) = normalize_lexical(&root.join(&input))
                    && norm.starts_with(root)
                {
                    html_script_tsx_entries(root, &norm, &mut entries);
                }
            } else if let Some((rel, full)) =
                resolve_specifier_to_tsx(root, root, &input, &tsconfigs, true)
            {
                entries.insert(rel, full);
            }
        }
    }

    entries
}
