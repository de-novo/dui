//! Owns the cascade built from the stylesheets an executed document really used.

use super::{
    evidence_values::{numeric_u32, project_relative_evidence_path},
    font_faces::annotate_screen_font_face_evidence,
    hashing::sha256_hex,
};
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::{Map, Value};
use std::{collections::BTreeSet, path::Path, sync::Mutex};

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

/// One sheet of the settled document, as the probe reported it.
struct RuntimeSheet<'a> {
    position: u32,
    report: &'a Value,
    kind: &'a str,
    media: &'a str,
    /// Its rules, when the document could read them.
    css: Option<&'a str>,
    readable: bool,
    path: String,
}

impl<'a> RuntimeSheet<'a> {
    /// None for a sheet without effect: a disabled one, or one whose load failed.
    fn new(position: usize, report: &'a Value) -> Option<Self> {
        let text = |field: &str| report.get(field).and_then(Value::as_str);
        let flag = |field: &str| report.get(field).and_then(Value::as_bool);
        let status = text("status");
        if flag("disabled") == Some(true) || status == Some("failed") {
            return None;
        }
        let kind = text("kind").unwrap_or("stylesheet");
        let unchanged_style = kind == "style"
            && flag("initial") == Some(true)
            && flag("runtimeModified") != Some(true);
        let initial_css = text("initialText").filter(|_| unchanged_style);
        Some(Self {
            position: position as u32,
            report,
            kind,
            media: text("media").unwrap_or_default(),
            css: initial_css.or_else(|| text("cssText")),
            readable: status == Some("readable"),
            path: format!("browserless-runtime-stylesheet/{position:04}-{kind}.css"),
        })
    }

    fn text(&self, field: &str) -> Option<&'a str> {
        self.report.get(field).and_then(Value::as_str)
    }

    fn href(&self) -> Option<String> {
        self.text("resolvedHref")
            .or_else(|| self.text("href"))
            .filter(|href| !href.is_empty())
            .map(str::to_owned)
    }

    fn unknown(&self, reason: String, load_pending: bool) -> sm::BuiltCssUnknownSheet {
        sm::BuiltCssUnknownSheet {
            position: self.position,
            href: self.href(),
            reason,
            when: unknown_sheet_media_bound(self.media, load_pending),
        }
    }

    /// The sheet as an unknown one, when some of its rules could not be read.
    fn gap(
        &self,
        execution: &Value,
        remote: &Map<String, Value>,
    ) -> Option<sm::BuiltCssUnknownSheet> {
        const UNREAD: &str = "the sheet's rules could not be read";
        if !self.readable {
            let reason = self.text("reason").unwrap_or(UNREAD).to_owned();
            return Some(self.unknown(reason, self.has_pending_load()));
        }
        if let Some(reason) = self.text("unsupportedReason") {
            return Some(self.unknown(reason.to_owned(), true));
        }
        let Some(css) = self.css else {
            return Some(self.unknown(UNREAD.to_owned(), false));
        };
        // Relative URLs in a sheet resolve against the sheet's own URL (its final URL after
        // redirects for a remote sheet), and against the document for a `<style>` element.
        let sheet_url = self
            .report
            .get("finalUrl")
            .or_else(|| self.report.get("resolvedHref"))
            .or_else(|| execution.get("settledUrl"))
            .and_then(Value::as_str)
            .and_then(|text| url::Url::parse(text).ok());
        runtime_sheet_import_gap(sheet_url.as_ref(), &self.path, css, remote, 0)
            .map(|gap| self.unknown(gap, true))
    }

    fn has_pending_load(&self) -> bool {
        self.kind == "link" || self.text("unsupportedReason").is_some()
    }
}

fn unreadable_document(reason: &str) -> sm::BuiltCssCascade {
    let mut table = empty_runtime_cascade();
    table.unknown_sheets.push(sm::BuiltCssUnknownSheet {
        position: 0,
        href: None,
        reason: reason.to_owned(),
        when: Vec::new(),
    });
    table
}

/// The rules of a document's stylesheets, and what the parser dropped.
pub(super) type ReadCascade = (sm::BuiltCssCascade, Vec<sm::Diagnostic>);

/// The stylesheets that an open document had last, read. Most changes leave them as they are.
#[derive(Default)]
pub(super) struct KnownStylesheets(Mutex<Option<(Value, ReadCascade)>>);

impl KnownStylesheets {
    /// [`runtime_stylesheet_cascade`], for executions with one and the same `remote`.
    pub(super) fn read(
        &self,
        execution: &Value,
        remote: &Map<String, Value>,
    ) -> Option<ReadCascade> {
        let mut known = self.0.lock().ok()?;
        if let Some((stylesheets, cascade)) = &*known
            && *stylesheets == execution["stylesheets"]
        {
            return Some(cascade.clone());
        }
        let cascade = runtime_stylesheet_cascade(execution, remote)?;
        // A sheet that could not be read may be explained by more than the sheets.
        *known = cascade
            .0
            .unknown_sheets
            .is_empty()
            .then(|| (execution["stylesheets"].clone(), cascade.clone()));
        Some(cascade)
    }
}

