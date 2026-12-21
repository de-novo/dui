//! Publish the source model and its declared screen relations without starting a host.
use crate::{Reply, analysis, archive, failure, replay::io};
use dui_core::source_model::{EdgeTarget, SourceModel};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
    time::Duration,
};
use tree_sitter::{Node as Ast, Parser};

const MAX_SCAN_DEPTH: usize = 8;
const MAX_SCAN_FILES: usize = 2000;
const MAX_SOURCE_BYTES: u64 = 2 * 1024 * 1024;

const EXCLUDED_DIRS: &[&str] = &[
    "node_modules",
    "dist",
    "build",
    "out",
    "target",
    "coverage",
    "vendor",
    "third_party",
    "__tests__",
    "__mocks__",
    "__fixtures__",
    "tests",
    "test",
    "spec",
    "e2e",
    "cypress",
    "playwright",
    "stories",
    "storybook",
];

const METADATA_EXCLUDED_DIRS: &[&str] = &["node_modules", ".git", ".dui"];

const PRIMARY_SCRIPT_KEYS: &[&str] = &["build", "bundle", "dev", "start", "watch"];

#[derive(Clone, Debug)]
struct TsConfig {
    root_dir: PathBuf,
    out_dir: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Bundler {
    Browserify,
    Esbuild,
    Parcel,
    Rollup,
    Webpack,
}

#[derive(Clone, Copy, Debug)]
struct BootstrapLib(&'static crate::stacks::BootstrapSpec);

impl BootstrapLib {
    fn from_module(spec: &str) -> Option<Self> {
        crate::stacks::bootstrap_specs()
            .iter()
            .find(|entry| entry.module == spec)
            .map(Self)
    }

    fn from_ambient_global(name: &str) -> Option<Self> {
        crate::stacks::bootstrap_specs()
            .iter()
            .find(|entry| entry.ambient_globals.iter().any(|global| global == name))
            .map(Self)
    }

    fn min_mount_args(self, method: &str) -> Option<usize> {
        if self.0.mount_methods_min1.iter().any(|item| item == method) {
            Some(1)
        } else if self.0.mount_methods_min2.iter().any(|item| item == method) {
            Some(2)
        } else {
            None
        }
    }
}

fn is_excluded_scan_dir(name: &str) -> bool {
    name.starts_with('.') || EXCLUDED_DIRS.contains(&name)
}

fn is_non_app_tsx_name(name: &str) -> bool {
    name.ends_with(".test.tsx")
        || name.ends_with(".spec.tsx")
        || name.ends_with(".stories.tsx")
        || name.ends_with(".story.tsx")
        || name.ends_with(".d.tsx")
        || name.ends_with(".bench.tsx")
}

fn normalize_lexical(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::Normal(part) => out.push(part),
        }
    }
    Some(out)
}

fn to_posix_relative(root: &Path, canonical: &Path) -> Option<String> {
    canonical
        .strip_prefix(root)
        .ok()?
        .to_str()
        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))
}

