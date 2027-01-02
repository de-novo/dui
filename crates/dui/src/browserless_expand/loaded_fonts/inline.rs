//! Use the page's initial, unmodified inline CSS and the same public directory as execution.
//! An edited sheet, a different base URL or another deployment needs its own proof.

use super::{is_known, sha256_hex};
use crate::browserless_expand::{
    font_rule::{declared_face, one_url},
    runtime_stylesheets::sheet_path,
    sheet_media::{FontSheetApplicability, font_sheet_applicability, preferred_color_scheme},
};
use dui_core::source_model::{FontFace, FontSource, SourceModel};
use serde_json::Value;

pub(super) fn sheets(execution: &Value) -> impl Iterator<Item = (usize, &Value, &str)> {
    execution
        .get("stylesheets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(position, sheet)| {
            if execution["input"].get("assetPrefix").is_some()
                || sheet["kind"] != "style"
                || sheet["source"] != "element-text"
                || sheet["status"] != "readable"
                || sheet["disabled"] != false
                || sheet["initial"] != true
                || sheet["runtimeModified"] != false
                || sheet["usesDocumentUrl"] != true
            {
                return None;
            }
            // The worker records the parser's byte range before any application script runs.
            // The live document can already differ from the file used to open the worker.
            let css = sheet["cssText"].as_str()?;
            let start = sheet["sourceStartByte"].as_u64()?;
            let end = sheet["sourceEndByte"].as_u64()?;
            (end.checked_sub(start)? == css.len() as u64
                && sheet["initialCssText"] == css
                && sheet["initialText"] == css
                && css
                    .as_bytes()
                    .windows(b"@font-face".len())
                    .any(|s| s.eq_ignore_ascii_case(b"@font-face")))
            .then_some((position, sheet, css))
        })
}

fn public_url(src: &str) -> Option<FontSource> {
    let (url, format) = one_url(src)?;
    Some(FontSource::External {
        url,
        format,
        tech: Vec::new(),
        asset: None,
        sha256: None,
        bytes: None,
        retrieved_url: None,
        license: None,
    })
}

pub(super) fn declared(
    model: &SourceModel,
    execution: &Value,
    width: u32,
    height: u32,
) -> Vec<FontFace> {
    let scheme = preferred_color_scheme(execution);
    let mut faces = Vec::new();
    for (position, sheet, css) in sheets(execution) {
        if font_sheet_applicability(sheet, f64::from(width), Some(f64::from(height)), scheme)
            != FontSheetApplicability::Applies
        {
            continue;
        }
        let digest = sha256_hex(css.as_bytes());
        if is_known(model, &digest) {
            continue;
        }
        let path = sheet_path(position, "style");
        let Ok(file) = dui_css::StylesheetFile::parse(&path, css.to_owned()) else {
            continue;
        };
        let rules = dui_css::fonts::scan_fonts(&file).faces;
        if rules.len() + faces.len() > 256 {
            return Vec::new();
        }
        let media = sheet["media"]
            .as_str()
            .filter(|m| !m.is_empty())
            .map(str::to_owned);
        for rule in rules {
            if let Some(mut face) = declared_face(
                &rule,
                css,
                &path,
                &path,
                &digest,
                media.as_ref(),
                public_url,
            ) {
                face.order = Some(faces.len() as u32);
                faces.push(face);
            }
        }
    }
    faces
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_live_rule_needs_the_same_text_range_and_owner() {
        let css = "@font-face{font-family:Å;src:url(/shop.woff2)}";
        let sheet = json!({"kind":"style","status":"readable","source":"element-text",
            "initial":true,"disabled":false,"usesDocumentUrl":true,"runtimeModified":false,
            "initialText":css,"initialCssText":css,"cssText":css,
            "sourceStartByte":27,"sourceEndByte":27+css.len()});
        let mut execution = json!({"stylesheets":[{"kind":"link"},sheet]});
        assert_eq!(
            sheets(&execution).next().map(|(i, _, text)| (i, text)),
            Some((1, css))
        );
        for (key, bad) in [
            ("kind", json!("link")),
            ("source", json!("cssom")),
            ("initial", json!(false)),
            ("runtimeModified", json!(true)),
            ("usesDocumentUrl", json!(false)),
            ("status", json!("failed")),
            ("disabled", json!(true)),
            ("initialText", json!("")),
            ("initialCssText", json!("")),
            ("sourceStartByte", json!(28)),
            ("sourceEndByte", json!(12)),
        ] {
            let old = std::mem::replace(&mut execution["stylesheets"][1][key], bad);
            assert!(sheets(&execution).next().is_none(), "{key}");
            execution["stylesheets"][1][key] = old;
        }
        execution["input"] = json!({"assetPrefix":"/mounted/"});
        assert!(sheets(&execution).next().is_none());
    }
}
