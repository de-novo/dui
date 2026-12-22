//! Owns the cascade built from the stylesheets an executed document really used.

use super::{
    evidence_values::{numeric_u32, project_relative_evidence_path},
    font_faces::annotate_screen_font_face_evidence,
    hashing::sha256_hex,
};
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::{Map, Value};
use std::{collections::BTreeSet, path::Path};

fn empty_runtime_cascade() -> sm::BuiltCssCascade {
    sm::BuiltCssCascade {
        version: 1,
        support_baseline: Some(sm::BuiltCssSupportBaseline {
            engine: sm::BuiltCssSupportEngine::Chromium,
            data_version: dui_css::supports::SUPPORT_DATA_VERSION.into(),
        }),
        layers: Vec::new(),
        rules: Vec::new(),
        registered_properties: Vec::new(),
        keyframes: Vec::new(),
        candidate_sets: Vec::new(),
        match_limits: Vec::new(),
        unknown_sheets: Vec::new(),
    }
}

fn runtime_sheet_css(css: &str, media: &str) -> String {
    let media = media.trim();
    if media.is_empty() || media.eq_ignore_ascii_case("all") {
        css.to_owned()
    } else {
        format!("@media {media} {{\n{css}\n}}")
    }
}

/// Whether a sheet's rules can change any cascade decision: style rules, layer order,
/// registered custom properties, keyframes, or a feature the parser could not model. A sheet
/// of only `@font-face` (and `@charset`) rules changes which fonts exist, not any cell.
fn runtime_sheet_has_cascade_rules(path: &str, css: &str) -> bool {
    let Ok(file) = dui_css::StylesheetFile::parse(path, css.to_owned()) else {
        return true;
    };
    let table = dui_css::parse_file(&file).model;
    !(table.rules.is_empty()
        && table.layers.is_empty()
        && table.registered_properties.is_empty()
        && table.keyframes.is_empty()
        && table.match_limits.is_empty())
}

const RUNTIME_IMPORT_DEPTH: usize = 4;

/// Why the `@import` closure of a readable sheet is not represented exactly, if it is not.
/// A remote import is resolved against the sheet's URL and read from the remote resources
/// the shell passed to the executor (#935). A browser certainly refuses a cross-origin
/// response with a declared non-`text/css` content type, so such an import contributes no
/// rules; an untyped response (absent or empty `Content-Type`, or
/// `application/x-unknown-content-type`) is not a proven refusal because Chrome still
/// applies it, so it leaves its owning sheet unknown. A fetched import whose rules could
/// change a cell is not placed in the runtime table yet, so the sheet stays unknown; any
/// other import that was not read is unknown too.
fn runtime_sheet_import_gap(
    sheet_url: Option<&url::Url>,
    path: &str,
    css: &str,
    remote: &Map<String, Value>,
    depth: usize,
) -> Option<String> {
    let Ok(file) = dui_css::StylesheetFile::parse(path, css.to_owned()) else {
        return Some("the sheet could not be parsed for @import rules".to_owned());
    };
    for import in dui_css::fonts::scan_fonts(&file).imports {
        let absolute = match sheet_url {
            Some(base) => base.join(&import.url).ok(),
            None => url::Url::parse(&import.url).ok(),
        }
        .filter(|url| matches!(url.scheme(), "http" | "https"))
        .map(|mut url| {
            url.set_fragment(None);
            url
        });
        let entry = absolute
            .as_ref()
            .and_then(|url| remote.get(url.as_str()))
            .and_then(Value::as_object);
        let (Some(url), Some(entry)) = (absolute.as_ref(), entry) else {
            return Some("an @import in the sheet is not resolved".to_owned());
        };
        if entry.get("status").and_then(Value::as_str) != Some("fetched") {
            let reason = entry
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("it could not be read");
            return Some(format!("remote @import {url} was not read: {reason}"));
        }
        let content_type = entry.get("contentType").and_then(Value::as_str);
        let refused = entry
            .get("stylesheetRefused")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| {
                dui_built_css::remote::stylesheet_content_type_refused(content_type)
            });
        if refused {
            // A browser certainly refuses a declared non-text/css response: no rules.
            continue;
        }
        if content_type
            .map(dui_built_css::remote::mime_essence)
            .as_deref()
            != Some("text/css")
        {
            let described = dui_built_css::remote::describe_content_type(content_type);
            return Some(format!(
                "remote @import {url} content type is not proven ({described}); a browser may still apply it as CSS"
            ));
        }
        let body = entry
            .get("body")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let import_path = format!("{path}#import-{depth}");
        if runtime_sheet_has_cascade_rules(&import_path, body) {
            return Some(format!(
                "remote @import {url} has rules that the browserless cascade does not place"
            ));
        }
        if depth >= RUNTIME_IMPORT_DEPTH {
            return Some(format!(
                "remote @import {url} exceeds the import depth bound"
            ));
        }
        let final_url = entry
            .get("finalUrl")
            .and_then(Value::as_str)
            .and_then(|text| url::Url::parse(text).ok())
            .unwrap_or_else(|| url.clone());
        if let Some(gap) =
            runtime_sheet_import_gap(Some(&final_url), &import_path, body, remote, depth + 1)
        {
            return Some(gap);
        }
    }
    None
}