fn canonical_tsx_in_project(
    root: &Path,
    candidate: &Path,
    strict_scan_exclusions: bool,
) -> Option<(String, PathBuf)> {
    let canonical = candidate.canonicalize().ok()?;
    if !canonical.starts_with(root) || !canonical.is_file() {
        return None;
    }
    if canonical.extension().is_none_or(|ext| ext != "tsx") {
        return None;
    }
    let rel = canonical.strip_prefix(root).ok()?;
    let file_name = rel.file_name().and_then(|n| n.to_str())?;
    if strict_scan_exclusions && is_non_app_tsx_name(file_name) {
        return None;
    }
    if let Some(parent) = rel.parent() {
        for component in parent.components() {
            if let Component::Normal(part) = component
                && let Some(name) = part.to_str()
            {
                if strict_scan_exclusions && is_excluded_scan_dir(name) {
                    return None;
                }
                if !strict_scan_exclusions && METADATA_EXCLUDED_DIRS.contains(&name) {
                    return None;
                }
            }
        }
    }
    let rel_str = to_posix_relative(root, &canonical)?;
    Some((rel_str, canonical))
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

fn collect_tsconfigs(root: &Path, extra_paths: &[PathBuf]) -> Vec<TsConfig> {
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

fn is_dynamic_or_remote_spec(spec: &str) -> bool {
    let trimmed = spec.trim();
    trimmed.is_empty()
        || trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("//")
        || trimmed.starts_with("data:")
        || trimmed.starts_with("blob:")
        || trimmed.starts_with("javascript:")
        || trimmed.starts_with("mailto:")
        || trimmed.contains("node_modules/")
        || trimmed.contains("node_modules\\")
        || trimmed
            .chars()
            .any(|c| matches!(c, '$' | '`' | '*' | '?' | '[' | ']' | '(' | ')'))
}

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

fn split_shell_commands(script: &str) -> Vec<Vec<String>> {
    let mut commands = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut token = String::new();
    let mut has_token = false;
    let mut skip_next_redirect_target = false;
    let mut quote: Option<char> = None;
    let chars: Vec<char> = script.chars().collect();
    let mut i = 0;

    let flush_token = |token: &mut String,
                       has_token: &mut bool,
                       skip_next: &mut bool,
                       current: &mut Vec<String>| {
        if *has_token {
            let value = std::mem::take(token);
            *has_token = false;
            if *skip_next {
                *skip_next = false;
            } else {
                current.push(value);
            }
        }
    };

    while i < chars.len() {
        let ch = chars[i];
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else if q == '"' && ch == '\\' && i + 1 < chars.len() {
                i += 1;
                token.push(chars[i]);
            } else {
                token.push(ch);
            }
            i += 1;
            continue;
        }
        match ch {
            '\'' | '"' => {
                quote = Some(ch);
                has_token = true;
                i += 1;
            }
            '\\' if i + 1 < chars.len() => {
                i += 1;
                token.push(chars[i]);
                has_token = true;
                i += 1;
            }
            c if c.is_whitespace() => {
                flush_token(
                    &mut token,
                    &mut has_token,
                    &mut skip_next_redirect_target,
                    &mut current,
                );
                i += 1;
            }
            ';' => {
                flush_token(
                    &mut token,
                    &mut has_token,
                    &mut skip_next_redirect_target,
                    &mut current,
                );
                skip_next_redirect_target = false;
                if !current.is_empty() {
                    commands.push(std::mem::take(&mut current));
                }
                i += 1;
            }
            '&' | '|' => {
                flush_token(
                    &mut token,
                    &mut has_token,
                    &mut skip_next_redirect_target,
                    &mut current,
                );
                skip_next_redirect_target = false;
                if !current.is_empty() {
                    commands.push(std::mem::take(&mut current));
                }
                if chars.get(i + 1) == Some(&ch) {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            '>' | '<' => {
                // Drop numeric fd prefix like `2>` or `1>` if it was the whole token.
                if has_token && token.chars().all(|c| c.is_ascii_digit()) {
                    token.clear();
                    has_token = false;
                } else {
                    flush_token(
                        &mut token,
                        &mut has_token,
                        &mut skip_next_redirect_target,
                        &mut current,
                    );
                }
                if chars.get(i + 1) == Some(&ch) {
                    i += 2;
                } else {
                    i += 1;
                }
                if chars.get(i) == Some(&'&') {
                    // e.g. 2>&1
                    i += 1;
                    while i < chars.len()
                        && !chars[i].is_whitespace()
                        && !matches!(chars[i], ';' | '&' | '|')
                    {
                        i += 1;
                    }
                } else {
                    skip_next_redirect_target = true;
                }
            }
            _ => {
                token.push(ch);
                has_token = true;
                i += 1;
            }
        }
    }
    if quote.is_none() {
        flush_token(
            &mut token,
            &mut has_token,
            &mut skip_next_redirect_target,
            &mut current,
        );
        if !current.is_empty() {
            commands.push(current);
        }
    }
    commands
}

fn is_env_assignment(token: &str) -> bool {
    let Some((key, _)) = token.split_once('=') else {
        return false;
    };
    !key.is_empty()
        && !key.starts_with('-')
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn command_basename(token: &str) -> String {
    let normalized = token.replace('\\', "/");
    let base = normalized.rsplit('/').next().unwrap_or(&normalized);
    let lower = base.to_ascii_lowercase();
    for suffix in [".cmd", ".exe", ".mjs", ".cjs", ".js"] {
        if let Some(stripped) = lower.strip_suffix(suffix) {
            return stripped.to_owned();
        }
    }
    lower
}

fn unwrap_runner_prefix(tokens: &[String]) -> &[String] {
    let mut rest = tokens;
    loop {
        while let Some(first) = rest.first()
            && is_env_assignment(first)
        {
            rest = &rest[1..];
        }
        let Some(first) = rest.first() else {
            return rest;
        };
        match command_basename(first).as_str() {
            "env" | "cross-env" => {
                rest = &rest[1..];
                while let Some(arg) = rest.first()
                    && (arg.starts_with('-') || is_env_assignment(arg))
                {
                    rest = &rest[1..];
                }
            }
            "npx" | "bunx" => {
                rest = &rest[1..];
                while let Some(arg) = rest.first() {
                    if matches!(arg.as_str(), "-p" | "--package") {
                        rest = rest.get(2..).unwrap_or_default();
                    } else if arg.starts_with('-') {
                        rest = &rest[1..];
                    } else {
                        break;
                    }
                }
            }
            "pnpm" | "yarn" | "bun" if rest.get(1).is_some_and(|next| next == "exec") => {
                rest = &rest[2..];
            }
            _ => return rest,
        }
    }
}

fn extract_tsc_project_paths(root: &Path, tokens: &[String], out: &mut Vec<PathBuf>) {
    let rest = unwrap_runner_prefix(tokens);
    let Some(first) = rest.first() else {
        return;
    };
    let args = if command_basename(first) == "tsc" {
        &rest[1..]
    } else if command_basename(first) == "node" {
        let mut idx = 1;
        while idx < rest.len() {
            let tok = &rest[idx];
            if matches!(tok.as_str(), "-r" | "--require" | "--loader" | "--import") {
                idx += 2;
            } else if tok.starts_with('-') {
                idx += 1;
            } else {
                break;
            }
        }
        let Some(script) = rest.get(idx) else {
            return;
        };
        if command_basename(script) == "tsc"
            || script.replace('\\', "/").contains("typescript/bin/tsc")
        {
            &rest[idx + 1..]
        } else {
            return;
        }
    } else {
        return;
    };
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let project = if matches!(arg.as_str(), "-p" | "--project") {
            i += 1;
            args.get(i).map(String::as_str)
        } else {
            arg.strip_prefix("--project=")
        };
        if let Some(rel) = project
            && !is_dynamic_or_remote_spec(rel)
            && let Some(norm) = normalize_lexical(&root.join(rel))
            && norm.starts_with(root)
        {
            out.push(norm);
        }
        i += 1;
    }
}

fn identify_bundler(tokens: &[String]) -> Option<(Bundler, &[String])> {
    let rest = unwrap_runner_prefix(tokens);
    let first = rest.first()?;
    let classify = |raw: &str| -> Option<Bundler> {
        let lower_path = raw.replace('\\', "/").to_ascii_lowercase();
        let base = command_basename(raw);
        match base.as_str() {
            "browserify" | "watchify" => return Some(Bundler::Browserify),
            "esbuild" => return Some(Bundler::Esbuild),
            "parcel" => return Some(Bundler::Parcel),
            "rollup" => return Some(Bundler::Rollup),
            "webpack" => return Some(Bundler::Webpack),
            _ => {}
        }
        if lower_path.contains("node_modules/browserify/")
            || lower_path.contains("node_modules/watchify/")
        {
            Some(Bundler::Browserify)
        } else if lower_path.contains("node_modules/esbuild/") {
            Some(Bundler::Esbuild)
        } else if lower_path.contains("node_modules/parcel/") {
            Some(Bundler::Parcel)
        } else if lower_path.contains("node_modules/rollup/") {
            Some(Bundler::Rollup)
        } else if lower_path.contains("node_modules/webpack/")
            || lower_path.contains("node_modules/webpack-cli/")
        {
            Some(Bundler::Webpack)
        } else {
            None
        }
    };
    if let Some(bundler) = classify(first) {
        return Some((bundler, &rest[1..]));
    }
    if command_basename(first) == "node" {
        let mut idx = 1;
        while idx < rest.len() {
            let tok = &rest[idx];
            if matches!(tok.as_str(), "-r" | "--require" | "--loader" | "--import") {
                idx += 2;
            } else if tok.starts_with('-') {
                idx += 1;
            } else {
                break;
            }
        }
        let script = rest.get(idx)?;
        let bundler = classify(script)?;
        return Some((bundler, &rest[idx + 1..]));
    }
    None
}

fn skip_subarg_group(args: &[String], start: usize) -> usize {
    if args.get(start).map(String::as_str) != Some("[") {
        return start;
    }
    let mut depth = 0usize;
    let mut i = start;
    while i < args.len() {
        match args[i].as_str() {
            "[" => depth += 1,
            "]" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    args.len()
}

fn bundler_skip_value_flag(bundler: Bundler, flag: &str) -> bool {
    match bundler {
        Bundler::Browserify => matches!(
            flag,
            "-o" | "--outfile"
                | "-t"
                | "--transform"
                | "-g"
                | "--global-transform"
                | "-p"
                | "--plugin"
                | "-r"
                | "--require"
                | "-x"
                | "--external"
                | "-i"
                | "--ignore"
                | "-u"
                | "--exclude"
                | "-s"
                | "--standalone"
                | "--extension"
                | "--basedir"
                | "--paths"
                | "--im"
                | "--insert-global-vars"
                | "--igv"
        ),
        Bundler::Esbuild => matches!(
            flag,
            "--outfile"
                | "--outdir"
                | "--outbase"
                | "--format"
                | "--platform"
                | "--target"
                | "--loader"
                | "--define"
                | "--alias"
                | "--external"
                | "--inject"
                | "--tsconfig"
                | "--jsx"
                | "--jsx-factory"
                | "--jsx-fragment"
                | "--jsx-import-source"
                | "--banner"
                | "--footer"
                | "--public-path"
                | "--entry-names"
                | "--chunk-names"
                | "--asset-names"
                | "--main-fields"
                | "--conditions"
                | "--resolve-extensions"
                | "--node-paths"
                | "--out-extension"
                | "--sourcemap"
                | "--log-level"
                | "--charset"
                | "--supported"
                | "--drop"
                | "--pure"
                | "--global-name"
                | "--metafile"
                | "--servedir"
                | "--serve"
        ),
        Bundler::Parcel => matches!(
            flag,
            "--dist-dir"
                | "--public-url"
                | "--port"
                | "--host"
                | "--target"
                | "--cache-dir"
                | "--config"
                | "--reporter"
                | "--log-level"
        ),
        Bundler::Rollup => matches!(
            flag,
            "-o" | "--file"
                | "-d"
                | "--dir"
                | "-f"
                | "--format"
                | "-c"
                | "--config"
                | "-p"
                | "--plugin"
                | "-e"
                | "--external"
                | "-n"
                | "--name"
                | "-g"
                | "--globals"
                | "-m"
                | "--sourcemap"
                | "--banner"
                | "--footer"
                | "--intro"
                | "--outro"
                | "--chunkFileNames"
                | "--entryFileNames"
                | "--assetFileNames"
                | "--environment"
        ),
        Bundler::Webpack => matches!(
            flag,
            "-o" | "--output-path"
                | "-c"
                | "--config"
                | "--config-name"
                | "-m"
                | "--mode"
                | "-t"
                | "--target"
                | "-d"
                | "--devtool"
                | "--env"
                | "--name"
                | "--node-env"
                | "--output-filename"
                | "--output-public-path"
                | "--stats"
                | "--progress"
                | "--port"
                | "--host"
        ),
    }
}

fn extract_bundler_inputs(bundler: Bundler, args: &[String]) -> Vec<String> {
    let mut inputs = Vec::new();
    let mut i = 0;
    if let Some(first) = args.first() {
        let is_subcommand = match bundler {
            Bundler::Parcel => matches!(first.as_str(), "build" | "serve" | "watch"),
            Bundler::Webpack => matches!(
                first.as_str(),
                "build" | "bundle" | "b" | "serve" | "s" | "watch" | "w"
            ),
            Bundler::Browserify | Bundler::Esbuild | Bundler::Rollup => false,
        };
        if is_subcommand {
            i = 1;
        }
    }
    while i < args.len() {
        let arg = &args[i];
        let explicit_entry = match bundler {
            Bundler::Browserify => {
                if matches!(arg.as_str(), "-e" | "--entry") {
                    i += 1;
                    args.get(i).map(String::as_str)
                } else {
                    arg.strip_prefix("--entry=")
                }
            }
            Bundler::Rollup => {
                if matches!(arg.as_str(), "-i" | "--input") {
                    i += 1;
                    args.get(i).map(String::as_str)
                } else {
                    arg.strip_prefix("--input=")
                }
            }
            Bundler::Webpack => {
                if arg == "--entry" {
                    i += 1;
                    args.get(i).map(String::as_str)
                } else {
                    arg.strip_prefix("--entry=")
                }
            }
            Bundler::Esbuild => arg.strip_prefix("--entry-points="),
            Bundler::Parcel => None,
        };
        if let Some(entry) = explicit_entry {
            inputs.push(entry.to_owned());
            i += 1;
            continue;
        }
        if arg == "--" {
            i += 1;
            continue;
        }
        if arg.starts_with('-') {
            if !arg.contains('=') && bundler_skip_value_flag(bundler, arg) {
                i += 1;
                if matches!(bundler, Bundler::Browserify)
                    && args.get(i).map(String::as_str) == Some("[")
                {
                    i = skip_subarg_group(args, i);
                } else {
                    i += 1;
                }
            } else {
                i += 1;
            }
            continue;
        }
        if matches!(bundler, Bundler::Esbuild)
            && let Some((_, rhs)) = arg.split_once('=')
            && !rhs.is_empty()
        {
            inputs.push(rhs.to_owned());
        } else {
            inputs.push(arg.clone());
        }
        i += 1;
    }
    inputs
}

fn package_metadata_entries(root: &Path) -> BTreeMap<String, PathBuf> {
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

fn collect_project_tsx_files(root: &Path) -> Result<BTreeMap<String, PathBuf>, (u8, Value)> {
    let mut found = BTreeMap::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let mut dir_entries: Vec<_> = fs::read_dir(&dir)
            .map_err(io)?
            .filter_map(Result::ok)
            .collect();
        dir_entries.sort_by_key(|entry| entry.file_name());
        let mut subdirs = Vec::new();
        for entry in dir_entries {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            let path = entry.path();
            if file_type.is_dir() {
                if depth < MAX_SCAN_DEPTH && !is_excluded_scan_dir(name_str) {
                    subdirs.push((path, depth + 1));
                }
            } else if file_type.is_file()
                && name_str.ends_with(".tsx")
                && !is_non_app_tsx_name(name_str)
                && let Some((rel, canonical)) = canonical_tsx_in_project(root, &path, true)
            {
                found.insert(rel, canonical);
                if found.len() >= MAX_SCAN_FILES {
                    return Ok(found);
                }
            }
        }
        subdirs.reverse();
        stack.extend(subdirs);
    }
    Ok(found)
}

fn might_have_bootstrap(src: &str) -> bool {
    crate::stacks::bootstrap_specs().iter().any(|spec| {
        src.contains(spec.module.as_str())
            || spec
                .ambient_globals
                .iter()
                .any(|global| src.contains(global.as_str()))
    })
}

fn unquote_js_string(raw: &str) -> Option<&str> {
    raw.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
}

fn ast_children<'a>(node: Ast<'a>) -> Vec<Ast<'a>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|child| child.kind() != "comment")
        .collect()
}

fn unwrap_ts_expr(mut node: Ast<'_>) -> Ast<'_> {
    while matches!(
        node.kind(),
        "parenthesized_expression"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
    ) {
        let Some(first) = ast_children(node).into_iter().next() else {
            break;
        };
        node = first;
    }
    node
}

fn require_lib(src: &str, node: Ast<'_>) -> Option<BootstrapLib> {
    let node = unwrap_ts_expr(node);
    if node.kind() != "call_expression" {
        return None;
    }
    let callee = node.child_by_field_name("function")?;
    if callee.kind() != "identifier" || &src[callee.byte_range()] != "require" {
        return None;
    }
    let args = node.child_by_field_name("arguments")?;
    let first = ast_children(args).into_iter().next()?;
    if first.kind() != "string" {
        return None;
    }
    let spec = unquote_js_string(&src[first.byte_range()])?;
    BootstrapLib::from_module(spec)
}

#[derive(Default)]
struct BootstrapBindings {
    namespaces: BTreeMap<String, BootstrapLib>,
    direct_fns: BTreeMap<String, (BootstrapLib, String)>,
}

fn collect_object_pattern_bindings(
    src: &str,
    pattern: Ast<'_>,
    lib: BootstrapLib,
    bindings: &mut BootstrapBindings,
) {
    for prop in ast_children(pattern) {
        match prop.kind() {
            "shorthand_property_identifier_pattern" => {
                let name = &src[prop.byte_range()];
                if lib.min_mount_args(name).is_some() {
                    bindings
                        .direct_fns
                        .insert(name.to_owned(), (lib, name.to_owned()));
                }
            }
            "pair_pattern" => {
                let Some(key) = prop.child_by_field_name("key") else {
                    continue;
                };
                let Some(value) = prop.child_by_field_name("value") else {
                    continue;
                };
                let exported = &src[key.byte_range()];
                if value.kind() == "identifier" && lib.min_mount_args(exported).is_some() {
                    bindings.direct_fns.insert(
                        src[value.byte_range()].to_owned(),
                        (lib, exported.to_owned()),
                    );
                }
            }
            _ => {}
        }
    }
}

fn collect_bootstrap_bindings(src: &str, root: Ast<'_>) -> BootstrapBindings {
    let mut bindings = BootstrapBindings::default();
    let mut ambient_globals: BTreeMap<String, BootstrapLib> = BTreeMap::new();
    let mut local_top_level_globals: BTreeSet<String> = BTreeSet::new();

    for stmt in ast_children(root) {
        match stmt.kind() {
            "import_statement" => {
                let mut cursor = stmt.walk();
                if stmt.children(&mut cursor).any(|c| c.kind() == "type") {
                    continue;
                }
                if let Some(req_clause) = ast_children(stmt)
                    .into_iter()
                    .find(|c| c.kind() == "import_require_clause")
                {
                    let mut alias: Option<&str> = None;
                    let mut source: Option<&str> = None;
                    for child in ast_children(req_clause) {
                        match child.kind() {
                            "identifier" => alias = Some(&src[child.byte_range()]),
                            "string" => source = unquote_js_string(&src[child.byte_range()]),
                            _ => {}
                        }
                    }
                    if let (Some(alias), Some(spec)) = (alias, source)
                        && let Some(lib) = BootstrapLib::from_module(spec)
                    {
                        bindings.namespaces.insert(alias.to_owned(), lib);
                    }
                    continue;
                }
                let Some(source) = stmt.child_by_field_name("source") else {
                    continue;
                };
                let Some(spec) = unquote_js_string(&src[source.byte_range()]) else {
                    continue;
                };
                let Some(lib) = BootstrapLib::from_module(spec) else {
                    continue;
                };
                for clause in ast_children(stmt)
                    .into_iter()
                    .filter(|c| c.kind() == "import_clause")
                    .flat_map(ast_children)
                {
                    match clause.kind() {
                        "identifier" => {
                            bindings
                                .namespaces
                                .insert(src[clause.byte_range()].to_owned(), lib);
                        }
                        "namespace_import" => {
                            if let Some(alias) = ast_children(clause).into_iter().next() {
                                bindings
                                    .namespaces
                                    .insert(src[alias.byte_range()].to_owned(), lib);
                            }
                        }
                        "named_imports" => {
                            for spec_node in ast_children(clause) {
                                if spec_node.kind() != "import_specifier" {
                                    continue;
                                }
                                let mut spec_cursor = spec_node.walk();
                                if spec_node
                                    .children(&mut spec_cursor)
                                    .any(|c| c.kind() == "type")
                                {
                                    continue;
                                }
                                let Some(name_node) = spec_node.child_by_field_name("name") else {
                                    continue;
                                };
                                let exported = &src[name_node.byte_range()];
                                if lib.min_mount_args(exported).is_none() {
                                    continue;
                                }
                                let local = spec_node
                                    .child_by_field_name("alias")
                                    .map(|a| &src[a.byte_range()])
                                    .unwrap_or(exported);
                                bindings
                                    .direct_fns
                                    .insert(local.to_owned(), (lib, exported.to_owned()));
                            }
                        }
                        _ => {}
                    }
                }
            }
            "lexical_declaration" | "variable_declaration" => {
                for decl in ast_children(stmt)
                    .into_iter()
                    .filter(|c| c.kind() == "variable_declarator")
                {
                    let Some(name_node) = decl.child_by_field_name("name") else {
                        continue;
                    };
                    let Some(value_node) = decl.child_by_field_name("value") else {
                        continue;
                    };
                    let resolved_lib = require_lib(src, value_node).or_else(|| {
                        let unwrapped = unwrap_ts_expr(value_node);
                        if unwrapped.kind() == "identifier" {
                            bindings
                                .namespaces
                                .get(&src[unwrapped.byte_range()])
                                .copied()
                        } else {
                            None
                        }
                    });
                    if let Some(lib) = resolved_lib {
                        match name_node.kind() {
                            "identifier" => {
                                bindings
                                    .namespaces
                                    .insert(src[name_node.byte_range()].to_owned(), lib);
                            }
                            "object_pattern" => {
                                collect_object_pattern_bindings(src, name_node, lib, &mut bindings);
                            }
                            _ => {}
                        }
                    } else if name_node.kind() == "identifier"
                        && BootstrapLib::from_ambient_global(&src[name_node.byte_range()]).is_some()
                    {
                        local_top_level_globals.insert(src[name_node.byte_range()].to_owned());
                    }
                }
            }
            "function_declaration" | "class_declaration" => {
                if let Some(name_node) = stmt.child_by_field_name("name")
                    && BootstrapLib::from_ambient_global(&src[name_node.byte_range()]).is_some()
                {
                    local_top_level_globals.insert(src[name_node.byte_range()].to_owned());
                }
            }
            "ambient_declaration" => {
                for decl in ast_children(stmt) {
                    if matches!(decl.kind(), "variable_declaration" | "lexical_declaration") {
                        for var in ast_children(decl) {
                            if let Some(name_node) = var.child_by_field_name("name")
                                && let Some(lib) =
                                    BootstrapLib::from_ambient_global(&src[name_node.byte_range()])
                            {
                                ambient_globals.insert(src[name_node.byte_range()].to_owned(), lib);
                            }
                        }
                    } else if matches!(decl.kind(), "internal_module" | "module")
                        && let Some(name_node) = decl.child_by_field_name("name")
                        && let Some(lib) =
                            BootstrapLib::from_ambient_global(&src[name_node.byte_range()])
                    {
                        ambient_globals.insert(src[name_node.byte_range()].to_owned(), lib);
                    }
                }
            }
            _ => {}
        }
    }

    for (name, lib) in ambient_globals {
        if !local_top_level_globals.contains(&name) && !bindings.namespaces.contains_key(&name) {
            bindings.namespaces.insert(name, lib);
        }
    }

    bindings
}

fn collect_pattern_identifiers(src: &str, node: Ast<'_>, out: &mut BTreeSet<String>) {
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        match cur.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                out.insert(src[cur.byte_range()].to_owned());
            }
            "pair_pattern" => {
                if let Some(val) = cur.child_by_field_name("value") {
                    stack.push(val);
                }
            }
            "assignment_pattern" => {
                if let Some(left) = cur.child_by_field_name("left") {
                    stack.push(left);
                }
            }
            "required_parameter" | "optional_parameter" => {
                if let Some(pattern) = cur.child_by_field_name("pattern") {
                    stack.push(pattern);
                }
            }
            "rest_pattern" | "array_pattern" | "object_pattern" | "formal_parameters" => {
                stack.extend(ast_children(cur));
            }
            _ => {}
        }
    }
}

fn call_matches_bootstrap(
    src: &str,
    call: Ast<'_>,
    bindings: &BootstrapBindings,
    shadowed: &BTreeSet<String>,
) -> bool {
    let Some(callee) = call.child_by_field_name("function").map(unwrap_ts_expr) else {
        return false;
    };
    let Some(args_node) = call.child_by_field_name("arguments") else {
        return false;
    };
    let arg_count = ast_children(args_node).len();
    match callee.kind() {
        "identifier" => {
            let name = &src[callee.byte_range()];
            if shadowed.contains(name) {
                return false;
            }
            let Some((lib, method)) = bindings.direct_fns.get(name) else {
                return false;
            };
            lib.min_mount_args(method)
                .is_some_and(|min_args| arg_count >= min_args)
        }
        "member_expression" => {
            let Some(prop) = callee.child_by_field_name("property") else {
                return false;
            };
            let method = &src[prop.byte_range()];
            let Some(obj) = callee.child_by_field_name("object").map(unwrap_ts_expr) else {
                return false;
            };
            let lib = if obj.kind() == "identifier" {
                let name = &src[obj.byte_range()];
                if shadowed.contains(name) {
                    return false;
                }
                bindings.namespaces.get(name).copied()
            } else {
                require_lib(src, obj)
            };
            lib.and_then(|l| l.min_mount_args(method))
                .is_some_and(|min_args| arg_count >= min_args)
        }
        _ => false,
    }
}

fn collect_block_shadowed(src: &str, block: Ast<'_>, out: &mut BTreeSet<String>) {
    for stmt in ast_children(block) {
        match stmt.kind() {
            "function_declaration" => {
                if let Some(name) = stmt.child_by_field_name("name") {
                    out.insert(src[name.byte_range()].to_owned());
                }
            }
            "lexical_declaration" | "variable_declaration" => {
                for decl in ast_children(stmt)
                    .into_iter()
                    .filter(|c| c.kind() == "variable_declarator")
                {
                    let is_bootstrap_init = decl
                        .child_by_field_name("value")
                        .and_then(|v| require_lib(src, v))
                        .is_some();
                    if !is_bootstrap_init && let Some(name) = decl.child_by_field_name("name") {
                        collect_pattern_identifiers(src, name, out);
                    }
                }
            }
            _ => {}
        }
    }
}

fn walk_for_bootstrap(
    src: &str,
    node: Ast<'_>,
    bindings: &BootstrapBindings,
    shadowed: &BTreeSet<String>,
) -> bool {
    if node.kind() == "call_expression" && call_matches_bootstrap(src, node, bindings, shadowed) {
        return true;
    }
    if node.kind() == "statement_block" {
        let mut inner_shadowed = shadowed.clone();
        collect_block_shadowed(src, node, &mut inner_shadowed);
        for child in ast_children(node) {
            if walk_for_bootstrap(src, child, bindings, &inner_shadowed) {
                return true;
            }
        }
        return false;
    }
    let introduces_scope = matches!(
        node.kind(),
        "function_declaration" | "function_expression" | "arrow_function" | "method_definition"
    );
    if introduces_scope {
        let mut inner_shadowed = shadowed.clone();
        if let Some(params) = node.child_by_field_name("parameters") {
            collect_pattern_identifiers(src, params, &mut inner_shadowed);
        }
        if let Some(param) = node.child_by_field_name("parameter") {
            collect_pattern_identifiers(src, param, &mut inner_shadowed);
        }
        for child in ast_children(node) {
            if walk_for_bootstrap(src, child, bindings, &inner_shadowed) {
                return true;
            }
        }
        return false;
    }
    for child in ast_children(node) {
        if walk_for_bootstrap(src, child, bindings, shadowed) {
            return true;
        }
    }
    false
}

fn has_supported_bootstrap(src: &str, parser: &mut Parser) -> bool {
    if !might_have_bootstrap(src) {
        return false;
    }
    let Some(tree) = parser.parse(src.as_bytes(), None) else {
        return false;
    };
    let root = tree.root_node();
    let bindings = collect_bootstrap_bindings(src, root);
    if bindings.namespaces.is_empty() && bindings.direct_fns.is_empty() {
        return false;
    }
    walk_for_bootstrap(src, root, &bindings, &BTreeSet::new())
}

fn bootstrap_entries(root: &Path) -> Result<BTreeMap<String, PathBuf>, (u8, Value)> {
    let tsx_files = collect_project_tsx_files(root)?;
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_typescript::LANGUAGE_TSX.into())
        .map_err(|e| failure(3, &format!("failed to initialize TSX parser: {e}")))?;
    let mut entries = BTreeMap::new();
    for (rel, full) in tsx_files {
        let Ok(meta) = fs::metadata(&full) else {
            continue;
        };
        if meta.len() > MAX_SOURCE_BYTES {
            continue;
        }
        let Ok(src) = fs::read_to_string(&full) else {
            continue;
        };
        if has_supported_bootstrap(&src, &mut parser) {
            entries.insert(rel, full);
        }
    }
    Ok(entries)
}