/// Build the author cascade observed by the settled execution. The probe output is the
/// ordering evidence: document owner nodes first, then adopted sheets. Every sheet is
/// parsed through the same concatenated built-CSS path instead of being simulated.
/// `remote` is the remote stylesheet input the shell gave the executor.
pub(super) fn runtime_stylesheet_cascade(
    execution: &Value,
    remote: &Map<String, Value>,
) -> Option<ReadCascade> {
    let sheets: Vec<_> = execution
        .get("stylesheets")?
        .as_array()?
        .iter()
        .enumerate()
        .filter_map(|(position, report)| RuntimeSheet::new(position, report))
        .collect();
    let mut unknown_sheets: Vec<_> = sheets
        .iter()
        .filter_map(|sheet| sheet.gap(execution, remote))
        .collect();
    let read: Vec<_> = sheets
        .iter()
        .filter(|sheet| sheet.readable)
        .filter_map(|sheet| Some((sheet, runtime_sheet_css(sheet.css?, sheet.media))))
        .collect();
    let (mut table, drops) = if read.is_empty() {
        (empty_runtime_cascade(), Vec::new())
    } else {
        match read_together(&read) {
            Ok((table, drops, spanned)) => {
                unknown_sheets.extend(spanned);
                (table, drops)
            }
            Err(reason) => return Some((unreadable_document(reason), Vec::new())),
        }
    };
    unknown_sheets.sort_by_key(|sheet| sheet.position);
    unknown_sheets.dedup_by_key(|sheet| sheet.position);
    table.unknown_sheets = unknown_sheets;
    Some((table, drops))
}

type ReadTogether = (
    sm::BuiltCssCascade,
    Vec<sm::Diagnostic>,
    Vec<sm::BuiltCssUnknownSheet>,
);

/// Parses the sheets as one source, and names those the parse did not read as a browser does.
fn read_together(read: &[(&RuntimeSheet<'_>, String)]) -> Result<ReadTogether, &'static str> {
    let sources: Vec<_> = read
        .iter()
        .enumerate()
        .map(|(index, (sheet, css))| dui_css::StylesheetSource {
            path: &sheet.path,
            src: css,
            order_tied: false,
            order_group: index as u32,
        })
        .collect();
    let combined = dui_css::combine_sources(&sources)
        .map_err(|_| "the document's runtime stylesheets could not be combined")?;
    let file = dui_css::StylesheetFile::parse("<dui-runtime-css>.css", combined.src)
        .map_err(|_| "the document's runtime stylesheets could not be parsed")?;
    // Recoverable syntax errors are handled per rule by the same parser the map path
    // uses for build CSS; they do not make the whole document unreadable.
    // A browser parses every sheet on its own. A top-level node that runs across a sheet
    // boundary in the concatenated parse means the rules after it were not read the way
    // the browser reads them, so every sheet it spans is unknown.
    let spanned = sheets_spanned_by_parse_errors(&file, &combined.segments)
        .into_iter()
        .filter_map(|index| read.get(index))
        .map(|(sheet, _)| {
            sheet.unknown(
                "css-parse: a syntax error, unclosed block or unterminated comment runs across this sheet's boundary, so its rules were not read as a browser reads them".to_owned(),
                false,
            )
        })
        .collect();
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
    Ok((table, parsed.drops, spanned))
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

fn sheet_kind(sheet: &Value) -> &str {
    sheet
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("stylesheet")
}

/// States that the styles of the screens lack a stylesheet, once for each reason.
fn record_unreadable_initial(
    model: &mut SourceModel,
    screens: &[String],
    sheet: &Value,
    observed: sm::StyleEvidenceKind,
    href: Option<&str>,
) {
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
        .or_else(|| sheet.get("ownerXpath").and_then(Value::as_str))
        .unwrap_or_else(|| sheet_kind(sheet));
    let document = model.document_style.get_or_insert_with(Default::default);
    for screen in screens {
        document.record_style_evidence(
            screen,
            Some(observed),
            Some(sm::UnreadableStylesheet {
                href: href.to_owned(),
                reason: reason.clone(),
            }),
        );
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
        let kind = sheet_kind(sheet);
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
        if sheet.get("status").and_then(Value::as_str) == Some("unreadable") {
            record_unreadable_initial(model, &screens, sheet, observed, href.as_deref());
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
    cascade: Option<ReadCascade>,
    viewport_width: f64,
    viewport_height: Option<f64>,
) {
    let Some((table, parse_drops)) = cascade else {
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
mod tests;