/// The standards-level bound on where an unknown sheet applies. The `media` value
/// observed at settle bounds a sheet only when no network load is still pending for
/// it: a link whose rules were not read, or any sheet with an unresolved `@import`,
/// would finish loading under browser conditions and fire `load`, and a handler may
/// then change `media` (CSSOM `MediaList`). Such sheets stay unbounded.
fn unknown_sheet_media_bound(media: &str, load_pending: bool) -> Vec<sm::BuiltCssMediaCondition> {
    let media = media.trim();
    if load_pending || media.is_empty() || media.eq_ignore_ascii_case("all") {
        return Vec::new();
    }
    vec![dui_css::cascade::media_condition(media)]
}

/// Build the author cascade observed by the settled execution. The probe output is the
/// ordering evidence: document owner nodes first, then adopted sheets. Every sheet is
/// parsed through the same concatenated built-CSS path instead of being simulated.
/// `remote` is the remote stylesheet input the shell gave the executor.
fn runtime_stylesheet_cascade(
    execution: &Value,
    remote: &Map<String, Value>,
) -> Option<(sm::BuiltCssCascade, Vec<sm::Diagnostic>)> {
    let sheets = execution.get("stylesheets")?.as_array()?;
    let mut owned = Vec::<(String, String)>::new();
    // Per entry of `owned`: the sheet position, its URL and its settled media.
    let mut owned_sheets = Vec::<(u32, Option<String>, String)>::new();
    let mut unknown_sheets = Vec::<sm::BuiltCssUnknownSheet>::new();
    for (position, sheet) in sheets.iter().enumerate() {
        if sheet.get("disabled").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        // A declared failed load is an observed load failure: the sheet has no rules.
        if sheet.get("status").and_then(Value::as_str) == Some("failed") {
            continue;
        }
        let readable = sheet.get("status").and_then(Value::as_str) == Some("readable");
        let unsupported_reason = sheet.get("unsupportedReason").and_then(Value::as_str);
        let kind = sheet
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("stylesheet");
        let serialized_css = sheet.get("cssText").and_then(Value::as_str);
        let css = if kind == "style"
            && sheet.get("initial").and_then(Value::as_bool) == Some(true)
            && sheet.get("runtimeModified").and_then(Value::as_bool) != Some(true)
        {
            sheet
                .get("initialText")
                .and_then(Value::as_str)
                .or(serialized_css)
        } else {
            serialized_css
        };
        let path = format!("browserless-runtime-stylesheet/{position:04}-{kind}.css");
        // Relative URLs in a sheet resolve against the sheet's own URL (its final URL after
        // redirects for a remote sheet), and against the document for a `<style>` element.
        let sheet_url = sheet
            .get("finalUrl")
            .or_else(|| sheet.get("resolvedHref"))
            .or_else(|| execution.get("settledUrl"))
            .and_then(Value::as_str)
            .and_then(|text| url::Url::parse(text).ok());
        let import_gap = if readable {
            css.and_then(|css| runtime_sheet_import_gap(sheet_url.as_ref(), &path, css, remote, 0))
        } else {
            None
        };
        let css_has_import = import_gap.is_some();
        let media = sheet
            .get("media")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let unknown_reason = if !readable {
            Some(
                sheet
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("the sheet's rules could not be read")
                    .to_owned(),
            )
        } else if let Some(reason) = unsupported_reason {
            Some(reason.to_owned())
        } else if let Some(gap) = import_gap {
            Some(gap)
        } else if css.is_none() {
            Some("the sheet's rules could not be read".to_owned())
        } else {
            None
        };
        if let Some(reason) = unknown_reason {
            let load_pending =
                (kind == "link" && !readable) || unsupported_reason.is_some() || css_has_import;
            let href = sheet
                .get("resolvedHref")
                .and_then(Value::as_str)
                .or_else(|| sheet.get("href").and_then(Value::as_str))
                .filter(|href| !href.is_empty())
                .map(str::to_owned);
            unknown_sheets.push(sm::BuiltCssUnknownSheet {
                position: position as u32,
                href,
                reason,
                when: unknown_sheet_media_bound(media, load_pending),
            });
        }
        if !readable {
            continue;
        }
        let Some(css) = css else {
            continue;
        };
        owned.push((path, runtime_sheet_css(css, media)));
        let href = sheet
            .get("resolvedHref")
            .and_then(Value::as_str)
            .or_else(|| sheet.get("href").and_then(Value::as_str))
            .filter(|href| !href.is_empty())
            .map(str::to_owned);
        owned_sheets.push((position as u32, href, media.to_owned()));
    }
    let whole_document_unreadable = |reason: &str| {
        let mut table = empty_runtime_cascade();
        table.unknown_sheets.push(sm::BuiltCssUnknownSheet {
            position: 0,
            href: None,
            reason: reason.to_owned(),
            when: Vec::new(),
        });
        table
    };
    let table_pair = if owned.is_empty() {
        (empty_runtime_cascade(), Vec::new())
    } else {
        let sources: Vec<_> = owned
            .iter()
            .enumerate()
            .map(|(index, (path, css))| dui_css::StylesheetSource {
                path,
                src: css,
                order_tied: false,
                order_group: index as u32,
            })
            .collect();
        let Ok(combined) = dui_css::combine_sources(&sources) else {
            return Some((
                whole_document_unreadable(
                    "the document's runtime stylesheets could not be combined",
                ),
                Vec::new(),
            ));
        };
        let Ok(file) = dui_css::StylesheetFile::parse("<dui-runtime-css>.css", combined.src) else {
            return Some((
                whole_document_unreadable("the document's runtime stylesheets could not be parsed"),
                Vec::new(),
            ));
        };
        // Recoverable syntax errors are handled per rule by the same parser the map path
        // uses for build CSS; they do not make the whole document unreadable.
        // A browser parses every sheet on its own. A top-level node that runs across a sheet
        // boundary in the concatenated parse means the rules after it were not read the way
        // the browser reads them, so every sheet it spans is unknown.
        for index in sheets_spanned_by_parse_errors(&file, &combined.segments) {
            let Some((position, href, media)) = owned_sheets.get(index) else {
                continue;
            };
            unknown_sheets.push(sm::BuiltCssUnknownSheet {
                position: *position,
                href: href.clone(),
                reason: "css-parse: a syntax error, unclosed block or unterminated comment runs across this sheet's boundary, so its rules were not read as a browser reads them".to_owned(),
                when: unknown_sheet_media_bound(media, false),
            });
        }
        // Sheet starts keep each sheet's CSS Namespaces scope while source order remains
        // document-wide.
        let sheet_starts: Vec<u32> = combined
            .segments
            .iter()
            .map(|segment| segment.start)
            .collect();
        let mut parsed = dui_css::parse_concatenated_file(&file, &sheet_starts);
        dui_css::finish_concatenated_cascade(&mut parsed, &combined.segments, &combined.line_maps);
        let mut table = parsed.model;
        table.candidate_sets.clear();
        (table, parsed.drops)
    };
    unknown_sheets.sort_by_key(|sheet| sheet.position);
    unknown_sheets.dedup_by_key(|sheet| sheet.position);
    let (mut table, drops) = table_pair;
    table.unknown_sheets = unknown_sheets;
    Some((table, drops))
}

