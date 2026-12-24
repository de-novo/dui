//! Bind remote font rules to the selected execution, including maps made offline.
//! A preloaded response alone is never evidence that its owner applies here.
use super::{
    font_faces::font_family_norm,
    hashing::sha256_hex,
    sheet_media::{FontSheetApplicability, font_sheet_applicability},
};
use dui_built_css::remote;
use dui_core::source_model::{self as sm, RemoteResource, RemoteResourceKind};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use url::Url;

fn one<'a>(
    records: &'a [RemoteResource],
    kind: RemoteResourceKind,
    url: &str,
) -> Option<&'a RemoteResource> {
    let mut found = records.iter().filter(|r| r.kind == kind && r.url == url);
    let r = found.next()?;
    (found.next().is_none() && r.url.starts_with("https://") && r.final_url.starts_with("https://"))
        .then_some(r)
}

// Only a leading, unconditional import can establish ownership. A suffix such
// as supports(), layer() or a media list requires separate application proof.
fn leading_imports(css: &str) -> Vec<String> {
    if !css.contains("@import") {
        return vec![];
    }
    let Ok(parsed) = dui_css::StylesheetFile::parse("owner.css", css.to_owned()) else {
        return vec![];
    };
    let mut result = vec![];
    let mut cursor = 0;
    for import in dui_css::fonts::scan_fonts(&parsed).imports {
        let start = import.location.start as usize;
        let end = import.location.end as usize;
        let Some(mut gap) = css.get(cursor..start) else {
            break;
        };
        while let Some(rest) = gap
            .trim_start()
            .strip_prefix("/*")
            .and_then(|s| s.split_once("*/"))
            .map(|p| p.1)
        {
            gap = rest;
        }
        if !gap.trim().is_empty() {
            break;
        }
        let Some(arg) = css
            .get(start..end)
            .and_then(|s| s.strip_prefix("@import"))
            .and_then(|s| s.strip_suffix(';'))
            .map(str::trim)
        else {
            break;
        };
        let raw = arg
            .strip_prefix("url(")
            .and_then(|s| s.strip_suffix(')'))
            .map(str::trim)
            .unwrap_or(arg);
        if raw == format!("'{}'", import.url)
            || raw == format!("\"{}\"", import.url)
            || (raw == import.url && raw != arg)
        {
            result.push(import.url);
        }
        cursor = end;
    }
    result
}

/// Shared proof policy for a materialized remote font response. A caller supplies the
/// source's declared format hint; the response must be public, origin-independent,
/// bounded, typed as a supported font container, and consistent with that hint.
pub(super) fn materialized_external_source(
    font: &RemoteResource,
    format: Option<&str>,
) -> Option<sm::FontSource> {
    if font.access_control_allow_origin.as_deref() != Some("*")
        || font.bytes == 0
        || font.bytes > remote::MAX_FONT_BYTES
    {
        return None;
    }
    let (ext, hint) = crate::remote_resources::font_container(font)?;
    if format.is_some_and(|value| !value.eq_ignore_ascii_case(hint)) {
        return None;
    }
    Some(sm::FontSource::External {
        url: font.url.clone(),
        format: format.map(str::to_owned),
        tech: Vec::new(),
        asset: Some(format!("asset-{}.{ext}", font.sha256)),
        sha256: Some(font.sha256.clone()),
        bytes: Some(font.bytes),
        retrieved_url: Some(font.final_url.clone()),
        license: None,
    })
}

