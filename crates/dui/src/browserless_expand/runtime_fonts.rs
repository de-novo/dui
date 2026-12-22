//! Runtime CSS Font Loading API evidence conversion (#1543).
//!
//! The worker records exact font bytes it parsed. This module turns only that evidence
//! into model faces. A face whose bytes, cache provenance or document-set membership is
//! not exact stays unmeasurable through `unknown` screen evidence; nothing is synthesized.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use dui_core::source_model as sm;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub type RuntimeFontBlobs = BTreeMap<String, Vec<u8>>;

const MAX_FONT_BYTES: usize = 4 * 1024 * 1024;
const MAX_TOTAL_BLOB_BYTES: usize = 12 * 1024 * 1024;
const MAX_FACES: usize = 96;
const MAX_REASON_BYTES: usize = 512;

fn bounded_string(value: &Value, max: usize) -> Option<String> {
    let value = value.as_str()?;
    (!value.is_empty() && value.len() <= max).then(|| value.to_owned())
}

fn insert_blob(
    blobs: &mut RuntimeFontBlobs,
    total: &mut usize,
    encoded: Option<&Value>,
    declared_sha: Option<&str>,
    declared_bytes: Option<u64>,
) {
    let Some(encoded) = encoded.and_then(Value::as_str) else {
        return;
    };
    if encoded.len() > 6 * 1024 * 1024 {
        return;
    }
    let Ok(bytes) = STANDARD.decode(encoded) else {
        return;
    };
    if bytes.is_empty() || bytes.len() > MAX_FONT_BYTES {
        return;
    }
    if declared_bytes.is_some_and(|declared| declared != bytes.len() as u64) {
        return;
    }
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    if declared_sha.is_some_and(|declared| declared != sha256) {
        return;
    }
    if let Some(existing) = blobs.get(&sha256) {
        if existing != &bytes {
            blobs.remove(&sha256);
        }
        return;
    }
    if total.saturating_add(bytes.len()) > MAX_TOTAL_BLOB_BYTES {
        return;
    }
    *total += bytes.len();
    blobs.insert(sha256, bytes);
}

/// Exact font byte payloads carried by one execution output, keyed by their verified hash.
/// Inputs without a matching declared hash/length are absent rather than trusted.
pub fn blobs(execution: &Value) -> RuntimeFontBlobs {
    let mut blobs = RuntimeFontBlobs::new();
    let mut total = 0usize;
    for face in execution
        .get("fontFaces")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        insert_blob(
            &mut blobs,
            &mut total,
            face.pointer("/source/bodyBase64"),
            face.pointer("/source/sha256").and_then(Value::as_str),
            face.pointer("/source/bytes").and_then(Value::as_u64),
        );
        insert_blob(
            &mut blobs,
            &mut total,
            face.pointer("/load/source/bodyBase64"),
            face.pointer("/load/source/sha256").and_then(Value::as_str),
            face.pointer("/load/source/bytes").and_then(Value::as_u64),
        );
    }
    blobs
}

use dui_core::source_model::font_type_of as magic_extension;

fn asset_source(
    sha256: &str,
    bytes: u64,
    format: Option<String>,
    blobs: &RuntimeFontBlobs,
) -> Option<sm::FontSource> {
    let data = blobs.get(sha256)?;
    if data.len() as u64 != bytes || bytes == 0 || bytes > MAX_FONT_BYTES as u64 {
        return None;
    }
    let extension = magic_extension(data)?;
    Some(sm::FontSource::Asset {
        path: format!("browserless-runtime-fontface/{sha256}.{extension}"),
        asset: format!("asset-{sha256}.{extension}"),
        sha256: sha256.to_owned(),
        bytes,
        format,
        tech: Vec::new(),
        license: None,
    })
}

fn one_font_record<'a>(
    records: &'a [sm::RemoteResource],
    url: &str,
) -> Option<&'a sm::RemoteResource> {
    let mut found = records
        .iter()
        .filter(|record| record.kind == sm::RemoteResourceKind::Font && record.url == url);
    let record = found.next()?;
    (found.next().is_none()
        && record.url.starts_with("https://")
        && record.final_url.starts_with("https://"))
    .then_some(record)
}