fn conventional_candidates(root: &Path) -> Result<BTreeMap<String, PathBuf>, (u8, Value)> {
    let mut candidates = BTreeMap::new();
    for directory in [root.join("src"), root.to_path_buf()] {
        if !directory.is_dir() {
            continue;
        }
        for file in fs::read_dir(directory).map_err(io)? {
            let path = file.map_err(io)?.path();
            if let Some((rel, canonical)) = canonical_tsx_in_project(root, &path, true) {
                candidates.insert(rel, canonical);
            }
        }
    }
    Ok(candidates)
}

fn entry_selection_error(headline: &str, candidates: &[String]) -> (u8, Value) {
    let preview: Vec<&str> = candidates.iter().take(8).map(String::as_str).collect();
    let suffix = if candidates.len() > preview.len() {
        format!(", ... (+{} more)", candidates.len() - preview.len())
    } else {
        String::new()
    };
    let example = candidates
        .first()
        .map(|first| format!(", e.g. --entry {first}"))
        .unwrap_or_default();
    let reason = format!(
        "{headline} ({}{suffix}); select one with --entry <path>{example}",
        preview.join(", ")
    );
    (
        2,
        json!({
            "status": "error",
            "reason": reason,
            "candidates": candidates,
        }),
    )
}

/// Resolve a statically provable TSX application entry before falling back to a web host:
/// 1. Explicit project metadata (HTML `<script src>`, `package.json` fields, or primary bundler scripts).
/// 2. Supported DOM mount bootstrap evidence in project `.tsx` files.
/// 3. Conventional top-level `App.tsx` or a sole top-level TSX module under `src/` or project root.
///
/// Ambiguous candidate sets return an actionable `--entry` diagnostic (exit code 2).
pub(crate) fn entry(project: &Path) -> Result<Option<PathBuf>, (u8, Value)> {
    let root = project.canonicalize().map_err(io)?;

    let metadata = package_metadata_entries(&root);
    if metadata.len() == 1 {
        return Ok(metadata.into_values().next());
    }
    if metadata.len() > 1 {
        let keys: Vec<String> = metadata.into_keys().collect();
        return Err(entry_selection_error(
            "multiple TSX entry candidates declared in project metadata",
            &keys,
        ));
    }

    let bootstrap = bootstrap_entries(&root)?;
    if bootstrap.len() == 1 {
        return Ok(bootstrap.into_values().next());
    }
    if bootstrap.len() > 1 {
        let keys: Vec<String> = bootstrap.into_keys().collect();
        return Err(entry_selection_error(
            "multiple TSX bootstrap entry candidates",
            &keys,
        ));
    }

    let conventional = conventional_candidates(&root)?;
    let app: Vec<(&String, &PathBuf)> = conventional
        .iter()
        .filter(|(_, p)| p.file_name().is_some_and(|name| name == "App.tsx"))
        .collect();
    match (app.as_slice(), conventional.len()) {
        ([(_, path)], _) => Ok(Some((*path).clone())),
        (many @ [_, _, ..], _) => {
            let keys: Vec<String> = many.iter().map(|(k, _)| (*k).clone()).collect();
            Err(entry_selection_error(
                "multiple TSX entry candidates",
                &keys,
            ))
        }
        ([], 1) => Ok(conventional.into_values().next()),
        ([], 0) => Ok(None),
        ([], _) => {
            let keys: Vec<String> = conventional.into_keys().collect();
            Err(entry_selection_error(
                "multiple TSX entry candidates",
                &keys,
            ))
        }
    }
}

