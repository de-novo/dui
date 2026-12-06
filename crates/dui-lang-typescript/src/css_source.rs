//! Generic CSS `@import` package resolution and build-time-only CSS detection.
//!
//! When built CSS is absent, source stylesheets may import CSS from workspace or installed
//! packages by bare specifier, or may contain build-time-only syntax that is not CSS a browser
//! applies. Detection stays strictly generic: standard browser CSS at-rules are recognized, and
//! any unknown at-rule or non-applicable import marks the stylesheet as needing a build.
use crate::syntax::{File, children};
use dui_core::source_model::Location;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};
use tree_sitter::Node as Ast;

pub(crate) const NEEDS_BUILD_REASON: &str = "stylesheet needs a build";

const MANIFEST_LIMIT: u64 = 1_048_576;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CssImportResolution {
    /// Resolved to an in-project `.css` file.
    Css(String),
    /// Resolved to an existing in-project file that is not plain CSS.
    NonCss(String),
    /// Bare package specifier that did not resolve to an exported or package `.css` file.
    UnresolvedBarePackage,
    /// Relative or root-absolute path that was not found inside the project.
    MissingLocal,
    /// Remote or data URL (`http:`, `https:`, `//`, `data:`).
    Remote,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BuildTimeFinding {
    pub summary: String,
    pub location: Location,
}

fn unquote_css(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        trimmed[1..trimmed.len() - 1].to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Extract the target specifier and source node from a CSS `@import` statement.
/// Supports both `@import "..."` and `@import url(...)`.
pub(crate) fn import_request<'a>(file: &'a File, stmt: Ast<'a>) -> Option<(String, Ast<'a>)> {
    for child in children(stmt) {
        match child.kind() {
            "string_value" | "string" => {
                let value = unquote_css(file.text(child));
                if !value.is_empty() {
                    return Some((value, child));
                }
            }
            "call_expression" => {
                let parts = children(child);
                let name = parts.first().map(|node| file.text(*node))?;
                if !name.eq_ignore_ascii_case("url") {
                    continue;
                }
                let text = file.text(child);
                let open = text.find('(')?;
                let close = text.rfind(')')?;
                if close <= open + 1 {
                    return None;
                }
                let value = unquote_css(&text[open + 1..close]);
                if !value.is_empty() {
                    return Some((value, child));
                }
            }
            _ => {}
        }
    }
    None
}

fn is_remote_url(specifier: &str) -> bool {
    let lower = specifier.to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("//")
        || lower.starts_with("data:")
}

fn valid_package_part(part: &str) -> bool {
    !part.is_empty()
        && !part.starts_with('.')
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

pub(crate) fn parse_package_specifier(request: &str) -> Option<(&str, &str)> {
    if request.starts_with(['.', '/'])
        || request.contains(['\\', ':', '%', '#', '?', '\0'])
        || request
            .split('/')
            .any(|part| matches!(part, "" | "." | ".." | "node_modules"))
    {
        return None;
    }
    let (package, subpath) = if let Some(rest) = request.strip_prefix('@') {
        let (scope, rest) = rest.split_once('/')?;
        let (name, subpath) = rest.split_once('/').unwrap_or((rest, ""));
        if !valid_package_part(scope) || !valid_package_part(name) {
            return None;
        }
        (&request[..scope.len() + name.len() + 2], subpath)
    } else {
        let (name, subpath) = request.split_once('/').unwrap_or((request, ""));
        if !valid_package_part(name) {
            return None;
        }
        (name, subpath)
    };
    if !subpath.is_empty()
        && !subpath
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/'))
    {
        return None;
    }
    Some((package, subpath))
}

fn read_manifest(package_dir: &Path) -> Option<Value> {
    let manifest_path = package_dir.join("package.json").canonicalize().ok()?;
    if !manifest_path.starts_with(package_dir) {
        return None;
    }
    let metadata = fs::metadata(&manifest_path).ok()?;
    if !metadata.is_file() || metadata.len() > MANIFEST_LIMIT {
        return None;
    }
    serde_json::from_slice(&fs::read(manifest_path).ok()?).ok()
}

fn collect_export_targets(value: &Value, depth: usize, out: &mut Vec<String>) {
    if depth > 8 {
        return;
    }
    match value {
        Value::String(target) => out.push(target.clone()),
        Value::Array(entries) => {
            for entry in entries {
                collect_export_targets(entry, depth + 1, out);
            }
        }
        Value::Object(conditions) => {
            for condition in ["style", "default"] {
                if let Some(entry) = conditions.get(condition) {
                    collect_export_targets(entry, depth + 1, out);
                }
            }
        }
        _ => {}
    }
}

fn resolve_exports_targets(exports: &Value, subpath: &str) -> Vec<String> {
    let key = if subpath.is_empty() {
        ".".to_owned()
    } else {
        format!("./{subpath}")
    };
    let mut targets = Vec::new();
    if let Some(target) = exports.as_str() {
        if key == "." {
            targets.push(target.to_owned());
        }
        return targets;
    }
    if exports.is_array() {
        if key == "." {
            collect_export_targets(exports, 0, &mut targets);
        }
        return targets;
    }
    let Some(object) = exports.as_object() else {
        return targets;
    };
    let has_subpaths = object.keys().any(|entry| entry.starts_with('.'));
    if !has_subpaths {
        if key == "." {
            collect_export_targets(exports, 0, &mut targets);
        }
        return targets;
    }
    // Reject mixed subpath/condition objects just as Node package resolution does.
    if object
        .keys()
        .any(|entry| entry != "." && !entry.starts_with("./"))
    {
        return targets;
    }
    if let Some(exact) = object.get(&key) {
        collect_export_targets(exact, 0, &mut targets);
        return targets;
    }
    let mut best: Option<(usize, Vec<String>)> = None;
    for (pattern, value) in object {
        let Some((prefix, suffix)) = pattern.split_once('*') else {
            continue;
        };
        if !key.starts_with(prefix)
            || !key.ends_with(suffix)
            || key.len() < prefix.len() + suffix.len()
        {
            continue;
        }
        let matched = &key[prefix.len()..key.len() - suffix.len()];
        if matched.is_empty()
            || matched
                .split('/')
                .any(|part| matches!(part, "" | "." | ".."))
        {
            continue;
        }
        let mut raw_targets = Vec::new();
        collect_export_targets(value, 0, &mut raw_targets);
        if raw_targets.is_empty() {
            continue;
        }
        let expanded: Vec<String> = raw_targets
            .into_iter()
            .map(|target| {
                if target.contains('*') {
                    target.replacen('*', matched, 1)
                } else {
                    target
                }
            })
            .collect();
        if best.as_ref().is_none_or(|(len, _)| prefix.len() > *len) {
            best = Some((prefix.len(), expanded));
        }
    }
    best.map_or(targets, |(_, list)| list)
}

fn clean_package_target(target: &str, require_dot_slash: bool) -> Option<&str> {
    let relative = if require_dot_slash {
        target.strip_prefix("./")?
    } else {
        target.strip_prefix("./").unwrap_or(target)
    };
    if relative.is_empty()
        || relative.starts_with('/')
        || relative.contains(['\\', '\0', '%', '?', '#', '*'])
        || relative
            .split('/')
            .any(|part| matches!(part, "" | "." | ".."))
        || !Path::new(relative)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        return None;
    }
    Some(relative)
}

fn classify_contained_file(
    canonical_root: &Path,
    boundary: &Path,
    candidate: &Path,
) -> Option<CssImportResolution> {
    let canonical = candidate.canonicalize().ok()?;
    if !canonical.starts_with(boundary)
        || !canonical.starts_with(canonical_root)
        || !canonical.is_file()
    {
        return None;
    }
    let rel = canonical
        .strip_prefix(canonical_root)
        .ok()?
        .to_str()?
        .replace(std::path::MAIN_SEPARATOR, "/");
    if canonical.extension().and_then(|ext| ext.to_str()) == Some("css") {
        Some(CssImportResolution::Css(rel))
    } else {
        Some(CssImportResolution::NonCss(rel))
    }
}

fn resolve_in_package(
    canonical_root: &Path,
    package_dir: &Path,
    manifest: Option<&Value>,
    subpath: &str,
) -> CssImportResolution {
    if let Some(exports) = manifest.and_then(|value| value.get("exports")) {
        for target in resolve_exports_targets(exports, subpath) {
            let Some(clean) = clean_package_target(&target, true) else {
                continue;
            };
            if let Some(found) =
                classify_contained_file(canonical_root, package_dir, &package_dir.join(clean))
            {
                return found;
            }
        }
        return CssImportResolution::UnresolvedBarePackage;
    }

    if subpath.is_empty() {
        if let Some(style) = manifest
            .and_then(|value| value.get("style"))
            .and_then(Value::as_str)
            && let Some(clean) = clean_package_target(style, false)
            && let Some(found) =
                classify_contained_file(canonical_root, package_dir, &package_dir.join(clean))
        {
            return found;
        }
        if let Some(main) = manifest
            .and_then(|value| value.get("main"))
            .and_then(Value::as_str)
            && let Some(clean) = clean_package_target(main, false)
            && let Some(found) =
                classify_contained_file(canonical_root, package_dir, &package_dir.join(clean))
        {
            return found;
        }
        if let Some(found) =
            classify_contained_file(canonical_root, package_dir, &package_dir.join("index.css"))
        {
            return found;
        }
        return CssImportResolution::UnresolvedBarePackage;
    }

    let Some(clean) = clean_package_target(subpath, false) else {
        return CssImportResolution::UnresolvedBarePackage;
    };
    if let Some(found) =
        classify_contained_file(canonical_root, package_dir, &package_dir.join(clean))
    {
        return found;
    }
    if !clean.ends_with(".css") {
        for candidate in [
            package_dir.join(format!("{clean}.css")),
            package_dir.join(clean).join("index.css"),
        ] {
            if let Some(found) = classify_contained_file(canonical_root, package_dir, &candidate) {
                return found;
            }
        }
    }
    CssImportResolution::UnresolvedBarePackage
}

/// Resolve a CSS `@import` specifier from `from` inside `root`.
///
/// Relative paths resolve against `from`. Bare specifiers resolve via package resolution:
/// nearest `node_modules` (including workspace symlinks inside `root`), then declared workspace
/// packages, checking `package.json` `exports` with `style`/`default` conditions before falling
/// back to direct file paths when `exports` is absent.
pub(crate) fn resolve_css_import(
    root: &Path,
    from: &str,
    request: &str,
    declared_workspace: &mut Option<BTreeMap<String, Option<PathBuf>>>,
) -> CssImportResolution {
    let trimmed = request.trim();
    if trimmed.is_empty() {
        return CssImportResolution::MissingLocal;
    }
    if is_remote_url(trimmed) {
        return CssImportResolution::Remote;
    }
    let clean = trimmed.split(['?', '#']).next().unwrap_or("");
    if clean.is_empty() || clean.contains(['\\', '\0']) {
        return CssImportResolution::MissingLocal;
    }
    let Ok(canonical_root) = root.canonicalize() else {
        return CssImportResolution::MissingLocal;
    };

    if clean.starts_with('.') {
        let Some(parent) = canonical_root.join(from).parent().map(Path::to_owned) else {
            return CssImportResolution::MissingLocal;
        };
        return classify_contained_file(&canonical_root, &canonical_root, &parent.join(clean))
            .unwrap_or(CssImportResolution::MissingLocal);
    }

    if let Some(stripped) = clean.strip_prefix('/') {
        let mut bases = Vec::new();
        if let Some(public_root) = from
            .split('/')
            .next()
            .filter(|part| matches!(*part, "dist" | "build"))
        {
            bases.push(canonical_root.join(public_root).join(stripped));
        }
        bases.push(canonical_root.join(stripped));
        for base in bases {
            if let Some(found) = classify_contained_file(&canonical_root, &canonical_root, &base) {
                return found;
            }
        }
        return CssImportResolution::MissingLocal;
    }

    // Standard CSS allows unprefixed relative sibling imports such as `@import "tokens.css";`.
    if let Some(parent) = canonical_root.join(from).parent()
        && let Some(found) =
            classify_contained_file(&canonical_root, &canonical_root, &parent.join(clean))
    {
        return found;
    }

    let Some((package_name, subpath)) = parse_package_specifier(clean) else {
        return CssImportResolution::MissingLocal;
    };

    if let Some(parent) = canonical_root.join(from).parent() {
        for dir in parent
            .ancestors()
            .take_while(|ancestor| ancestor.starts_with(&canonical_root))
        {
            let candidate = dir.join("node_modules").join(package_name);
            if fs::symlink_metadata(&candidate).is_err() {
                continue;
            }
            let Ok(package_dir) = candidate.canonicalize() else {
                continue;
            };
            if !package_dir.starts_with(&canonical_root) || !package_dir.is_dir() {
                continue;
            }
            let manifest = read_manifest(&package_dir);
            if let Some(declared_name) = manifest
                .as_ref()
                .and_then(|value| value.get("name"))
                .and_then(Value::as_str)
                && declared_name != package_name
            {
                continue;
            }
            return resolve_in_package(&canonical_root, &package_dir, manifest.as_ref(), subpath);
        }
    }

    let declared = declared_workspace
        .get_or_insert_with(|| crate::workspace_scope::declared_packages(&canonical_root));
    if let Some(Some(workspace_dir)) = declared.get(package_name)
        && let Ok(package_dir) = workspace_dir.canonicalize()
        && package_dir.starts_with(&canonical_root)
        && package_dir.is_dir()
    {
        let manifest = read_manifest(&package_dir);
        return resolve_in_package(&canonical_root, &package_dir, manifest.as_ref(), subpath);
    }

    CssImportResolution::UnresolvedBarePackage
}

/// Standard browser-applied CSS at-rules defined by CSS specifications.
fn is_standard_at_rule(keyword: &str) -> bool {
    matches!(
        keyword.to_ascii_lowercase().as_str(),
        "@charset"
            | "@import"
            | "@namespace"
            | "@media"
            | "@supports"
            | "@layer"
            | "@keyframes"
            | "@-webkit-keyframes"
            | "@-moz-keyframes"
            | "@-o-keyframes"
            | "@font-face"
            | "@property"
            | "@container"
            | "@scope"
            | "@starting-style"
            | "@page"
            | "@counter-style"
            | "@font-feature-values"
            | "@font-palette-values"
            | "@position-try"
            | "@view-transition"
            | "@document"
            | "@-moz-document"
            | "@color-profile"
    )
}

fn location_for_span(path: &str, src: &str, start: usize, end: usize) -> Location {
    let prefix = &src[..start.min(src.len())];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() as u32 + 1;
    let column = prefix
        .rsplit_once('\n')
        .map_or(prefix, |(_, tail)| tail)
        .chars()
        .count() as u32
        + 1;
    Location {
        file: path.into(),
        line,
        column,
        start: start as u32,
        end: end as u32,
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum BlockKind {
    Normal,
    PageOrFontFeature,
}

fn is_ident_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_') || byte >= 0x80
}

/// Detect unknown CSS at-rules that are not part of standard browser-applied CSS.
/// Works directly on CSS source text so constructs that produce tree-sitter recovery nodes are
/// still detected reliably and without naming any framework.
pub(crate) fn unknown_at_rules(path: &str, src: &str) -> Vec<BuildTimeFinding> {
    let bytes = src.as_bytes();
    let mut findings = Vec::new();
    let mut index = 0usize;
    let mut at_statement_start = true;
    let mut paren_depth = 0usize;
    let mut block_stack: Vec<BlockKind> = Vec::new();
    let mut pending_block: Option<BlockKind> = None;

    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_whitespace() {
            index += 1;
            continue;
        }
        if bytes[index..].starts_with(b"/*") {
            let Some(end) = bytes[index + 2..]
                .windows(2)
                .position(|window| window == b"*/")
            else {
                break;
            };
            index += end + 4;
            continue;
        }
        if byte == b'\\' {
            at_statement_start = false;
            index = (index + 2).min(bytes.len());
            continue;
        }
        if matches!(byte, b'"' | b'\'') {
            let quote = byte;
            at_statement_start = false;
            index += 1;
            while index < bytes.len() {
                if bytes[index] == b'\\' {
                    index = (index + 2).min(bytes.len());
                } else if bytes[index] == quote {
                    index += 1;
                    break;
                } else {
                    index += 1;
                }
            }
            continue;
        }
        if byte == b'(' {
            paren_depth += 1;
            at_statement_start = false;
            index += 1;
            continue;
        }
        if byte == b')' {
            paren_depth = paren_depth.saturating_sub(1);
            at_statement_start = false;
            index += 1;
            continue;
        }
        if paren_depth == 0 {
            if byte == b'{' {
                block_stack.push(pending_block.take().unwrap_or(BlockKind::Normal));
                at_statement_start = true;
                index += 1;
                continue;
            }
            if byte == b'}' {
                block_stack.pop();
                pending_block = None;
                at_statement_start = true;
                index += 1;
                continue;
            }
            if byte == b';' {
                pending_block = None;
                at_statement_start = true;
                index += 1;
                continue;
            }
            if at_statement_start && byte == b'@' {
                let start = index;
                index += 1;
                while index < bytes.len() && is_ident_char(bytes[index]) {
                    index += 1;
                }
                if index > start + 1 {
                    let keyword = &src[start..index];
                    let in_special = block_stack
                        .last()
                        .is_some_and(|kind| *kind == BlockKind::PageOrFontFeature);
                    if keyword.eq_ignore_ascii_case("@page")
                        || keyword.eq_ignore_ascii_case("@font-feature-values")
                    {
                        pending_block = Some(BlockKind::PageOrFontFeature);
                    } else if !in_special && !is_standard_at_rule(keyword) {
                        findings.push(BuildTimeFinding {
                            summary: format!("unknown CSS at-rule {keyword}"),
                            location: location_for_span(path, src, start, index),
                        });
                    }
                }
                at_statement_start = false;
                continue;
            }
        }
        at_statement_start = false;
        index += 1;
    }

    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, path: &str, content: &str) {
        let full = root.join(path);
        fs::create_dir_all(full.parent().expect("parent")).expect("mkdir");
        fs::write(full, content).expect("write");
    }

    #[test]
    fn bare_import_resolves_package_exports_style_and_default_conditions() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "node_modules/@acme/ui/package.json",
            r#"{
              "name": "@acme/ui",
              "exports": {
                ".": { "style": "./dist/theme.css", "default": "./dist/index.js" },
                "./tokens.css": "./tokens.css",
                "./skins/*": { "default": "./skins/*.css" },
                "./script": { "default": "./dist/index.js" }
              }
            }"#,
        );
        write(root, "node_modules/@acme/ui/dist/theme.css", ":root{}\n");
        write(root, "node_modules/@acme/ui/dist/index.js", "export {};\n");
        write(root, "node_modules/@acme/ui/tokens.css", ":root{}\n");
        write(root, "node_modules/@acme/ui/skins/warm.css", ":root{}\n");
        write(root, "node_modules/@acme/ui/private.css", ":root{}\n");
        write(root, "src/app.css", "");

        let mut workspace = None;
        assert_eq!(
            resolve_css_import(root, "src/app.css", "@acme/ui", &mut workspace),
            CssImportResolution::Css("node_modules/@acme/ui/dist/theme.css".into())
        );
        assert_eq!(
            resolve_css_import(root, "src/app.css", "@acme/ui/tokens.css", &mut workspace),
            CssImportResolution::Css("node_modules/@acme/ui/tokens.css".into())
        );
        assert_eq!(
            resolve_css_import(root, "src/app.css", "@acme/ui/skins/warm", &mut workspace),
            CssImportResolution::Css("node_modules/@acme/ui/skins/warm.css".into())
        );
        assert_eq!(
            resolve_css_import(root, "src/app.css", "@acme/ui/script", &mut workspace),
            CssImportResolution::NonCss("node_modules/@acme/ui/dist/index.js".into())
        );
        // Package `exports` encapsulates unexported files.
        assert_eq!(
            resolve_css_import(root, "src/app.css", "@acme/ui/private.css", &mut workspace),
            CssImportResolution::UnresolvedBarePackage
        );
    }

    #[test]
    fn bare_import_falls_back_to_direct_path_and_workspace_package_without_node_modules() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(root, "package.json", r#"{"workspaces":["packages/*"]}"#);
        write(
            root,
            "packages/tokens/package.json",
            r#"{"name":"@ws/tokens","exports":{"./styles.css":"./styles.css"}}"#,
        );
        write(root, "packages/tokens/styles.css", ":root{--ink:#111;}\n");
        write(
            root,
            "node_modules/plain-pkg/package.json",
            r#"{"name":"plain-pkg","style":"./base.css"}"#,
        );
        write(root, "node_modules/plain-pkg/base.css", "body{}\n");
        write(root, "node_modules/plain-pkg/sub/extra.css", ".a{}\n");
        write(root, "src/app.css", "");

        let mut workspace = None;
        assert_eq!(
            resolve_css_import(root, "src/app.css", "@ws/tokens/styles.css", &mut workspace),
            CssImportResolution::Css("packages/tokens/styles.css".into())
        );
        assert_eq!(
            resolve_css_import(root, "src/app.css", "plain-pkg", &mut workspace),
            CssImportResolution::Css("node_modules/plain-pkg/base.css".into())
        );
        assert_eq!(
            resolve_css_import(
                root,
                "src/app.css",
                "plain-pkg/sub/extra.css",
                &mut workspace
            ),
            CssImportResolution::Css("node_modules/plain-pkg/sub/extra.css".into())
        );
        assert_eq!(
            resolve_css_import(root, "src/app.css", "plain-pkg/sub/extra", &mut workspace),
            CssImportResolution::Css("node_modules/plain-pkg/sub/extra.css".into())
        );
        assert_eq!(
            resolve_css_import(root, "src/app.css", "missing-pkg", &mut workspace),
            CssImportResolution::UnresolvedBarePackage
        );
    }

    #[test]
    fn bare_import_handles_exports_forms_encapsulation_and_relative_fallback() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "node_modules/str-export/package.json",
            r#"{"name":"str-export","exports":"./theme.css"}"#,
        );
        write(root, "node_modules/str-export/theme.css", ":root{}\n");
        write(
            root,
            "node_modules/top-cond/package.json",
            r#"{"name":"top-cond","exports":{"style":["./missing.css","./nested.css"],"default":"./fallback.css"}}"#,
        );
        write(root, "node_modules/top-cond/nested.css", ":root{}\n");
        write(root, "node_modules/top-cond/fallback.css", ":root{}\n");
        write(
            root,
            "node_modules/mixed-invalid/package.json",
            r#"{"name":"mixed-invalid","exports":{".":"./a.css","default":"./b.css"}}"#,
        );
        write(root, "node_modules/mixed-invalid/a.css", ":root{}\n");
        write(
            root,
            "node_modules/js-exports/package.json",
            r#"{"name":"js-exports","exports":{".":"./index.js"},"style":"./hidden.css"}"#,
        );
        write(root, "node_modules/js-exports/index.js", "export {};\n");
        write(root, "node_modules/js-exports/hidden.css", ":root{}\n");
        write(root, "node_modules/index-only/index.css", "body{}\n");
        write(root, "src/app.css", "");
        write(root, "src/sibling.css", "body{}\n");

        let mut workspace = None;
        assert_eq!(
            resolve_css_import(root, "src/app.css", "str-export", &mut workspace),
            CssImportResolution::Css("node_modules/str-export/theme.css".into())
        );
        assert_eq!(
            resolve_css_import(root, "src/app.css", "top-cond", &mut workspace),
            CssImportResolution::Css("node_modules/top-cond/nested.css".into())
        );
        assert_eq!(
            resolve_css_import(root, "src/app.css", "mixed-invalid", &mut workspace),
            CssImportResolution::UnresolvedBarePackage
        );
        assert_eq!(
            resolve_css_import(root, "src/app.css", "js-exports", &mut workspace),
            CssImportResolution::NonCss("node_modules/js-exports/index.js".into())
        );
        assert_eq!(
            resolve_css_import(root, "src/app.css", "index-only", &mut workspace),
            CssImportResolution::Css("node_modules/index-only/index.css".into())
        );
        assert_eq!(
            resolve_css_import(root, "src/app.css", "sibling.css", &mut workspace),
            CssImportResolution::Css("src/sibling.css".into())
        );
        assert_eq!(
            resolve_css_import(
                root,
                "src/app.css",
                "https://example.com/a.css",
                &mut workspace
            ),
            CssImportResolution::Remote
        );
    }

    #[cfg(unix)]
    #[test]
    fn bare_import_follows_in_project_workspace_symlink_and_rejects_escape() {
        use std::os::unix::fs::symlink;
        let outer = tempfile::tempdir().expect("outer");
        let root = outer.path().join("repo");
        write(
            &root,
            "packages/tokens/package.json",
            r#"{"name":"@ws/tokens","exports":{"./styles.css":{"default":"./styles.css"}}}"#,
        );
        write(&root, "packages/tokens/styles.css", ":root{}\n");
        write(
            outer.path(),
            "outside/package.json",
            r#"{"name":"escape","exports":{".":"./a.css"}}"#,
        );
        write(outer.path(), "outside/a.css", ":root{}\n");
        write(&root, "src/app.css", "");
        fs::create_dir_all(root.join("node_modules/@ws")).expect("scope");
        symlink(
            root.join("packages/tokens"),
            root.join("node_modules/@ws/tokens"),
        )
        .expect("workspace link");
        symlink(
            outer.path().join("outside"),
            root.join("node_modules/escape"),
        )
        .expect("escape link");

        let mut workspace = None;
        assert_eq!(
            resolve_css_import(
                &root,
                "src/app.css",
                "@ws/tokens/styles.css",
                &mut workspace
            ),
            CssImportResolution::Css("packages/tokens/styles.css".into())
        );
        assert_eq!(
            resolve_css_import(&root, "src/app.css", "escape", &mut workspace),
            CssImportResolution::UnresolvedBarePackage
        );
    }

    #[test]
    fn unknown_at_rules_detects_nonstandard_directives_and_ignores_standard_css() {
        let standard = r#"
            @charset "utf-8";
            @import "./tokens.css";
            @layer base, utilities;
            @property --x { syntax: "*"; inherits: false; }
            @media (min-width: 768px) { .a { content: "@not-a-rule"; } }
            /* @theme inside comment */
            @page { @top-center { content: "Page"; } }
            @container card (width > 300px) { .b { color: red; } }
        "#;
        assert!(unknown_at_rules("plain.css", standard).is_empty());

        let build_time = r#"
            @theme { --color-canvas: #f8fafc; }
            @custom-variant compact (&:where([data-density="compact"]));
            @utility page-frame { padding: 20px; }
            @source "../src";
            body { @apply bg-canvas; }
        "#;
        let found: Vec<String> = unknown_at_rules("app.css", build_time)
            .into_iter()
            .map(|item| item.summary)
            .collect();
        assert_eq!(
            found,
            vec![
                "unknown CSS at-rule @theme",
                "unknown CSS at-rule @custom-variant",
                "unknown CSS at-rule @utility",
                "unknown CSS at-rule @source",
                "unknown CSS at-rule @apply",
            ]
        );
    }
}