fn evidence_external_source(url: &str, format: Option<String>) -> Option<sm::FontSource> {
    url.starts_with("https://")
        .then_some(sm::FontSource::External {
            url: url.to_owned(),
            format,
            tech: Vec::new(),
            asset: None,
            sha256: None,
            bytes: None,
            retrieved_url: None,
            license: None,
        })
}

fn absolute_evidence_url(raw: &str, base: Option<&url::Url>) -> Option<String> {
    if let Ok(url) = url::Url::parse(raw) {
        let mut url = url;
        url.set_fragment(None);
        return Some(url.to_string());
    }
    let mut url = base?.join(raw).ok()?;
    url.set_fragment(None);
    Some(url.to_string())
}

fn selected_sources(
    face: &Value,
    blobs: &RuntimeFontBlobs,
    records: &[sm::RemoteResource],
    base: Option<&url::Url>,
) -> (Vec<sm::FontSource>, bool) {
    let loaded = face.pointer("/load/source").and_then(Value::as_object);
    if let Some(source) = loaded {
        let kind = source
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let format_hint = source
            .get("formatHint")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let sha256 = source.get("sha256").and_then(Value::as_str);
        let bytes = source.get("bytes").and_then(Value::as_u64);
        if kind == "remote-resource" {
            let Some(url) = source
                .get("resolvedUrl")
                .or_else(|| source.get("url"))
                .and_then(Value::as_str)
                .and_then(|raw| absolute_evidence_url(raw, base))
            else {
                return (vec![], false);
            };
            if let (Some(sha256), Some(bytes), Some(record)) =
                (sha256, bytes, one_font_record(records, &url))
            {
                let evidence_matches = record.sha256 == sha256
                    && record.bytes == bytes
                    && source
                        .get("finalUrl")
                        .and_then(Value::as_str)
                        .is_none_or(|final_url| final_url == record.final_url);
                if evidence_matches
                    && let Some(external) = super::remote_fonts::materialized_external_source(
                        record,
                        format_hint.as_deref(),
                    )
                {
                    return (vec![external], true);
                }
            }
            return (
                evidence_external_source(&url, format_hint)
                    .into_iter()
                    .collect(),
                false,
            );
        }
        if let (Some(sha256), Some(bytes)) = (sha256, bytes)
            && let Some(asset) = asset_source(sha256, bytes, format_hint, blobs)
        {
            return (vec![asset], true);
        }
        return (vec![], false);
    }

    // A binary face is parsed even when the application never calls load(). The bytes
    // remain exact evidence for the model even when the parse outcome makes it unknown.
    if face.pointer("/source/kind").and_then(Value::as_str) == Some("binary")
        && let (Some(sha256), Some(bytes)) = (
            face.pointer("/source/sha256").and_then(Value::as_str),
            face.pointer("/source/bytes").and_then(Value::as_u64),
        )
        && let Some(asset) = asset_source(sha256, bytes, None, blobs)
    {
        return (vec![asset], false);
    }

    let mut sources = Vec::new();
    for parsed in face
        .get("parsedSources")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(4)
    {
        if parsed.get("kind").and_then(Value::as_str) != Some("url") {
            continue;
        }
        let format = parsed
            .get("format")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let Some(url) = parsed
            .get("url")
            .and_then(Value::as_str)
            .and_then(|raw| absolute_evidence_url(raw, base))
            && let Some(external) = evidence_external_source(&url, format)
        {
            sources.push(external);
        }
    }
    (sources, false)
}