/// Before a non-Vite project falls back to Vite host discovery and fails demanding Vite,
/// surface any project `.tsx` files with an actionable `--entry` diagnostic instead of guessing.
pub(crate) fn unproven_entry_diagnostic(
    project: &Path,
) -> Result<Option<(u8, Value)>, (u8, Value)> {
    let root = project.canonicalize().map_err(io)?;
    let tsx_files = collect_project_tsx_files(&root)?;
    if tsx_files.is_empty() {
        return Ok(None);
    }
    let keys: Vec<String> = tsx_files.into_keys().collect();
    Ok(Some(entry_selection_error(
        "no statically provable TSX application entry found",
        &keys,
    )))
}

pub(crate) fn project_relative_entry(project: &Path, entry: &Path) -> Option<String> {
    let root = project.canonicalize().ok()?;
    let full = if entry.is_absolute() {
        entry.to_owned()
    } else {
        root.join(entry)
    };
    let full = full.canonicalize().ok()?;
    full.strip_prefix(root)
        .ok()?
        .to_str()
        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))
}

pub(crate) struct SourceProjection {
    pub nodes: Vec<Value>,
    pub edges: Vec<Value>,
    pub discovery: Value,
}

/// Project a source model into the viewer's graph nodes, links and discovery metadata.
pub(crate) fn project_model(model: &SourceModel) -> SourceProjection {
    let nodes: Vec<_> = model
        .screens
        .iter()
        .map(|s| {
            let mut node=json!({
                "id":s.id, "kind":"screen", "label":s.route.as_ref().unwrap_or(&s.name), "name":s.name,
                "component":s.component, "location":s.location, "sourceModel":true
            });
            if let Some(template)=&s.route_template {node["routeTemplate"]=json!(template);}
            if !s.layout_chain.is_empty() {node["layoutChain"]=json!(s.layout_chain);}
            node
        })
        .collect();
    let by_id: BTreeMap<_, _> = model.edges.iter().map(|e| (&e.id, e)).collect();
    let mut edges = Vec::new();
    let mut unresolved = Vec::new();
    for relation in model.screen_edges() {
        let edge = by_id[&relation.edge];
        match &edge.to {
            EdgeTarget::Screen { screen } => edges.push(json!({
                "source":relation.from, "target":screen, "kind":"linksTo", "modelEdge":edge.id,
                "navigationKind":edge.kind, "origin":edge.origin, "location":edge.location
            })),
            EdgeTarget::Route { .. } | EdgeTarget::Opaque { .. } => unresolved.push(relation),
        }
    }
    let resolved_links = edges.len();
    let redirect_edges = crate::route_inventory::redirect_graph_edges(model);
    let redirect_count = redirect_edges.len();
    edges.extend(redirect_edges);
    let mut limitations = vec![
        "Only navigation declared in supported TSX syntax is mapped. Runtime-only navigation is unknown.",
        "Declarative object route tables are read when statically resolvable arrays flow into a call or JSX prop imported from outside the project. React Router object routes are additionally read by bundling the router module graph with the project's own detected build tool through its public API and configuration, then executing the temporary artifact in the confined browserless sandbox. When no supported build tool is installed or the build or execution fails, statically resolvable paths, nested children, element components and literal lazy imports remain as fallback. Wildcard routes are not named screens; components proven to render no UI remain unresolved with a reason; unresolvable executed routes stay visible as placeholders with reasons.",
        "Imperative navigation is mapped only when a useNavigate call is reachable from an onClick handler. Forwarded callbacks, effects and runtime-only navigation are not resolved.",
        "Executed React Router object routes keep the innermost routed source component as the screen and record enclosing layout and guard components as additive layout-chain evidence. Static fallback routes that resolve to the same path use the deepest leaf screen.",
    ];
    if nodes.is_empty() {
        limitations.push(
            "No supported route declaration or unambiguous root component was found at the entry.",
        );
    }
    let mut discovery = json!({"kind":"tsx-source","declared":nodes.len(),"resolvedRelations":resolved_links,
        "unresolvedRelations":unresolved,"limitations":limitations,"diagnostics":model.diagnostics});
    if redirect_count != 0 {
        discovery["redirects"] = json!(redirect_count);
    }
    let templates = model
        .screens
        .iter()
        .filter(|s| s.route_template.is_some())
        .count();
    if templates != 0 {
        discovery["routeTemplates"] = json!(templates);
        discovery["concreteRoutes"] =
            json!(model.screens.iter().filter(|s| s.route.is_some()).count());
    }
    SourceProjection {
        nodes,
        edges,
        discovery,
    }
}

fn font_magic_matches(extension: &str, bytes: &[u8]) -> bool {
    match extension {
        "woff2" => bytes.starts_with(b"wOF2"),
        "woff" => bytes.starts_with(b"wOFF"),
        "ttf" => bytes.starts_with(&[0, 1, 0, 0]) || bytes.starts_with(b"true"),
        "otf" => bytes.starts_with(b"OTTO"),
        _ => false,
    }
}