/// Indexes of the concatenated segments whose parse is not their own. A browser parses each
/// sheet on its own, so in a faithful concatenated parse every top-level node lies inside one
/// segment. A node that runs across a boundary (a syntax error the parser could not recover
/// from, an unclosed block or an unterminated comment) has taken text of the next sheet, so
/// every segment it spans is reported.
fn sheets_spanned_by_parse_errors(
    file: &dui_css::StylesheetFile,
    segments: &[dui_css::BuiltCssSegment],
) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    if segments.len() < 2 {
        return out;
    }
    let segment_at = |byte: usize| {
        segments
            .iter()
            .position(|segment| (byte as u32) < segment.end)
            .unwrap_or(segments.len() - 1)
    };
    let root = file.tree.root_node();
    let mut cursor = root.walk();
    for node in root.children(&mut cursor) {
        if node.end_byte() <= node.start_byte() {
            continue;
        }
        let first = segment_at(node.start_byte());
        let last = segment_at(node.end_byte() - 1);
        if first != last {
            out.extend(first..=last);
        }
    }
    out
}

fn append_runtime_stylesheet_files(model: &mut SourceModel, execution: &Value) {
    let Some(sheets) = execution.get("stylesheets").and_then(Value::as_array) else {
        return;
    };
    for (position, sheet) in sheets.iter().enumerate() {
        let Some(css) = sheet.get("cssText").and_then(Value::as_str) else {
            continue;
        };
        let kind = sheet
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("stylesheet");
        let path = format!("browserless-runtime-stylesheet/{position:04}-{kind}.css");
        if model.files.iter().any(|file| file.path == path) {
            continue;
        }
        let file = sm::SourceFile {
            path: path.clone(),
            language: sm::Language::Css,
            sha256: sha256_hex(css.as_bytes()),
            imports: Vec::new(),
        };
        let index = model
            .files
            .iter()
            .position(|existing| existing.path > path)
            .unwrap_or(model.files.len());
        model.files.insert(index, file);
    }
}