fn runtime_location(face: &Value, project: &Path, files: &[sm::SourceFile]) -> sm::Location {
    let fallback = || sm::Location {
        file: "browserless-dom.json".to_owned(),
        line: 1,
        column: 1,
        start: 0,
        end: 0,
    };
    let Some(original) = face
        .pointer("/provenance/original")
        .and_then(Value::as_object)
    else {
        return fallback();
    };
    let (Some(file), Some(line), Some(column)) = (
        original.get("file").and_then(Value::as_str),
        original.get("line").and_then(Value::as_u64),
        original.get("column").and_then(Value::as_u64),
    ) else {
        return fallback();
    };
    let candidate = super::node_conversion::relative_source_file(file, Some(project));
    if line == 0 || line > u32::MAX as u64 || column == 0 || column > u32::MAX as u64 {
        return fallback();
    }
    if !files.iter().any(|source| source.path == candidate) {
        return fallback();
    }
    sm::Location {
        file: candidate,
        line: line as u32,
        column: column as u32,
        start: 0,
        end: 0,
    }
}

fn reason_text(value: Option<&Value>) -> Option<String> {
    let value = value.and_then(Value::as_str)?;
    let mut text = value.chars().take(MAX_REASON_BYTES).collect::<String>();
    if value.len() > text.len() {
        text.push('…');
    }
    Some(text)
}

fn screen_evidence(face: &Value, exact_source: bool) -> sm::FontFaceScreenEvidence {
    let unknown = |reason: String| sm::FontFaceScreenEvidence {
        status: sm::FontFaceScreenApplicability::Unknown,
        media: None,
        owner_has_event_handler: None,
        reason: Some(reason),
    };
    if face.get("inFontSet") != Some(&Value::Bool(true)) {
        return sm::FontFaceScreenEvidence {
            status: sm::FontFaceScreenApplicability::DoesNotApply,
            media: None,
            owner_has_event_handler: None,
            reason: Some("the runtime face is not in the settled document font source".to_owned()),
        };
    }
    let status = face
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if status == "loaded" && exact_source {
        return sm::FontFaceScreenEvidence {
            status: sm::FontFaceScreenApplicability::Applies,
            media: None,
            owner_has_event_handler: None,
            reason: None,
        };
    }
    if status == "loaded" {
        return unknown(
            "the worker loaded the face, but its exact bytes or remote provenance are unavailable to the model".to_owned(),
        );
    }
    let detail = reason_text(face.pointer("/load/reason"))
        .map(|reason| format!(": {reason}"))
        .unwrap_or_default();
    match status {
        "error" => unknown(format!(
            "the runtime font load rejected with {}{}",
            face.pointer("/load/errorName")
                .and_then(Value::as_str)
                .unwrap_or("an error"),
            detail
        )),
        "loading" => unknown(format!(
            "the runtime font load did not complete during execution{detail}"
        )),
        "unloaded" => unknown(
            "the runtime font face was present but no load completed during execution".to_owned(),
        ),
        _ => unknown("the runtime font face status is missing or invalid".to_owned()),
    }
}

fn push_skip_diagnostic(model: &mut sm::SourceModel, id: &str, reason: &str) {
    if model.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "runtime-font-face-unmodelled" && diagnostic.message.contains(id)
    }) {
        return;
    }
    model.diagnostics.push(sm::Diagnostic {
        code: "runtime-font-face-unmodelled".to_owned(),
        message: format!("Runtime font face {id} was not modelled: {reason}"),
        location: None,
    });
}