/// Copy only the bounded local font assets named by the model. The archive write re-checks
/// path, type, byte length and digest instead of trusting the model JSON in memory.
pub(crate) fn copy_font_assets(
    project: &Path,
    out: &Path,
    model: &SourceModel,
) -> Result<(), String> {
    use dui_core::source_model::FontSource;
    use sha2::{Digest, Sha256};
    let project = project.canonicalize().map_err(|e| e.to_string())?;
    let mut total = 0u64;
    let mut copied = BTreeMap::new();
    for face in model
        .document_style
        .as_ref()
        .into_iter()
        .flat_map(|document| {
            document.font_faces.iter().chain(
                document
                    .page_styles
                    .iter()
                    .flat_map(|pages| &pages.groups)
                    .flat_map(|group| &group.font_faces),
            )
        })
    {
        for source in &face.sources {
            let (asset, sha256, bytes, data, label) = match source {
                FontSource::Asset {
                    path,
                    asset,
                    sha256,
                    bytes,
                    ..
                } => {
                    if path.is_empty()
                        || path.starts_with('/')
                        || path.contains('\\')
                        || path
                            .split('/')
                            .any(|part| part.is_empty() || part == "." || part == "..")
                        || *bytes == 0
                        || *bytes > 4 * 1024 * 1024
                    {
                        return Err(format!("unsafe font asset path in source model: {path}"));
                    }
                    let full = project
                        .join(path)
                        .canonicalize()
                        .map_err(|e| format!("{path}: {e}"))?;
                    if !full.starts_with(&project) || !full.is_file() {
                        return Err(format!("font asset escapes the project: {path}"));
                    }
                    let data = fs::read(&full).map_err(|e| format!("{path}: {e}"))?;
                    (asset, sha256, bytes, data, path.clone())
                }
                FontSource::External {
                    url,
                    asset: Some(asset),
                    sha256: Some(sha256),
                    bytes: Some(bytes),
                    retrieved_url: Some(_),
                    ..
                } => {
                    let data = dui_lang_typescript::cached_font_bytes(sha256)
                        .map_err(|e| format!("{url}: {e}"))?
                        .ok_or_else(|| {
                            format!("materialized font is missing from the bounded cache: {url}")
                        })?;
                    (asset, sha256, bytes, data, url.clone())
                }
                FontSource::External { .. } => continue,
            };
            if copied.insert(asset.clone(), ()).is_some() {
                continue;
            }
            let extension = asset
                .rsplit_once('.')
                .map(|(_, ext)| ext)
                .unwrap_or_default();
            if data.len() as u64 != *bytes
                || format!("{:x}", Sha256::digest(&data)) != *sha256
                || format!("asset-{sha256}.{extension}") != *asset
                || !font_magic_matches(extension, &data)
            {
                return Err(format!(
                    "font asset does not match its source model metadata: {label}"
                ));
            }
            total += bytes;
            if total > 12 * 1024 * 1024 {
                return Err("font assets exceed the bounded archive size".into());
            }
            fs::write(out.join(asset), &data).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub(crate) fn record_member(discovery: &mut Value, root: &Path, project: &Path) {
    if let Ok(member) = project.strip_prefix(root)
        && !member.as_os_str().is_empty()
    {
        discovery["sourceWorkspaceMember"] = json!(member);
    }
}

pub(crate) fn semantic_memory_cap_bytes() -> u64 {
    std::env::var("DUI_TS_ORACLE_MEMORY_MB")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(1024)
        .saturating_mul(1024 * 1024)
}

pub(crate) fn semantic_timeout() -> Duration {
    Duration::from_millis(
        std::env::var("DUI_TS_ORACLE_TIMEOUT_MS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| *value > 0)
            .unwrap_or(120_000),
    )
}

fn semantic_tsconfig(project: &Path) -> PathBuf {
    if project.join("tsconfig.app.json").is_file() {
        project.join("tsconfig.app.json")
    } else {
        project.join("tsconfig.json")
    }
}

pub(crate) fn start_semantic_service(
    project: &Path,
) -> Option<Box<dyn dui_ports::TypeOracleSession>> {
    use dui_ports::TypeOracle;
    dui_lang_typescript::semantic_oracle::TypeScriptSemanticOracle
        .type_service(
            project,
            &semantic_tsconfig(project),
            semantic_memory_cap_bytes(),
            semantic_timeout(),
        )
        .ok()
        .flatten()
}

pub(crate) fn semantic_queries(model: &SourceModel, source_root: &Path) -> Vec<Value> {
    crate::source_inputs::semantic_type_queries(model)
        .into_iter()
        .map(|mut query| {
            if let Some(file) = query.get("file").and_then(Value::as_str) {
                let path = if Path::new(file).is_absolute() {
                    Path::new(file).to_path_buf()
                } else {
                    source_root.join(file)
                };
                query["file"] = json!(path.to_string_lossy().replace('\\', "/"));
            }
            query
        })
        .collect()
}

pub(crate) fn query_semantic_service(
    service: &mut Box<dyn dui_ports::TypeOracleSession>,
    queries: &[Value],
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<Option<Value>, String> {
    if queries.is_empty() {
        return Ok(None);
    }
    match service.health() {
        Ok(health) if health.ok => {}
        Ok(_) => return Err("compiler service reported unhealthy".into()),
        Err(reason) => return Err(reason),
    }
    let value = service.query_types(queries, changed_files, invalidate_all)?;
    if value.get("status").and_then(Value::as_str) == Some("ok") {
        Ok(Some(value))
    } else {
        Err(value
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("compiler service returned non-ok status")
            .to_owned())
    }
}

fn map_timing_enabled() -> bool {
    std::env::var_os("DUI_MAP_TIMING").is_some()
}

fn log_map_timing(value: Value) {
    if map_timing_enabled() {
        eprintln!("{value}");
    }
}

pub(crate) fn query_semantic_overlay_once(
    service: Option<Box<dyn dui_ports::TypeOracleSession>>,
    source_root: &Path,
    model: &SourceModel,
) -> Result<Option<Value>, String> {
    let queries = semantic_queries(model, source_root);
    let Some(mut service) = service else {
        return Ok(None);
    };
    let query_started = std::time::Instant::now();
    let result = query_semantic_service(&mut service, &queries, &[], false);
    let answered = result
        .as_ref()
        .ok()
        .and_then(Option::as_ref)
        .and_then(|value| value.get("inputTypes"))
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    log_map_timing(json!({
        "kind":"map-semantic",
        "queryMs":query_started.elapsed().as_secs_f64()*1000.0,
        "queries":queries.len(),
        "answered":answered,
    }));
    result
}

pub(crate) fn apply_semantic_overlay_with_service(
    service: Option<Box<dyn dui_ports::TypeOracleSession>>,
    source_root: &Path,
    model: &mut SourceModel,
) -> Option<Value> {
    let oracle = match query_semantic_overlay_once(service, source_root, model) {
        Ok(oracle) => oracle,
        Err(reason) => {
            model.diagnostics.push(dui_core::source_model::Diagnostic {
                code: "compiler-overlay-unavailable".into(),
                message: if reason.trim().is_empty() {
                    "compiler semantic overlay failed".into()
                } else {
                    reason
                },
                location: None,
            });
            None
        }
    };
    let overlay_started = std::time::Instant::now();
    if let Some(oracle) = &oracle {
        let overlay = dui_lang_typescript::semantic_overlay::apply_semantic_overlay(model, oracle);
        if overlay.typed_slots > 0 {
            eprintln!(
                "typescript semantic overlay: {} slot types, {} singleton values, {} item schemas",
                overlay.typed_slots, overlay.singleton_values, overlay.item_schemas
            );
        }
    }
    log_map_timing(json!({
        "kind":"map-overlay",
        "overlayMs":overlay_started.elapsed().as_secs_f64()*1000.0,
    }));
    oracle
}

pub(crate) fn publish(project: &Path, entry: &Path) -> Reply {
    let publish_started = std::time::Instant::now();
    let project_dir = project.canonicalize().map_err(io)?;
    let source_root =
        dui_lang_typescript::source_workspace(&project_dir).unwrap_or_else(|| project_dir.clone());
    let member_entry = project_relative_entry(&project_dir, entry)
        .ok_or_else(|| failure(2, "entry outside selected project"))?;
    let source_entry = project_relative_entry(&source_root, &project_dir.join(&member_entry))
        .ok_or_else(|| failure(2, "entry outside source root"))?;
    let semantic_service_started = std::time::Instant::now();
    let mut semantic_service = start_semantic_service(&project_dir);
    log_map_timing(json!({
        "kind":"map-semantic-start",
        "serviceStartMs":semantic_service_started.elapsed().as_secs_f64()*1000.0,
        "started":semantic_service.is_some(),
    }));
    let next_app =
        crate::nextjs::discover_for_layout_entry(&project_dir, &source_root, &member_entry);
    let extraction_started = std::time::Instant::now();
    let (model, next_entries) = if let Some(discovery) = &next_app {
        let (extracted, defaults) = dui_lang_typescript::extract_entries_with_oracle_and_defaults(
            &source_root,
            &discovery.entries,
            semantic_service.as_deref_mut(),
        )
        .map_err(|e| failure(2, &e))?;
        let attached = crate::nextjs::attach_route_model_for_app(
            &source_root,
            &discovery.app_dir,
            extracted,
            &discovery.routes,
            &defaults,
        )
        .map_err(|e| failure(2, &e))?;
        let entry_strings: Vec<String> = discovery
            .entries
            .iter()
            .filter_map(|p| p.to_str().map(str::to_owned))
            .collect();
        (attached, Some(entry_strings))
    } else {
        let mut cache =
            dui_lang_typescript::ParseCache::for_source_root(&source_root, &project_dir);
        let (extracted, _) = dui_lang_typescript::extract_incremental_watched_with_oracle(
            &source_root,
            Path::new(&source_entry),
            &mut cache,
            true,
            semantic_service.as_deref_mut(),
            &[],
            false,
        )
        .map_err(|e| failure(2, &e))?;
        (extracted, None)
    };
    log_map_timing(json!({
        "kind":"map-extraction",
        "extractionMs":extraction_started.elapsed().as_secs_f64()*1000.0,
    }));
    let syntax_model = model.clone();
    let mut model = model;
    let oracle = apply_semantic_overlay_with_service(semantic_service, &source_root, &mut model);
    let executed_routes_started = std::time::Instant::now();
    let executed_routes = if next_app.is_some() {
        crate::executed_routes::ExecutedRouteReport::default()
    } else {
        crate::executed_routes::apply(&project_dir, &source_root, entry, &mut model)
    };
    log_map_timing(json!({
        "kind":"map-executed-routes",
        "executedRoutesMs":executed_routes_started.elapsed().as_secs_f64()*1000.0,
        "attempted":executed_routes.attempted,
        "executed":executed_routes.executed,
        "screens":executed_routes.screens,
        "unresolved":executed_routes.unresolved,
        "redirects":executed_routes.redirects,
    }));
    let inputs_started = std::time::Instant::now();
    let source_inputs = crate::source_inputs::configured_with_root_and_oracle(
        &project_dir,
        &source_root,
        &syntax_model,
        oracle.as_ref(),
    )?;
    log_map_timing(json!({
        "kind":"map-source-inputs",
        "sourceInputsMs":inputs_started.elapsed().as_secs_f64()*1000.0,
    }));
    let projection_started = std::time::Instant::now();
    let mut projection = project_model(&model);
    record_member(&mut projection.discovery, &source_root, &project_dir);
    let domains =
        crate::source_inputs::compiler_state_domains(&syntax_model, oracle.as_ref(), &source_root);
    if !domains.is_empty() {
        projection.discovery["compilerStateDomains"] = json!(domains);
    }
    if executed_routes.attempted {
        projection.discovery["routeExecution"] = json!({
            "executed":executed_routes.executed,
            "screens":executed_routes.screens,
            "unresolved":executed_routes.unresolved,
            "redirects":executed_routes.redirects,
            "reason":executed_routes.reason,
            "resourceLimit":executed_routes.reason.as_deref().and_then(dui_render_browserless::budget::resource_limit_of),
        });
        if !executed_routes.parameter_inputs.is_empty() {
            projection.discovery["routeParameterInputs"] = json!(executed_routes.parameter_inputs);
        }
        if !executed_routes.capture_summaries.is_empty() {
            projection.discovery["routeCaptures"] = json!(executed_routes.capture_summaries);
        }
        if !executed_routes.session_input_provenance.is_empty() {
            projection.discovery["mockSessionInputProvenance"] = json!(
                executed_routes
                    .session_input_provenance
                    .iter()
                    .map(|(key, value)| json!({"input":key,"provenance":value}))
                    .collect::<Vec<_>>()
            );
        }
    }
    if let Some(entries) = &next_entries {
        projection.discovery["kind"] = json!("next-app-router");
        projection.discovery["sourceEntries"] = json!(entries);
    }
    let mut graph = json!({"nodes":projection.nodes,"edges":projection.edges,"cells":[],"overview":[],"screenDiscovery":projection.discovery,
         "sourceModel":"source-model.json","sourceEntry":source_entry});
    let mut report = json!({"screenDiscovery":projection.discovery,"sourceModel":"source-model.json","sourceEntry":source_entry,"browser":null,
        "sourceFiles":model.files.iter().map(|f| &f.path).collect::<Vec<_>>(),"cells":[],
        "coverage":crate::coverage::base(&[])});
    if let Some(entries) = &next_entries {
        graph["sourceEntries"] = json!(entries);
        report["sourceEntries"] = json!(entries);
    }
    let (language, language_source) = crate::os_language::report_language();
    report["language"] = json!(language);
    report["languageSource"] = json!(language_source);
    if source_inputs.is_some() {
        graph["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
        report["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
    }
    log_map_timing(json!({
        "kind":"map-projection",
        "projectionMs":projection_started.elapsed().as_secs_f64()*1000.0,
    }));
    let archive_started = std::time::Instant::now();
    let result = archive::publish(archive::provenance(project)?, |out| {
        fs::create_dir_all(out).map_err(io)?;
        analysis::store_serialized(&out.join("source-model.json"), &model)?;
        if let Some(inputs) = &source_inputs {
            crate::source_inputs::store_archive(
                &out.join(crate::source_inputs::ARCHIVE_FILE),
                inputs,
            )?;
        }
        copy_font_assets(&source_root, out, &model).map_err(|e| failure(2, &e))?;
        crate::expanded_archive::attach_to_archive(
            out,
            &model,
            source_inputs.as_ref(),
            &mut graph,
            &mut report,
        )?;
        analysis::store(&out.join("graph.json"), &graph)?;
        analysis::store(&out.join("report.json"), &report)?;
        Ok(report)
    });
    log_map_timing(json!({
        "kind":"map-archive",
        "archiveMs":archive_started.elapsed().as_secs_f64()*1000.0,
        "totalMs":publish_started.elapsed().as_secs_f64()*1000.0,
    }));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_file(root: &Path, rel: &str, contents: &str) {
        let full = root.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(full, contents).expect("write fixture file");
    }

    fn rel_entry(project: &Path) -> Option<String> {
        entry(project)
            .expect("entry should succeed")
            .and_then(|path| project_relative_entry(project, &path))
    }

    struct FailedHealthService;

    impl dui_ports::TypeOracleSession for FailedHealthService {
        fn query_types(&mut self, _: &[Value], _: &[PathBuf], _: bool) -> Result<Value, String> {
            Ok(json!({"status":"ok","inputTypes":[]}))
        }

        fn health(&mut self) -> Result<dui_ports::TypeOracleHealth, String> {
            Ok(dui_ports::TypeOracleHealth {
                ok: false,
                memory_bytes: 0,
                compiler: None,
                capabilities: Vec::new(),
            })
        }
    }

    #[test]
    fn unhealthy_semantic_service_falls_back_to_syntax_evidence() {
        let mut service: Box<dyn dui_ports::TypeOracleSession> = Box::new(FailedHealthService);
        let err = query_semantic_service(&mut service, &[json!({"id":"x"})], &[], false)
            .expect_err("unhealthy service must report failure reason");
        assert!(err.contains("unhealthy"), "unexpected reason: {err}");
    }

    struct StubObjectOverlayService;

    impl dui_ports::TypeOracleSession for StubObjectOverlayService {
        fn query_types(
            &mut self,
            queries: &[Value],
            _: &[PathBuf],
            _: bool,
        ) -> Result<Value, String> {
            let rows = queries
                .iter()
                .map(|query| {
                    let id = query["id"].as_str().unwrap_or_default();
                    json!({
                        "id": id,
                        "evidence": "checked",
                        "shape": {
                            "kind": "object",
                            "fields": [
                                {"name": "ready", "optional": false, "shape": {"kind": "boolean"}},
                                {"name": "label", "optional": true, "shape": {"kind": "string"}}
                            ]
                        }
                    })
                })
                .collect::<Vec<_>>();
            Ok(json!({"status": "ok", "inputTypes": rows}))
        }

        fn health(&mut self) -> Result<dui_ports::TypeOracleHealth, String> {
            Ok(dui_ports::TypeOracleHealth {
                ok: true,
                memory_bytes: 1024,
                compiler: Some("7.0.0".into()),
                capabilities: Vec::new(),
            })
        }
    }

    struct FailingMemoryCapService {
        fail_inspect: bool,
    }

    impl dui_ports::TypeOracleSession for FailingMemoryCapService {
        fn query_types(&mut self, _: &[Value], _: &[PathBuf], _: bool) -> Result<Value, String> {
            Err("compiler service memory cap exceeded: 1100000000 > 1073741824".into())
        }

        fn inspect_files(
            &mut self,
            requests: &[dui_ports::CompilerFileRequest],
            _: &[PathBuf],
            _: bool,
        ) -> Result<Vec<dui_ports::CompilerFileFacts>, String> {
            if self.fail_inspect {
                Err("compiler service memory cap exceeded: 1100000000 > 1073741824".into())
            } else {
                Ok(vec![
                    dui_ports::CompilerFileFacts::default();
                    requests.len()
                ])
            }
        }

        fn health(&mut self) -> Result<dui_ports::TypeOracleHealth, String> {
            Ok(dui_ports::TypeOracleHealth {
                ok: true,
                memory_bytes: 1024,
                compiler: Some("7.0.0".into()),
                capabilities: Vec::new(),
            })
        }
    }

    #[test]
    fn compiler_item_schema_survives_alongside_merged_duplicate_interface_and_loss_emits_diagnostic()
     {
        let dir = tempfile::tempdir().expect("tempdir");
        write_file(
            dir.path(),
            "model.ts",
            "export interface PanelConfig { title: string; }\nexport interface PanelConfig { title: string; compact: boolean; }\n",
        );
        write_file(
            dir.path(),
            "App.tsx",
            r#"import type { PanelConfig } from "./model";
declare function usePanelState(): { ready: boolean; label?: string };
export default function App(_props: { config?: PanelConfig }) {
  const panel = usePanelState();
  return <section>{panel.ready ? panel.label : "loading"}</section>;
}
"#,
        );
        let root = dir.path().canonicalize().expect("canonical root");
        let mut cache = dui_lang_typescript::ParseCache::for_source_root(&root, &root);
        let (base_model, _) = dui_lang_typescript::extract_incremental_watched_with_oracle(
            &root,
            Path::new("App.tsx"),
            &mut cache,
            true,
            None,
            &[],
            false,
        )
        .expect("extract");

        // Working semantic overlay keeps compiler-derived item schemas alongside merged interfaces.
        let mut with_overlay = base_model.clone();
        let oracle = apply_semantic_overlay_with_service(
            Some(Box::new(StubObjectOverlayService)),
            &root,
            &mut with_overlay,
        );
        assert!(oracle.is_some(), "expected compiler overlay response");
        dui_core::source_model::validate(&with_overlay).expect("valid merged + overlay model");
        let merged: Vec<_> = with_overlay
            .item_schemas
            .iter()
            .filter(|schema| schema.id == "model.ts#PanelConfig")
            .collect();
        assert_eq!(merged.len(), 1, "duplicate interface must merge into one");
        let merged_fields: Vec<&str> = merged[0]
            .fields
            .iter()
            .map(|field| field.name.as_str())
            .collect();
        assert_eq!(merged_fields, vec!["title", "compact"]);
        let compiler_schemas: Vec<_> = with_overlay
            .item_schemas
            .iter()
            .filter(|schema| schema.id.starts_with("compiler:"))
            .collect();
        assert!(
            !compiler_schemas.is_empty(),
            "compiler-derived item schema must survive alongside merged duplicate interface"
        );
        assert!(
            !with_overlay
                .diagnostics
                .iter()
                .any(|diag| diag.code == "compiler-overlay-unavailable"),
            "unexpected overlay failure diagnostic: {:?}",
            with_overlay.diagnostics
        );

        // Failing semantic overlay must emit an explicit diagnostic instead of dropping silently.
        let mut failed_overlay = base_model;
        let failed = apply_semantic_overlay_with_service(
            Some(Box::new(FailingMemoryCapService {
                fail_inspect: false,
            })),
            &root,
            &mut failed_overlay,
        );
        assert!(failed.is_none());
        assert!(
            !failed_overlay
                .item_schemas
                .iter()
                .any(|schema| schema.id.starts_with("compiler:")),
            "failed overlay must not invent compiler schemas"
        );
        assert!(
            failed_overlay.diagnostics.iter().any(|diag| {
                diag.code == "compiler-overlay-unavailable"
                    && diag.message.contains("memory cap exceeded")
            }),
            "expected explicit compiler-overlay-unavailable diagnostic, got {:?}",
            failed_overlay.diagnostics
        );

        // Failing inspect_files during extraction must also emit an explicit diagnostic.
        let mut failing_inspect = FailingMemoryCapService { fail_inspect: true };
        let mut inspect_cache = dui_lang_typescript::ParseCache::for_source_root(&root, &root);
        let (inspect_failed_model, _) =
            dui_lang_typescript::extract_incremental_watched_with_oracle(
                &root,
                Path::new("App.tsx"),
                &mut inspect_cache,
                true,
                Some(&mut failing_inspect),
                &[],
                false,
            )
            .expect("extract falls back non-fatally");
        assert!(
            inspect_failed_model.diagnostics.iter().any(|diag| {
                diag.code == "compiler-oracle-unavailable"
                    && diag.message.contains("memory cap exceeded")
            }),
            "expected explicit compiler-oracle-unavailable diagnostic, got {:?}",
            inspect_failed_model.diagnostics
        );
    }

    #[test]
    fn semantic_memory_cap_defaults_to_one_gibibyte_and_keeps_override() {
        let key = "DUI_TS_ORACLE_MEMORY_MB";
        let previous = std::env::var_os(key);
        unsafe {
            std::env::remove_var(key);
        }
        assert_eq!(semantic_memory_cap_bytes(), 1024 * 1024 * 1024);
        unsafe {
            std::env::set_var(key, "768");
        }
        assert_eq!(semantic_memory_cap_bytes(), 768 * 1024 * 1024);
        if let Some(previous) = previous {
            unsafe {
                std::env::set_var(key, previous);
            }
        } else {
            unsafe {
                std::env::remove_var(key);
            }
        }
    }

    #[test]
    fn missing_project_compiler_is_unavailable_not_a_map_error() {
        let dir = tempfile::tempdir().expect("project");
        assert!(start_semantic_service(dir.path()).is_none());
    }

    #[test]
    fn resolves_package_metadata_and_bundler_scripts() {
        let dir = tempfile::tempdir().expect("tempdir");
        write_file(
            dir.path(),
            "package.json",
            r#"{
              "private": true,
              "scripts": {
                "build": "./node_modules/typescript/bin/tsc -p ./js/ && node ./node_modules/browserify/bin/cmd ./js/app.js -o ./js/bundle.js",
                "start": "node ./serve.js"
              }
            }"#,
        );
        write_file(
            dir.path(),
            "index.html",
            r#"<script src="js/bundle.js"></script>"#,
        );
        write_file(dir.path(), "serve.js", "console.log('serve');");
        write_file(
            dir.path(),
            "js/tsconfig.json",
            r#"{"compilerOptions":{"jsx":"react"}}"#,
        );
        write_file(
            dir.path(),
            "js/app.tsx",
            "export function App(){return <main/>;}",
        );
        write_file(
            dir.path(),
            "js/footer.tsx",
            "export function Footer(){return <footer/>;}",
        );
        write_file(
            dir.path(),
            "js/todoItem.tsx",
            "export function Item(){return <li/>;}",
        );
        assert_eq!(rel_entry(dir.path()).as_deref(), Some("js/app.tsx"));

        // tsconfig outDir -> rootDir mapping even before build emits dist/app.js.
        let outdir = tempfile::tempdir().expect("tempdir");
        write_file(
            outdir.path(),
            "package.json",
            r#"{"scripts":{"build":"tsc && browserify -t [ babelify --presets [ react ] ] dist/app.js > dist/bundle.js"}}"#,
        );
        write_file(
            outdir.path(),
            "tsconfig.json",
            r#"{
              // JSONC comment and trailing comma
              "compilerOptions": {
                "rootDir": "client",
                "outDir": "dist",
              },
            }"#,
        );
        write_file(
            outdir.path(),
            "client/app.tsx",
            "export function App(){return <main/>;}",
        );
        write_file(
            outdir.path(),
            "client/other.tsx",
            "export function Other(){return <div/>;}",
        );
        assert_eq!(rel_entry(outdir.path()).as_deref(), Some("client/app.tsx"));

        // Explicit package.json `source` field and esbuild / rollup / webpack scripts.
        let pkg_source = tempfile::tempdir().expect("tempdir");
        write_file(
            pkg_source.path(),
            "package.json",
            r#"{"source":"web/root.tsx"}"#,
        );
        write_file(
            pkg_source.path(),
            "web/root.tsx",
            "export function Root(){return <main/>;}",
        );
        write_file(
            pkg_source.path(),
            "web/other.tsx",
            "export function Other(){return <div/>;}",
        );
        assert_eq!(
            rel_entry(pkg_source.path()).as_deref(),
            Some("web/root.tsx")
        );

        let esbuild = tempfile::tempdir().expect("tempdir");
        write_file(
            esbuild.path(),
            "package.json",
            r#"{"scripts":{"build":"NODE_ENV=production npx esbuild web/main.tsx --bundle --outfile=public/app.js"}}"#,
        );
        write_file(
            esbuild.path(),
            "web/main.tsx",
            "export function Main(){return <main/>;}",
        );
        write_file(
            esbuild.path(),
            "web/aux.tsx",
            "export function Aux(){return <aside/>;}",
        );
        assert_eq!(rel_entry(esbuild.path()).as_deref(), Some("web/main.tsx"));

        let rollup = tempfile::tempdir().expect("tempdir");
        write_file(
            rollup.path(),
            "package.json",
            r#"{"scripts":{"bundle":"rollup -i client/root.tsx -f es -o dist/bundle.js"}}"#,
        );
        write_file(
            rollup.path(),
            "client/root.tsx",
            "export function Root(){return <main/>;}",
        );
        write_file(
            rollup.path(),
            "client/extra.tsx",
            "export function Extra(){return <div/>;}",
        );
        assert_eq!(rel_entry(rollup.path()).as_deref(), Some("client/root.tsx"));

        let webpack = tempfile::tempdir().expect("tempdir");
        write_file(
            webpack.path(),
            "package.json",
            r#"{"scripts":{"build":"webpack build --mode production --entry ./ui/start.tsx -o dist"}}"#,
        );
        write_file(
            webpack.path(),
            "ui/start.tsx",
            "export function Start(){return <main/>;}",
        );
        write_file(
            webpack.path(),
            "ui/part.tsx",
            "export function Part(){return <div/>;}",
        );
        assert_eq!(rel_entry(webpack.path()).as_deref(), Some("ui/start.tsx"));

        let parcel = tempfile::tempdir().expect("tempdir");
        write_file(
            parcel.path(),
            "package.json",
            r#"{"scripts":{"build":"parcel build web/index.html --dist-dir dist"}}"#,
        );
        write_file(
            parcel.path(),
            "web/index.html",
            r#"<!doctype html><script type="module" src="./entry.tsx"></script>"#,
        );
        write_file(
            parcel.path(),
            "web/entry.tsx",
            "export function Entry(){return <main/>;}",
        );
        write_file(
            parcel.path(),
            "web/other.tsx",
            "export function Other(){return <div/>;}",
        );
        assert_eq!(rel_entry(parcel.path()).as_deref(), Some("web/entry.tsx"));
    }

    #[test]
    fn resolves_html_script_module_and_ignores_comments_and_external_scripts() {
        let dir = tempfile::tempdir().expect("tempdir");
        write_file(
            dir.path(),
            "index.html",
            r#"<!doctype html>
            <html><body>
              <!-- <script type="module" src="/client/commented.tsx"></script> -->
              <script src="https://cdn.example.com/lib.tsx"></script>
              <script src="node_modules/pkg/entry.tsx"></script>
              <script type="module" src="/client/entry.tsx?v=1"></script>
            </body></html>"#,
        );
        write_file(
            dir.path(),
            "client/entry.tsx",
            "export function Entry(){return <main/>;}",
        );
        write_file(
            dir.path(),
            "client/commented.tsx",
            "export function Fake(){return <div/>;}",
        );
        write_file(
            dir.path(),
            "node_modules/pkg/entry.tsx",
            "export function Vendor(){return <div/>;}",
        );
        assert_eq!(rel_entry(dir.path()).as_deref(), Some("client/entry.tsx"));

        let public_dir = tempfile::tempdir().expect("tempdir");
        write_file(
            public_dir.path(),
            "public/index.html",
            r#"<!doctype html><script type="module" src="/app/start.tsx"></script>"#,
        );
        write_file(
            public_dir.path(),
            "app/start.tsx",
            "export function Start(){return <main/>;}",
        );
        write_file(
            public_dir.path(),
            "app/part.tsx",
            "export function Part(){return <div/>;}",
        );
        assert_eq!(
            rel_entry(public_dir.path()).as_deref(),
            Some("app/start.tsx")
        );
    }

    #[test]
    fn resolves_supported_bootstrap_evidence_without_project_metadata() {
        let legacy = tempfile::tempdir().expect("tempdir");
        write_file(
            legacy.path(),
            "js/app.tsx",
            r#"import * as React from "react";
            import * as ReactDOM from "react-dom";
            class App extends React.Component { render() { return <main />; } }
            function render() { ReactDOM.render(<App />, document.body); }
            render();"#,
        );
        write_file(
            legacy.path(),
            "js/todoItem.tsx",
            r#"import * as ReactDOM from "react-dom";
            export function TodoItem() {
              const el = ReactDOM.findDOMNode(null);
              return <li>{String(el)}</li>;
            }"#,
        );
        write_file(
            legacy.path(),
            "js/footer.tsx",
            "export function Footer() { return <footer />; }",
        );
        assert_eq!(rel_entry(legacy.path()).as_deref(), Some("js/app.tsx"));

        let modern = tempfile::tempdir().expect("tempdir");
        write_file(
            modern.path(),
            "web/boot.tsx",
            r#"import { createRoot as makeRoot } from "react-dom/client";
            import { Page } from "./page";
            makeRoot(document.getElementById("root")!).render(<Page />);"#,
        );
        write_file(
            modern.path(),
            "web/page.tsx",
            "export function Page(){return <main/>;}",
        );
        assert_eq!(rel_entry(modern.path()).as_deref(), Some("web/boot.tsx"));

        let cjs = tempfile::tempdir().expect("tempdir");
        write_file(
            cjs.path(),
            "client/entry.tsx",
            r#"const ReactDOM = require("react-dom");
            ReactDOM.hydrate(<main />, document.body);"#,
        );
        write_file(
            cjs.path(),
            "client/other.tsx",
            "export function Other(){return <div/>;}",
        );
        assert_eq!(rel_entry(cjs.path()).as_deref(), Some("client/entry.tsx"));

        let ts_import_eq = tempfile::tempdir().expect("tempdir");
        write_file(
            ts_import_eq.path(),
            "client/entry.tsx",
            r#"import ReactDOM = require("react-dom");
            ReactDOM.render(<main />, document.body);"#,
        );
        write_file(
            ts_import_eq.path(),
            "client/other.tsx",
            "export function Other(){return <div/>;}",
        );
        assert_eq!(
            rel_entry(ts_import_eq.path()).as_deref(),
            Some("client/entry.tsx")
        );

        let ambient = tempfile::tempdir().expect("tempdir");
        write_file(
            ambient.path(),
            "js/global_boot.tsx",
            r#"declare var ReactDOM: { render(el: unknown, target: unknown): void };
            ReactDOM.render(<main />, document.body);"#,
        );
        write_file(
            ambient.path(),
            "js/helper.tsx",
            "export function Helper(){return <div/>;}",
        );
        assert_eq!(
            rel_entry(ambient.path()).as_deref(),
            Some("js/global_boot.tsx")
        );

        let preact = tempfile::tempdir().expect("tempdir");
        write_file(
            preact.path(),
            "ui/main.tsx",
            r#"import { render } from "preact";
            render(<main />, document.body);"#,
        );
        write_file(
            preact.path(),
            "ui/card.tsx",
            "export function Card(){return <div/>;}",
        );
        assert_eq!(rel_entry(preact.path()).as_deref(), Some("ui/main.tsx"));
    }

    #[test]
    fn reports_actionable_entry_diagnostics_when_ambiguous() {
        // 1. Multiple bootstrap entries (even when index.html exists).
        let multi_boot = tempfile::tempdir().expect("tempdir");
        write_file(
            multi_boot.path(),
            "index.html",
            "<!doctype html><div id='root'></div>",
        );
        write_file(
            multi_boot.path(),
            "js/app.tsx",
            r#"import { createRoot } from "react-dom/client";
            createRoot(document.getElementById("root")!).render(<main/>);"#,
        );
        write_file(
            multi_boot.path(),
            "js/admin.tsx",
            r#"import * as ReactDOM from "react-dom";
            ReactDOM.render(<main/>, document.body);"#,
        );
        let (code, body) = entry(multi_boot.path()).expect_err("ambiguous bootstrap");
        assert_eq!(code, 2);
        assert_eq!(body["candidates"], json!(["js/admin.tsx", "js/app.tsx"]));
        let reason = body["reason"].as_str().expect("reason");
        assert!(reason.contains("--entry"));
        assert!(reason.contains("js/admin.tsx"));
        assert!(reason.contains("js/app.tsx"));

        // 2. Multiple metadata entries.
        let multi_meta = tempfile::tempdir().expect("tempdir");
        write_file(
            multi_meta.path(),
            "index.html",
            r#"<script type="module" src="/web/a.tsx"></script><script type="module" src="/web/b.tsx"></script>"#,
        );
        write_file(
            multi_meta.path(),
            "web/a.tsx",
            "export function A(){return <main/>;}",
        );
        write_file(
            multi_meta.path(),
            "web/b.tsx",
            "export function B(){return <main/>;}",
        );
        let (code, body) = entry(multi_meta.path()).expect_err("ambiguous metadata");
        assert_eq!(code, 2);
        assert_eq!(body["candidates"], json!(["web/a.tsx", "web/b.tsx"]));
        assert!(body["reason"].as_str().expect("reason").contains("--entry"));

        // 3. Multiple conventional top-level entries.
        let multi_conv = tempfile::tempdir().expect("tempdir");
        write_file(
            multi_conv.path(),
            "src/Home.tsx",
            "export function Home(){return <main/>;}",
        );
        write_file(
            multi_conv.path(),
            "src/Settings.tsx",
            "export function Settings(){return <main/>;}",
        );
        let (code, body) = entry(multi_conv.path()).expect_err("ambiguous conventional");
        assert_eq!(code, 2);
        assert_eq!(
            body["candidates"],
            json!(["src/Home.tsx", "src/Settings.tsx"])
        );
        assert!(body["reason"].as_str().expect("reason").contains("--entry"));
    }

    #[test]
    fn negative_controls_reject_unrelated_tsx_and_false_bootstrap_lookalikes() {
        let dir = tempfile::tempdir().expect("tempdir");
        write_file(dir.path(), "index.html", "<!doctype html><h1>Static</h1>");
        write_file(
            dir.path(),
            "package.json",
            r#"{"scripts":{"start":"node ./serve.js","test":"jest js/fake.tsx"}}"#,
        );
        write_file(dir.path(), "serve.js", "console.log('hi');");
        // Plain component in subdirectory without bootstrap or metadata.
        write_file(
            dir.path(),
            "docs/Snippet.tsx",
            "export function Snippet(){return <p>Hi</p>;}",
        );
        // ReactDOM non-mount APIs (findDOMNode, createPortal).
        write_file(
            dir.path(),
            "js/portal.tsx",
            r#"import * as ReactDOM from "react-dom";
            export function Portal() { return ReactDOM.createPortal(<div/>, document.body); }"#,
        );
        // Testing library render, not react-dom.
        write_file(
            dir.path(),
            "js/testing.tsx",
            r#"import { render } from "@testing-library/react";
            export function run() { render(<div/>); }"#,
        );
        // Commented-out and string-literal bootstrap.
        write_file(
            dir.path(),
            "js/commented.tsx",
            r#"// import * as ReactDOM from "react-dom";
            // ReactDOM.render(<div/>, document.body);
            export const doc = "createRoot(el).render(<App />)";"#,
        );
        // Type-only import.
        write_file(
            dir.path(),
            "js/types_only.tsx",
            r#"import type * as ReactDOM from "react-dom";
            export type R = typeof ReactDOM;"#,
        );
        // Shadowed local render function and parameter.
        write_file(
            dir.path(),
            "js/shadowed.tsx",
            r#"import { render } from "react-dom";
            export function run(render: (a: unknown, b: unknown) => void) {
              render(<div/>, document.body);
            }
            export function runLocal() {
              const render = (a: unknown, b: unknown) => [a, b];
              render(<div/>, document.body);
            }"#,
        );
        // Test and story files calling real createRoot must be excluded.
        write_file(
            dir.path(),
            "js/app.test.tsx",
            r#"import { createRoot } from "react-dom/client";
            createRoot(document.body).render(<div/>);"#,
        );
        write_file(
            dir.path(),
            "__tests__/boot.tsx",
            r#"import { createRoot } from "react-dom/client";
            createRoot(document.body).render(<div/>);"#,
        );
        write_file(
            dir.path(),
            "dist/app.tsx",
            r#"import { createRoot } from "react-dom/client";
            createRoot(document.body).render(<div/>);"#,
        );

        assert_eq!(rel_entry(dir.path()), None);

        // Same-stem `.ts` present next to `.js` prevents mis-resolving to `.tsx`.
        let ts_conflict = tempfile::tempdir().expect("tempdir");
        write_file(
            ts_conflict.path(),
            "package.json",
            r#"{"scripts":{"build":"browserify ./js/app.js -o ./js/bundle.js"}}"#,
        );
        write_file(ts_conflict.path(), "js/app.ts", "export const x = 1;");
        write_file(
            ts_conflict.path(),
            "js/app.tsx",
            "export function App(){return <main/>;}",
        );
        assert_eq!(rel_entry(ts_conflict.path()), None);
    }

    #[test]
    fn project_model_surfaces_bootstrap_mounted_screens_and_keeps_dynamic_unknown() {
        let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root");

        // 1. `fixtures/typed-api` with `--entry main.tsx` discovers `Shelf`.
        let typed_api = workspace_root.join("fixtures/typed-api");
        let typed_model =
            dui_lang_typescript::extract(&typed_api, Path::new("main.tsx")).expect("typed-api");
        let typed_proj = project_model(&typed_model);
        assert_eq!(typed_proj.discovery["declared"], 1);
        assert_eq!(typed_proj.nodes.len(), 1);
        assert_eq!(typed_proj.nodes[0]["name"], "Shelf");
        assert_eq!(typed_proj.nodes[0]["component"], "main.tsx#Shelf");

        // 2. Vite-style `src/main.tsx` mounting imported `<App />` inside `<StrictMode>`.
        let vite = tempfile::tempdir().expect("vite project");
        write_file(
            vite.path(),
            "index.html",
            r#"<!doctype html><html><body><div id="root"></div><script type="module" src="/src/main.tsx"></script></body></html>"#,
        );
        write_file(
            vite.path(),
            "src/App.tsx",
            "export default function App() { return <main><h1>Hello</h1></main>; }",
        );
        write_file(
            vite.path(),
            "src/main.tsx",
            r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App.tsx";
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
"#,
        );
        assert_eq!(rel_entry(vite.path()).as_deref(), Some("src/main.tsx"));
        let vite_model =
            dui_lang_typescript::extract(vite.path(), Path::new("src/main.tsx")).expect("vite");
        let vite_proj = project_model(&vite_model);
        assert_eq!(vite_proj.discovery["declared"], 1);
        assert_eq!(vite_proj.nodes.len(), 1);
        assert_eq!(vite_proj.nodes[0]["name"], "App");
        assert_eq!(vite_proj.nodes[0]["component"], "src/App.tsx#App");

        // 3. Dynamic mount stays unknown without inventing screens.
        let dynamic = tempfile::tempdir().expect("dynamic project");
        write_file(
            dynamic.path(),
            "src/App.tsx",
            "export default function App() { return <main><h1>Hello</h1></main>; }",
        );
        write_file(
            dynamic.path(),
            "src/main.tsx",
            r#"import { createRoot } from "react-dom/client";
declare function chooseRoot(): JSX.Element;
createRoot(document.getElementById("root")!).render(chooseRoot());
"#,
        );
        let dynamic_model = dui_lang_typescript::extract(dynamic.path(), Path::new("src/main.tsx"))
            .expect("dynamic");
        let dynamic_proj = project_model(&dynamic_model);
        assert_eq!(dynamic_proj.discovery["declared"], 0);
        assert!(dynamic_proj.nodes.is_empty());
    }
}