fn record_initial_stylesheet_evidence(
    model: &mut SourceModel,
    execution: &Value,
    project_root: &Path,
    html: &Path,
) {
    let Some(sheets) = execution.get("stylesheets").and_then(Value::as_array) else {
        return;
    };
    let screens: Vec<String> = model
        .screens
        .iter()
        .map(|screen| screen.id.clone())
        .collect();
    if screens.is_empty() {
        return;
    }
    let html_file = html
        .canonicalize()
        .ok()
        .and_then(|path| project_relative_evidence_path(&path.to_string_lossy(), project_root));
    for (position, sheet) in sheets.iter().enumerate() {
        if sheet.get("initial").and_then(Value::as_bool) != Some(true) {
            continue;
        }
        let kind = sheet
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("stylesheet");
        let observed = if kind == "style" {
            sm::StyleEvidenceKind::StyleElement
        } else {
            sm::StyleEvidenceKind::StylesheetLink
        };
        let href = sheet
            .get("resolvedHref")
            .and_then(Value::as_str)
            .or_else(|| sheet.get("href").and_then(Value::as_str))
            .filter(|href| !href.is_empty())
            .map(str::to_owned);
        let file = sheet
            .get("file")
            .and_then(Value::as_str)
            .and_then(|file| project_relative_evidence_path(file, project_root))
            .or_else(|| {
                if kind == "style" {
                    html_file.clone()
                } else {
                    None
                }
            });
        let cascade_file = Some(format!(
            "browserless-runtime-stylesheet/{position:04}-{kind}.css"
        ));
        if sheet.get("status").and_then(Value::as_str) == Some("readable")
            && sheet.get("disabled").and_then(Value::as_bool) != Some(true)
        {
            let readable = sm::ReadableStylesheet {
                href: href.clone(),
                file,
                cascade_file,
                source_start: numeric_u32(sheet.get("sourceStartByte")),
                source_end: numeric_u32(sheet.get("sourceEndByte")),
            };
            let document = model.document_style.get_or_insert_with(Default::default);
            for screen in &screens {
                document.record_readable_stylesheet(screen, Some(observed), readable.clone());
            }
        }
        // A failed load (a declared failure, or a response the executor refused as a
        // stylesheet) is a known fact: the sheet has no rules. It is not incomplete style
        // evidence; `record_failed_stylesheet_loads` reports it.
        let unreadable_initial = sheet.get("status").and_then(Value::as_str) == Some("unreadable");
        if unreadable_initial {
            let reason = sheet
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("An initial document stylesheet could not be read.")
                .to_owned();
            if !model.diagnostics.iter().any(|diagnostic| {
                diagnostic.code == "initial-stylesheet-unreadable" && diagnostic.message == reason
            }) {
                model.diagnostics.push(sm::Diagnostic {
                    code: "initial-stylesheet-unreadable".into(),
                    message: reason.clone(),
                    location: None,
                });
            }
            let href = href
                .or_else(|| {
                    sheet
                        .get("ownerXpath")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| kind.to_owned());
            let document = model.document_style.get_or_insert_with(Default::default);
            for screen in &screens {
                document.record_style_evidence(
                    screen,
                    Some(observed),
                    Some(sm::UnreadableStylesheet {
                        href: href.clone(),
                        reason: reason.clone(),
                    }),
                );
            }
        }
    }
}

/// Every stylesheet whose load failed contributes no rules. The executor gives the reason,
/// for example the href and the content type of a response it refused as a stylesheet.
fn record_failed_stylesheet_loads(model: &mut SourceModel, execution: &Value) {
    let Some(sheets) = execution.get("stylesheets").and_then(Value::as_array) else {
        return;
    };
    for sheet in sheets {
        if sheet.get("status").and_then(Value::as_str) != Some("failed") {
            continue;
        }
        let href = sheet
            .get("resolvedHref")
            .and_then(Value::as_str)
            .or_else(|| sheet.get("href").and_then(Value::as_str))
            .filter(|href| !href.is_empty())
            .unwrap_or("stylesheet");
        let reason = sheet
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("the stylesheet load failed");
        let message = format!("{href}: {reason}");
        if !model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stylesheet-load-failed" && diagnostic.message == message
        }) {
            model.diagnostics.push(sm::Diagnostic {
                code: "stylesheet-load-failed".into(),
                message,
                location: None,
            });
        }
    }
}

/// The executed document's own sheets replace the map-time sheet evidence: readable sheets
/// (checked against the replaced table) and unreadable ones alike. A map-time entry for a
/// remote sheet the shell has since read (#935) would otherwise keep claiming the sheet is
/// unread. The executed document's initial sheets are recorded next, readable or not.
fn supersede_static_readable_stylesheets(model: &mut SourceModel) {
    let Some(document) = model.document_style.as_mut() else {
        return;
    };
    document.external_stylesheets.clear();
    for evidence in &mut document.style_evidence {
        evidence
            .readable_stylesheets
            .retain(|sheet| sheet.cascade_file.is_some());
        evidence.unreadable_stylesheets.clear();
    }
}