/// Insert worker-recorded runtime Font Loading API faces into the expanded document style.
/// Evidence is untrusted input here: hashes, sizes, URLs, remote records and schema shape
/// are all rechecked before a face becomes measurable.
pub(super) fn bind(
    model: &mut sm::SourceModel,
    execution: &Value,
    records: &[sm::RemoteResource],
    project_root: &Path,
) {
    let Some(faces) = execution.get("fontFaces").and_then(Value::as_array) else {
        return;
    };
    if faces.is_empty() {
        return;
    }
    let blobs = blobs(execution);
    let base = execution
        .pointer("/input/baseUrl")
        .and_then(Value::as_str)
        .and_then(|base| url::Url::parse(base).ok());
    let mut inserted = Vec::new();
    let mut ids = BTreeSet::new();
    let files = model.files.clone();
    for (index, face) in faces.iter().take(MAX_FACES).enumerate() {
        let fallback_id = format!("browserless-runtime-fontface/evidence-{index:06}");
        let id = face
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| {
                id.len() <= 128
                    && id
                        .bytes()
                        .all(|byte| matches!(byte, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.'))
            })
            .unwrap_or(&fallback_id)
            .to_owned();
        if !ids.insert(id.clone())
            || model
                .document_style
                .as_ref()
                .is_some_and(|style| style.font_faces.iter().any(|existing| existing.id == id))
        {
            push_skip_diagnostic(model, &id, "the face id is duplicated");
            continue;
        }
        let Some(family) = face
            .get("family")
            .and_then(|value| bounded_string(value, 256))
        else {
            push_skip_diagnostic(model, &id, "the family evidence is missing or invalid");
            continue;
        };
        let (sources, exact_source) = selected_sources(face, &blobs, records, base.as_ref());
        if sources.is_empty() {
            push_skip_diagnostic(
                model,
                &id,
                "no exact asset or HTTPS URL source can represent the face",
            );
            continue;
        }
        let evidence = screen_evidence(face, exact_source);
        let setting = |name: &str| face.get(name).and_then(|value| bounded_string(value, 1024));
        inserted.push(sm::FontFace {
            id,
            order: None,
            settings: sm::FontFaceSettings {
                size_adjust: setting("sizeAdjust"),
                ascent_override: setting("ascentOverride"),
                descent_override: setting("descentOverride"),
                line_gap_override: setting("lineGapOverride"),
                feature_settings: setting("featureSettings"),
                variation_settings: setting("variationSettings"),
            },
            family,
            style: face
                .get("style")
                .and_then(|value| bounded_string(value, 128)),
            weight: face
                .get("weight")
                .and_then(|value| bounded_string(value, 128)),
            stretch: face
                .get("stretch")
                .or_else(|| face.get("width"))
                .and_then(|value| bounded_string(value, 128)),
            display: face
                .get("display")
                .and_then(|value| bounded_string(value, 64)),
            unicode_range: face
                .get("unicodeRange")
                .and_then(|value| bounded_string(value, 1024)),
            stylesheet: None,
            stylesheet_sha256: None,
            screen_evidence: Some(evidence),
            sources,
            origin: sm::Origin::Syntax,
            location: runtime_location(face, project_root, &files),
        });
    }
    if faces.len() > MAX_FACES {
        model.diagnostics.push(sm::Diagnostic {
            code: "runtime-font-face-evidence-truncated".to_owned(),
            message: format!(
                "Only the first {MAX_FACES} of {} runtime font faces were modelled under the evidence bound",
                faces.len()
            ),
            location: None,
        });
    }
    if inserted.is_empty() {
        return;
    }
    let document = model.document_style.get_or_insert_with(Default::default);
    document.font_faces.extend(inserted);
    document
        .font_faces
        .sort_by(|left, right| left.id.cmp(&right.id));
    document
        .font_faces
        .dedup_by(|left, right| left.id == right.id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn blobs_verify_hashes_and_reject_conflicting_length() {
        let bytes = b"abc";
        let sha = format!("{:x}", Sha256::digest(bytes));
        let execution = json!({"fontFaces":[{
            "source":{"kind":"binary","sha256":sha,"bytes":3,"bodyBase64":"YWJj"},
            "load":{"source":{"kind":"binary","sha256":sha,"bytes":4,"bodyBase64":"YWJj"}}
        }]});
        let blobs = blobs(&execution);
        assert_eq!(blobs.values().collect::<Vec<_>>(), vec![&bytes.to_vec()]);
    }

    #[test]
    fn magic_extensions_match_archive_names() {
        assert_eq!(magic_extension(&[0, 1, 0, 0, 0]), Some("ttf"));
        assert_eq!(magic_extension(b"OTTOxxxx"), Some("otf"));
        assert_eq!(magic_extension(b"wOFFxxxx"), Some("woff"));
        assert_eq!(magic_extension(b"wOF2xxxx"), Some("woff2"));
        assert_eq!(magic_extension(b"xxxx"), None);
    }
}