fn source(src: &str, base: &Url, records: &[RemoteResource]) -> Option<sm::FontSource> {
    let entries = dui_css::fonts::parse_font_src(src);
    let [
        dui_css::fonts::FontSrc {
            url: Some(raw),
            format,
            local: None,
            tech,
        },
    ] = entries.as_slice()
    else {
        return None;
    };
    if !tech.is_empty() {
        return None;
    }
    // Reject extra functions and unsupported hints instead of dropping them.
    let (token, rest) = src.trim().strip_prefix("url(")?.split_once(')')?;
    let matches_token = |token: &str, expected: &str| {
        token == expected || token == format!("'{expected}'") || token == format!("\"{expected}\"")
    };
    if !matches_token(token.trim(), raw)
        || match format.as_deref() {
            None => !rest.trim().is_empty(),
            Some(hint) => !rest
                .trim()
                .strip_prefix("format(")
                .and_then(|s| s.strip_suffix(')'))
                .is_some_and(|arg| matches_token(arg.trim(), hint)),
        }
    {
        return None;
    }
    let url = base.join(raw).ok()?;
    let font = one(records, RemoteResourceKind::Font, url.as_str())?;
    materialized_external_source(font, format.as_deref())
}

/// The descriptors of a rule that the model can state exactly; none for any other rule.
fn exact_descriptors<'a>(
    rule: &'a dui_css::fonts::FontFaceRule,
    body: &str,
) -> Option<&'a BTreeMap<String, String>> {
    let text = body.get(rule.location.start as usize..rule.location.end as usize)?;
    let (name, _) = text.split_once('{')?;
    let known = rule.descriptors.keys().all(|key| {
        matches!(
            key.as_str(),
            "font-family"
                | "src"
                | "font-weight"
                | "font-style"
                | "font-stretch"
                | "font-display"
                | "unicode-range"
                | "size-adjust"
                | "ascent-override"
                | "descent-override"
                | "line-gap-override"
                | "font-feature-settings"
                | "font-variation-settings"
        )
    });
    (known && name.trim().eq_ignore_ascii_case("@font-face")).then_some(&rule.descriptors)
}

/// The face a rule declares, or none when its family or its one source is not proven.
fn font_face(
    rule: &dui_css::fonts::FontFaceRule,
    body: &str,
    sheet: &RemoteResource,
    path: &str,
    media: Option<&String>,
    records: &[RemoteResource],
) -> Option<sm::FontFace> {
    let d = exact_descriptors(rule, body)?;
    let base = Url::parse(&sheet.final_url).ok()?;
    let family = font_family_norm(d.get("font-family")?);
    if family.is_empty() {
        return None;
    }
    let source = source(d.get("src")?, &base, records)?;
    Some(sm::FontFace {
        id: format!("{path}#font-face-{:010}", rule.start),
        order: None,
        settings: sm::FontFaceSettings::from_descriptors(|name| d.get(name).cloned()),
        family,
        style: d.get("font-style").cloned(),
        weight: d.get("font-weight").cloned(),
        stretch: d.get("font-stretch").cloned(),
        display: d.get("font-display").cloned(),
        unicode_range: d.get("unicode-range").cloned(),
        stylesheet: Some(sheet.url.clone()),
        stylesheet_sha256: Some(sheet.sha256.clone()),
        screen_evidence: Some(sm::FontFaceScreenEvidence {
            status: sm::FontFaceScreenApplicability::Applies,
            media: media.cloned(),
            owner_has_event_handler: None,
            reason: None,
        }),
        sources: vec![source],
        origin: sm::Origin::Syntax,
        location: rule.location.clone(),
    })
}

/// Whether `existing` already states `face`, from this rule or from the same one elsewhere.
fn states_same_face(existing: &sm::FontFace, face: &sm::FontFace) -> bool {
    existing.id == face.id
        || (existing.stylesheet == face.stylesheet
            && existing.stylesheet_sha256 == face.stylesheet_sha256
            && existing.family == face.family
            && existing.style == face.style
            && existing.weight == face.weight
            && existing.stretch == face.stretch
            && existing.unicode_range == face.unicode_range
            && existing.display == face.display
            && existing
                .screen_evidence
                .as_ref()
                .is_some_and(|e| e.status == sm::FontFaceScreenApplicability::Applies)
            && existing.sources == face.sources)
}