pub(super) fn apply_runtime_stylesheet_cascade(
    model: &mut SourceModel,
    execution: &Value,
    project_root: &Path,
    html: &Path,
    remote: &Map<String, Value>,
    viewport_width: f64,
    viewport_height: Option<f64>,
) {
    let Some((table, parse_drops)) = runtime_stylesheet_cascade(execution, remote) else {
        record_initial_stylesheet_evidence(model, execution, project_root, html);
        record_failed_stylesheet_loads(model, execution);
        return;
    };
    // Parse-time drops are correct per CSS Syntax but never silent.
    model.diagnostics.extend(parse_drops);
    // The executed document's sheets replace the map-time cascade, so the map-time readable
    // sheet evidence checked against that table goes with it. The executed document's own
    // initial sheets are recorded next, each tied to the serialized file it was built from.
    supersede_static_readable_stylesheets(model);
    record_initial_stylesheet_evidence(model, execution, project_root, html);
    record_failed_stylesheet_loads(model, execution);
    annotate_screen_font_face_evidence(
        model,
        execution,
        project_root,
        html,
        viewport_width,
        viewport_height,
    );
    append_runtime_stylesheet_files(model, execution);
    let unknown = table.unknown_sheets.len();
    let unbounded = table
        .unknown_sheets
        .iter()
        .filter(|sheet| sheet.when.is_empty())
        .count();
    model.built_css_cascade = Some(table);
    if unknown > 0 {
        model.diagnostics.push(sm::Diagnostic {
            code: "runtime-stylesheet-unreadable".into(),
            message: format!(
                "{unknown} runtime stylesheet(s) could not be read or parsed ({unbounded} without a media bound); cascade winners they could override are unresolved."
            ),
            location: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{
        apply_runtime_stylesheet_cascade, runtime_sheet_import_gap, runtime_stylesheet_cascade,
    };
    use crate::browserless_expand::{
        font_faces::annotate_screen_font_face_evidence, hashing::sha256_hex,
    };
    use dui_core::source_model::{self as sm, SourceModel};
    use serde_json::{Map, json};

    #[test]
    fn a_bracketed_unquoted_font_url_does_not_hide_later_sheets() {
        let execution = json!({
            "stylesheets":[
                {"kind":"style","status":"readable",
                 "cssText":"@font-face{src:url(/f/G[wght].ttf) format('truetype');font-family:G}"},
                {"kind":"style","status":"readable","cssText":".a{text-align:center}"}
            ]
        });
        let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
            panic!("sheets create the execution cascade")
        };
        assert!(
            table.unknown_sheets.is_empty(),
            "{:?}",
            table.unknown_sheets
        );
        assert_eq!(table.rules.len(), 1);
        assert_eq!(table.rules[0].selector, ".a");
        assert!(table.rules[0].match_limits.is_empty());
        assert_eq!(
            table.rules[0].declarations[0].from.location.file,
            "browserless-runtime-stylesheet/0001-style.css"
        );
    }

    #[test]
    fn a_parse_that_runs_across_a_sheet_boundary_makes_those_sheets_unknown() {
        for first in [".a{color:red", "/* open", "@media print{.a{color:red}"] {
            let execution = json!({
                "stylesheets":[
                    {"kind":"style","status":"readable","cssText":first},
                    {"kind":"link","status":"readable","href":"/b.css","cssText":".b{text-align:center}"},
                    {"kind":"style","status":"readable","cssText":".c{color:blue}"}
                ]
            });
            let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
                panic!("sheets create the execution cascade")
            };
            let positions: Vec<_> = table.unknown_sheets.iter().map(|s| s.position).collect();
            assert!(positions.starts_with(&[0, 1]), "{first}: {positions:?}");
            assert!(
                table
                    .unknown_sheets
                    .iter()
                    .all(|s| s.reason.starts_with("css-parse:")),
                "{first}"
            );
        }
        let balanced = json!({
            "stylesheets":[
                {"kind":"style","status":"readable","cssText":".a{color:red}"},
                {"kind":"style","status":"readable","cssText":".b{text-align:center}"}
            ]
        });
        let Some((table, _)) = runtime_stylesheet_cascade(&balanced, &Map::new()) else {
            panic!("sheets create the execution cascade")
        };
        assert!(table.unknown_sheets.is_empty());
    }

    #[test]
    fn unmodified_initial_style_uses_exact_document_text() {
        let execution = json!({
            "stylesheets":[{
                "kind":"style",
                "status":"readable",
                "initial":true,
                "runtimeModified":false,
                "cssText":".x { font-size: 12px; }",
                "initialText":".x { font-size:   12px; }"
            }]
        });
        let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
            panic!("initial sheet creates the execution cascade")
        };
        assert_eq!(table.rules.len(), 1);
        assert_eq!(
            table.rules[0].declarations[0].from.text,
            "font-size:   12px;"
        );
    }

    #[test]
    fn a_read_remote_sheet_replaces_the_map_time_unread_marker() {
        let directory = tempfile::tempdir().expect("tempdir");
        let project = directory.path();
        std::fs::create_dir_all(project.join("dist")).expect("dist");
        std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
        let remote = "https://fonts.example.invalid/f.css";
        let mut model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
            "components":[{
                "id":"root","name":"root",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                "root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}
            }],
            "documentStyle":{
                "externalStylesheets":[remote],
                "styleEvidence":[{
                    "screen":"route:/",
                    "observed":["stylesheet-link"],
                    "unreadableStylesheets":[{"href":remote,"reason":"external stylesheet rules are unavailable without fetching"}]
                }]
            }
        }))
        .expect("valid test source model");
        let execution = json!({
            "stylesheets":[
                {"kind":"link","status":"readable","initial":true,"media":"",
                 "href":remote,"resolvedHref":remote,"source":"remote-resource",
                 "cssText":"@font-face{font-family:A;src:url(a.woff2)}"}
            ]
        });
        apply_runtime_stylesheet_cascade(
            &mut model,
            &execution,
            project,
            &project.join("dist/index.html"),
            &Map::new(),
            1440.0,
            Some(920.0),
        );
        let document = model.document_style.as_ref().expect("document style");
        assert!(document.external_stylesheets.is_empty());
        let evidence = &document.style_evidence[0];
        assert!(evidence.unreadable_stylesheets.is_empty(), "{evidence:?}");
        assert_eq!(evidence.readable_stylesheets.len(), 1);
        assert_eq!(
            evidence.readable_stylesheets[0].href.as_deref(),
            Some(remote)
        );
        let table = model.built_css_cascade.as_ref().expect("runtime cascade");
        assert!(table.unknown_sheets.is_empty());
    }

    #[test]
    fn executed_sheets_replace_static_readable_evidence_and_report_failed_loads() {
        let directory = tempfile::tempdir().expect("tempdir");
        let project = directory.path();
        std::fs::create_dir_all(project.join("dist/assets")).expect("assets");
        std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
        std::fs::write(project.join("dist/assets/app.css"), ".x{}").expect("css");
        let mut model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
            "components":[{
                "id":"root","name":"root",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                "root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}
            }],
            "documentStyle":{"styleEvidence":[{
                "screen":"route:/",
                "observed":["stylesheet-link"],
                "readableStylesheets":[{"file":"assets/app.css"}]
            }]}
        }))
        .expect("valid test source model");
        let execution = json!({
            "stylesheets":[
                {"kind":"link","status":"readable","initial":true,"media":"",
                 "href":"/assets/app.css","resolvedHref":"https://dui.local/assets/app.css",
                 "file":project.join("dist/assets/app.css").to_string_lossy(),
                 "cssText":".x{}"},
                {"kind":"link","status":"failed","initial":true,"media":"print",
                 "href":"/assets/face.ttf","resolvedHref":"https://dui.local/assets/face.ttf",
                 "contentType":"font/ttf",
                 "reason":"stylesheet https://dui.local/assets/face.ttf is served as font/ttf, not text/css"}
            ]
        });
        apply_runtime_stylesheet_cascade(
            &mut model,
            &execution,
            project,
            &project.join("dist/index.html"),
            &Map::new(),
            1440.0,
            Some(920.0),
        );
        let document = model.document_style.as_ref().expect("document style");
        let evidence = &document.style_evidence[0];
        assert_eq!(
            evidence.readable_stylesheets,
            vec![sm::ReadableStylesheet {
                href: Some("https://dui.local/assets/app.css".into()),
                file: Some("dist/assets/app.css".into()),
                cascade_file: Some("browserless-runtime-stylesheet/0000-link.css".into()),
                source_start: None,
                source_end: None,
            }],
            "the executed document's sheet replaces the static entry"
        );
        assert!(
            evidence.unreadable_stylesheets.is_empty(),
            "a failed load is not incomplete evidence: {evidence:?}"
        );
        let table = model.built_css_cascade.as_ref().expect("runtime cascade");
        assert!(table.unknown_sheets.is_empty());
        let failed: Vec<_> = model
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == "stylesheet-load-failed")
            .collect();
        assert_eq!(failed.len(), 1);
        assert!(
            failed[0]
                .message
                .contains("https://dui.local/assets/face.ttf")
        );
        assert!(failed[0].message.contains("font/ttf"));
    }

    #[test]
    fn unreadable_sheets_become_positioned_unknown_candidates() {
        let execution = json!({
            "stylesheets":[
                {"kind":"link","status":"unreadable","media":"print",
                 "href":"https://styles.example.invalid/a.css",
                 "reason":"stylesheet link does not resolve"},
                {"kind":"link","status":"failed","media":"",
                 "href":"https://styles.example.invalid/b.css"},
                {"kind":"link","status":"unreadable","disabled":true,"media":"",
                 "href":"https://styles.example.invalid/c.css"},
                {"kind":"style","status":"unreadable","media":"(max-width: 600px)",
                 "reason":"no CSSOM sheet"},
                {"kind":"style","status":"readable","cssText":".x { color: red; }"},
                {"kind":"style","status":"readable",
                 "unsupportedReason":"@import in a runtime stylesheet cannot be resolved",
                 "media":"(min-width: 10px)",
                 "cssText":".y { color: blue; }"}
            ]
        });
        let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
            panic!("sheets create the execution cascade")
        };
        // Readable rules still enter the table, including the readable part of a sheet
        // whose import is unknown.
        assert_eq!(table.rules.len(), 2);
        let unknown: Vec<_> = table
            .unknown_sheets
            .iter()
            .map(|sheet| (sheet.position, sheet.when.len()))
            .collect();
        // The failed and the disabled sheet contribute no rules. A link whose load is
        // still pending and a sheet with a pending import are not bounded by `media`.
        assert_eq!(unknown, vec![(0, 0), (3, 1), (5, 0)]);
        assert_eq!(
            table.unknown_sheets[0].href.as_deref(),
            Some("https://styles.example.invalid/a.css")
        );
        assert!(table.match_limits.is_empty());
    }

    #[test]
    fn stylesheet_imports_resolve_through_the_remote_resources_the_executor_received() {
        let sheet = url::Url::parse("https://dui.local/assets/app.css").expect("sheet url");
        let remote = json!({
            "https://fonts.example.invalid/fonts.css": {
                "status": "fetched", "contentType": "text/css; charset=utf-8",
                "finalUrl": "https://fonts.example.invalid/v2/fonts.css",
                "body": "@import \"nested.css\";@font-face{font-family:A;src:url(a.woff2)}"
            },
            "https://fonts.example.invalid/v2/nested.css": {
                "status": "fetched", "contentType": "text/css",
                "body": "@font-face{font-family:B;src:url(b.woff2)}"
            },
            "https://cdn.example.invalid/rules.css": {
                "status": "fetched", "contentType": "text/css", "body": ".x{color:red}"
            },
            "https://cdn.example.invalid/image.css": {
                "status": "fetched", "contentType": "image/png", "body": ""
            },
            "https://cdn.example.invalid/plain.css": {
                "status": "fetched", "contentType": "text/plain", "body": "", "stylesheetRefused": true
            },
            "https://cdn.example.invalid/absent.css": {
                "status": "fetched", "contentType": null, "body": "", "stylesheetRefused": false
            },
            "https://cdn.example.invalid/empty.css": {
                "status": "fetched", "contentType": "", "body": "", "stylesheetRefused": false
            },
            "https://cdn.example.invalid/unknown.css": {
                "status": "fetched", "contentType": "application/x-unknown-content-type", "body": "", "stylesheetRefused": false
            },
            "https://cdn.example.invalid/offline.css": {
                "status": "unavailable", "reason": "offline: the remote resource cache has no copy"
            }
        });
        let remote = remote.as_object().expect("remote map");
        let gap = |css: &str| runtime_sheet_import_gap(Some(&sheet), "sheet.css", css, remote, 0);
        // A fetched font-only import (and its own import, resolved against its final URL)
        // contributes no cascade rule.
        assert_eq!(
            gap("@import \"https://fonts.example.invalid/fonts.css\";.x{color:red}"),
            None
        );
        // A browser refuses a declared cross-origin non-CSS response: no rules.
        assert_eq!(
            gap("@import url(https://cdn.example.invalid/image.css);"),
            None
        );
        assert_eq!(
            gap("@import url(https://cdn.example.invalid/plain.css);"),
            None
        );
        // Untyped responses are not proven refusals because Chrome still applies them,
        // so they leave the owning sheet unknown with their precise reason.
        for (url, expected_label) in [
            ("https://cdn.example.invalid/absent.css", "no content type"),
            (
                "https://cdn.example.invalid/empty.css",
                "empty content type",
            ),
            (
                "https://cdn.example.invalid/unknown.css",
                "application/x-unknown-content-type",
            ),
        ] {
            let reason = gap(&format!("@import url({url});"))
                .unwrap_or_else(|| panic!("{url} must leave the owning sheet unknown"));
            assert!(
                reason.contains("content type is not proven") && reason.contains(expected_label),
                "{url}: {reason}"
            );
        }
        assert!(
            gap("@import \"https://cdn.example.invalid/rules.css\";")
                .is_some_and(|reason| reason.contains("does not place"))
        );
        assert!(
            gap("@import \"https://cdn.example.invalid/offline.css\";")
                .is_some_and(|reason| reason.contains("offline"))
        );
        // Unread imports, remote or local, stay unresolved.
        assert!(gap("@import \"https://elsewhere.example.invalid/x.css\";").is_some());
        assert!(gap("@import \"./missing.css\";.x{color:red}").is_some());
        assert_eq!(
            gap("/* @import is not a statement here */.x{color:red}"),
            None
        );
    }

    #[test]
    fn screen_font_evidence_follows_settled_media_and_load_outcome() {
        let cases = [
            (
                "selected dark preference applies",
                "readable",
                "(prefers-color-scheme:dark)",
                sm::FontFaceScreenApplicability::Applies,
            ),
            (
                "opposite preference excludes the sheet",
                "readable",
                "(prefers-color-scheme:light)",
                sm::FontFaceScreenApplicability::DoesNotApply,
            ),
            (
                "a print sheet whose executed load handler made it screen-applicable",
                "readable",
                "",
                sm::FontFaceScreenApplicability::Applies,
            ),
            (
                "a print-only sheet with no handler",
                "readable",
                "print",
                sm::FontFaceScreenApplicability::DoesNotApply,
            ),
            (
                "a sheet whose load outcome is unknown",
                "unreadable",
                "",
                sm::FontFaceScreenApplicability::Unknown,
            ),
        ];
        for (label, status, media, applicability) in cases {
            let directory = tempfile::tempdir().expect("tempdir");
            let project = directory.path();
            std::fs::create_dir_all(project.join("dist")).expect("dist");
            std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
            let remote = "https://styles.example.invalid/face.css";
            let mut model: SourceModel = serde_json::from_value(json!({
                "schemaVersion":1,
                "extractor":{"name":"test","version":"0"},
                "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
                "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax",
                    "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
                "components":[{
                    "id":"root","name":"root",
                    "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                    "root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}
                }],
                "documentStyle":{"fontFaces":[{
                    "id":format!("{remote}#font-face-0"),
                    "family":"Evidence Face",
                    "stylesheet":remote,
                    "sources":[{"kind":"external","url":"https://styles.example.invalid/face.woff2"}],
                    "origin":"syntax",
                    "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}
                }]}
            }))
            .expect("valid test source model");
            let execution = json!({
                "preferredColorScheme":"dark",
                "stylesheets":[{
                    "kind":"link","status":status,"initial":true,"media":media,
                    "href":remote,"resolvedHref":remote,
                    "reason":"offline: the remote resource cache has no copy",
                    "cssText":"@font-face{font-family:Evidence Face;src:url(face.woff2)}"
                }]
            });
            apply_runtime_stylesheet_cascade(
                &mut model,
                &execution,
                project,
                &project.join("dist/index.html"),
                &Map::new(),
                1440.0,
                Some(920.0),
            );
            let faces = &model
                .document_style
                .as_ref()
                .expect("document style")
                .font_faces;
            assert_eq!(faces.len(), 1, "{label}: the font fact stays in the model");
            assert_eq!(
                faces[0]
                    .screen_evidence
                    .as_ref()
                    .map(|evidence| evidence.status),
                Some(applicability),
                "{label}"
            );
            assert_eq!(
                model
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code == "screen-font-evidence-unknown"),
                applicability == sm::FontFaceScreenApplicability::Unknown,
                "{label}: diagnostic state"
            );
            let table = model.built_css_cascade.as_ref().expect("runtime cascade");
            if status == "unreadable" {
                assert_eq!(table.unknown_sheets.len(), 1, "{label}");
            } else {
                assert!(table.unknown_sheets.is_empty(), "{label}");
            }
        }
    }

    #[test]
    fn settled_media_from_executed_sheet_events_is_a_fact_not_an_unknown() {
        let execution = json!({
            "stylesheets": [
                {"kind":"link","status":"readable","media":"",
                 "href":"https://fonts.example.invalid/f.css",
                 "cssText":"@font-face{font-family:A;src:url(a.woff2)}"},
                {"kind":"link","status":"readable","media":"print",
                 "href":"https://cdn.example.invalid/r.css",
                 "cssText":".x{color:red}"},
                {"kind":"style","status":"readable","cssText":".y{color:blue}"}
            ]
        });
        let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
            panic!("sheets create the execution cascade")
        };
        // The first link's handler ran in the worker and removed `media`; the second stayed
        // print-only. Neither fact is an unknown sheet. The cascade still contains the
        // print-bound rule so media evaluation can answer no without guessing.
        assert!(
            table.unknown_sheets.is_empty(),
            "{:?}",
            table.unknown_sheets
        );
        assert_eq!(table.rules.len(), 2);
    }

    #[test]
    fn a_proven_constituent_is_represented_by_its_exact_executed_container() {
        let directory = tempfile::tempdir().expect("tempdir");
        let project = directory.path();
        std::fs::create_dir_all(project.join("dist")).expect("dist");
        std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
        let part = "@font-face{font-family:Contained;src:url(face.woff2)}\n";
        let rest = ".x{color:red}\n";
        let combined = format!("{part}{rest}");
        let part_sha = sha256_hex(part.as_bytes());
        let combined_sha = sha256_hex(combined.as_bytes());
        let mut model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
            "components":[{
                "id":"root","name":"root",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                "root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}
            }],
            "documentStyle":{
                "stylesheetContainers":[{
                    "stylesheet":"dist/assets/part.css",
                    "stylesheetSha256":part_sha,
                    "artifact":"dist/assets/combined.css",
                    "artifactSha256":combined_sha
                }],
                "fontFaces":[{
                    "id":"dist/assets/part.css#font-face-0",
                    "family":"Contained",
                    "stylesheet":"dist/assets/part.css",
                    "sources":[{"kind":"external","url":"https://fonts.example.test/contained.woff2"}],
                    "origin":"syntax",
                    "location":{"file":"dist/assets/part.css","line":1,"column":1,"start":0,"end":10}
                }]
            }
        }))
        .expect("valid test source model");
        let execution = json!({
            "stylesheets":[{
                "kind":"link","status":"readable","initial":true,"media":"",
                "href":"/assets/combined.css","resolvedHref":"https://dui.local/assets/combined.css",
                "cssText":combined
            }]
        });
        apply_runtime_stylesheet_cascade(
            &mut model,
            &execution,
            project,
            &project.join("dist/index.html"),
            &Map::new(),
            1440.0,
            Some(920.0),
        );
        let face = &model
            .document_style
            .as_ref()
            .expect("document style")
            .font_faces[0];
        assert_eq!(
            face.screen_evidence
                .as_ref()
                .map(|evidence| &evidence.status),
            Some(&sm::FontFaceScreenApplicability::Applies),
            "exact container bytes represent the proven constituent"
        );
    }

    #[test]
    fn an_exact_font_rule_and_asset_in_executed_output_represents_the_face() {
        let directory = tempfile::tempdir().expect("tempdir");
        let project = directory.path();
        std::fs::create_dir_all(project.join("dist")).expect("dist");
        std::fs::create_dir_all(project.join("mirror")).expect("mirror");
        std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
        let font_bytes = b"wOF2fixture";
        std::fs::write(project.join("mirror/font.woff2"), font_bytes).expect("font");
        let font_sha = sha256_hex(font_bytes);
        let css = "@font-face{font-family:Transform;unicode-range:U+00-FF,U+100-1FF;src:url(font.woff2) format(\"woff2\")}.compiled_class{color:red}";
        std::fs::write(project.join("mirror/sheet.css"), css).expect("sheet");
        let mut model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,"extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
            "components":[{"id":"root","name":"root","location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},"root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}}],
            "documentStyle":{"fontFaces":[{
                "id":"owner#font-face-0","family":"Transform","unicodeRange":"U+00-FF, U+100-1FF",
                "stylesheet":"dist/assets/owner.css",
                "sources":[{"kind":"asset","path":"dist/assets/font.woff2","asset":"asset-test.woff2","sha256":font_sha,"bytes":11,"format":"woff2"}],
                "origin":"syntax","location":{"file":"dist/assets/owner.css","line":1,"column":1,"start":0,"end":10}
            }]}
        })).expect("valid test source model");
        let execution = json!({"stylesheets":[{
            "kind":"link","status":"readable","initial":true,"media":"",
            "href":"/sheet.css","resolvedHref":"https://dui.local/sheet.css",
            "file":project.join("mirror/sheet.css").to_string_lossy(),"cssText":css
        }]});
        apply_runtime_stylesheet_cascade(
            &mut model,
            &execution,
            project,
            &project.join("dist/index.html"),
            &Map::new(),
            1440.0,
            Some(920.0),
        );
        let face = &model
            .document_style
            .as_ref()
            .expect("document style")
            .font_faces[0];
        assert_eq!(
            face.screen_evidence
                .as_ref()
                .map(|evidence| &evidence.status),
            Some(&sm::FontFaceScreenApplicability::Applies)
        );
        // A static match cannot carry over to another public namespace merely
        // because the sheet and file happen to be present under the old path.
        let mut mounted = execution;
        mounted["input"] = json!({"root": project.join("mirror"), "baseUrl":"https://dui.local/", "assetPrefix":"/app/"});
        for (href, expected) in [
            (
                "https://dui.local/sheet.css",
                sm::FontFaceScreenApplicability::Unknown,
            ),
            (
                "https://dui.local/app/sheet.css",
                sm::FontFaceScreenApplicability::Applies,
            ),
        ] {
            mounted["stylesheets"][0]["resolvedHref"] = json!(href);
            annotate_screen_font_face_evidence(
                &mut model,
                &mounted,
                project,
                &project.join("dist/index.html"),
                1440.0,
                Some(920.0),
            );
            let faces = &model
                .document_style
                .as_ref()
                .expect("document style")
                .font_faces;
            assert_eq!(
                faces[0].screen_evidence.as_ref().map(|ev| &ev.status),
                Some(&expected)
            );
        }
    }
}