fn append(
    model: &mut sm::SourceModel,
    records: &[RemoteResource],
    url: &str,
    body: &str,
    media: Option<String>,
) {
    let Some(sheet) = one(records, RemoteResourceKind::Stylesheet, url) else {
        return;
    };
    if sheet.bytes != body.len() as u64
        || sheet.sha256 != sha256_hex(body.as_bytes())
        || sheet
            .content_type
            .as_deref()
            .map(remote::mime_essence)
            .as_deref()
            != Some("text/css")
    {
        return;
    }
    // Identical CSS served from different locations can resolve relative URLs differently.
    let owner = sha256_hex(url.as_bytes());
    let path = format!("browserless-runtime-stylesheet/remote-{owner}.css");
    let Ok(file) = dui_css::StylesheetFile::parse(&path, body.to_owned()) else {
        return;
    };
    let index = match model.files.binary_search_by(|f| f.path.cmp(&path)) {
        Ok(i) if model.files[i].sha256 == sheet.sha256 => None,
        Ok(_) => return,
        Err(i) => Some(i),
    };
    let rules = dui_css::fonts::scan_fonts(&file).faces;
    if rules.len() > 256 {
        return;
    }
    let mut added = false;
    for face in rules
        .iter()
        .filter_map(|rule| font_face(rule, body, sheet, &path, media.as_ref(), records))
    {
        let faces = &mut model
            .document_style
            .get_or_insert_with(Default::default)
            .font_faces;
        if !faces
            .iter()
            .any(|existing| states_same_face(existing, &face))
        {
            faces.push(face);
            added = true;
        }
    }
    if !added {
        return;
    }
    if let Some(i) = index {
        model.files.insert(
            i,
            sm::SourceFile {
                path,
                language: sm::Language::Css,
                sha256: sheet.sha256.clone(),
                imports: vec![],
            },
        );
    }
    if let Some(doc) = &mut model.document_style {
        doc.font_faces.sort_by(|a, b| a.id.cmp(&b.id));
    }
}

pub(super) fn bind(
    model: &mut sm::SourceModel,
    execution: &Value,
    remote: &Map<String, Value>,
    records: &[RemoteResource],
    width: f64,
    height: f64,
) {
    if !records.iter().any(|r| r.kind == RemoteResourceKind::Font) {
        return;
    }
    let mut seen = BTreeSet::new();
    for owner in execution["stylesheets"].as_array().into_iter().flatten() {
        if owner["runtimeModified"] == true
            || font_sheet_applicability(owner, width, Some(height), None)
                != FontSheetApplicability::Applies
        {
            continue;
        }
        let Some(css) = owner["cssText"].as_str() else {
            continue;
        };
        let media = owner["media"].as_str().map(str::to_owned);
        if owner["source"] == "remote-resource"
            && let Some(url) = owner["resolvedHref"].as_str()
            && seen.insert(url.to_owned())
        {
            append(model, records, url, css, media.clone());
        }
        for url in leading_imports(css) {
            let Some(response) = remote.get(&url) else {
                continue;
            };
            if response["status"] == "fetched"
                && let Some(body) = response["body"].as_str()
                && seen.insert(url.clone())
            {
                append(model, records, &url, body, media.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const SHEET: &str = "https://style.invalid/demo.css";
    const CSS: &str =
        "@font-face {font-family:'Fixture'; font-weight:400; src:url(a.ttf) format('truetype');}";

    fn records() -> Vec<RemoteResource> {
        [
            (
                SHEET,
                "https://static.invalid/css/demo.css",
                RemoteResourceKind::Stylesheet,
                "text/css",
                CSS.as_bytes(),
            ),
            (
                "https://static.invalid/css/a.ttf",
                "https://fonts.invalid/a.ttf",
                RemoteResourceKind::Font,
                "font/ttf",
                b"\0\x01\0\0test",
            ),
        ]
        .into_iter()
        .map(|(url, final_url, kind, mime, bytes)| {
            let sha256 = sha256_hex(bytes);
            RemoteResource {
                url: url.into(),
                final_url: final_url.into(),
                kind,
                content_type: Some(mime.into()),
                access_control_allow_origin: Some("*".into()),
                request_origin: None,
                asset: format!("remote-{sha256}"),
                sha256,
                bytes: bytes.len() as u64,
                fetched_at: "2026-01-01T00:00:00Z".into(),
            }
        })
        .collect()
    }

    fn run(owner: Value, records: &[RemoteResource]) -> sm::SourceModel {
        let mut model: sm::SourceModel = serde_json::from_value(json!({"schemaVersion":1,
            "extractor":{"name":"test","version":"0"},"files":[],"screens":[],"components":[]}))
        .expect("fixture");
        let execution = json!({"stylesheets":[owner,owner]});
        let responses =
            Map::from_iter([(SHEET.to_owned(), json!({"status":"fetched","body":CSS}))]);
        bind(&mut model, &execution, &responses, records, 390., 844.);
        sm::validate(&model).expect("model still valid");
        model
    }

    fn direct() -> Value {
        json!({"source":"remote-resource","kind":"link","resolvedHref":SHEET,"status":"readable","cssText":CSS})
    }

    #[test]
    fn exact_active_link_and_leading_import_resolve_relative_to_final_sheet_url() {
        for owner in [
            direct(),
            json!({"status":"readable","cssText":format!("/* header */ @import url(\"{SHEET}\"); body{{margin:0}}")}),
        ] {
            let records = records();
            let model = run(owner, &records);
            assert_eq!(model.files.len(), 1);
            let faces = model.document_style.expect("document").font_faces;
            assert_eq!(faces.len(), 1);
            assert_eq!(faces[0].family, "Fixture");
            assert_eq!(
                faces[0].stylesheet_sha256.as_ref(),
                Some(&records[0].sha256)
            );
            assert_eq!(faces[0].location.file, model.files[0].path);
            let sm::FontSource::External {
                asset,
                retrieved_url,
                ..
            } = &faces[0].sources[0]
            else {
                panic!("remote")
            };
            assert_eq!(
                asset.as_ref(),
                Some(&format!("asset-{}.ttf", records[1].sha256))
            );
            assert_eq!(retrieved_url.as_ref(), Some(&records[1].final_url));
        }
    }

    #[test]
    fn cached_responses_cannot_activate_ineligible_owners() {
        for (name, value) in [
            ("disabled", json!(true)),
            ("runtimeModified", json!(true)),
            ("status", json!("failed")),
            ("media", json!("print")),
            ("media", json!("(min-width: 900px)")),
            ("source", json!("declared-resource")),
            ("cssText", json!(format!("{CSS} "))),
        ] {
            let mut owner = direct();
            owner[name] = value;
            assert!(run(owner, &records()).document_style.is_none(), "{name}");
        }
        for css in [
            format!("@import '{SHEET}' print;"),
            format!("p{{}}@import url({SHEET});"),
            format!("@import url({SHEET}) supports(display:flex);"),
            format!("/* @import url({SHEET}); */"),
        ] {
            assert!(
                run(json!({"status":"readable","cssText":css}), &records())
                    .document_style
                    .is_none()
            );
        }
    }

    #[test]
    fn missing_ambiguous_disallowed_or_mismatched_fonts_stay_unbound() {
        let mut data = records();
        assert!(run(direct(), &data[..1]).document_style.is_none());
        data.push(data[1].clone());
        assert!(run(direct(), &data).document_style.is_none());
        data.pop();
        data[1].access_control_allow_origin = None;
        assert!(run(direct(), &data).document_style.is_none());
        data[1].access_control_allow_origin = Some("*".into());
        data[1].content_type = Some("font/woff".into());
        assert!(run(direct(), &data).document_style.is_none());
    }
}
