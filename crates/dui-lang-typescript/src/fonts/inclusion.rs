//! Proof that a document sheet repeats a font face of another sheet exactly.

use super::document::DocumentResources;
use super::sheet::unquote_css;
use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Eq, PartialEq)]
struct FontFaceProof {
    pub(super) family: String,
    pub(super) style: String,
    pub(super) weight: String,
    stretch: String,
    display: String,
    unicode_range: String,
    asset_hashes: BTreeSet<String>,
}

fn proof_value(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

fn proof_range(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<String>()
        .to_ascii_lowercase()
}

fn proof_family(value: &str) -> String {
    unquote_css(value)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn scanned_face_proof(
    project: &Path,
    sheet_path: &str,
    rule: &dui_css::fonts::FontFaceRule,
) -> Option<FontFaceProof> {
    let descriptors = &rule.descriptors;
    let src = descriptors.get("src")?;
    let parent = project.join(sheet_path).parent()?.to_path_buf();
    let entries = dui_css::fonts::parse_font_src(src);
    if entries.is_empty() {
        return None;
    }
    let mut asset_hashes = BTreeSet::new();
    for entry in entries {
        let url = entry.url?;
        if url.starts_with("data:")
            || url.starts_with("http:")
            || url.starts_with("https:")
            || url.starts_with("//")
        {
            return None;
        }
        let path_text = url.split(['?', '#']).next().unwrap_or_default();
        let bytes = fs::read(parent.join(path_text)).ok()?;
        asset_hashes.insert(format!("{:x}", Sha256::digest(&bytes)));
    }
    if asset_hashes.is_empty() {
        return None;
    }
    Some(FontFaceProof {
        family: proof_family(descriptors.get("font-family")?),
        style: proof_value(
            descriptors
                .get("font-style")
                .map_or("normal", String::as_str),
        ),
        weight: proof_value(
            descriptors
                .get("font-weight")
                .map_or("normal", String::as_str),
        ),
        stretch: proof_value(
            descriptors
                .get("font-stretch")
                .map_or("normal", String::as_str),
        ),
        display: proof_value(
            descriptors
                .get("font-display")
                .map_or("auto", String::as_str),
        ),
        unicode_range: proof_value(
            descriptors
                .get("unicode-range")
                .map_or("u+0-10ffff", String::as_str),
        ),
        asset_hashes,
    })
}

fn model_face_proof(face: &m::FontFace) -> Option<FontFaceProof> {
    let asset_hashes: BTreeSet<String> = face
        .sources
        .iter()
        .filter_map(|source| match source {
            m::FontSource::Asset { sha256, .. } => Some(sha256.clone()),
            _ => None,
        })
        .collect();
    if asset_hashes.is_empty() || face.sources.len() != asset_hashes.len() {
        return None;
    }
    Some(FontFaceProof {
        family: proof_family(&face.family),
        style: proof_value(face.style.as_deref().unwrap_or("normal")),
        weight: proof_value(face.weight.as_deref().unwrap_or("normal")),
        stretch: proof_value(face.stretch.as_deref().unwrap_or("normal")),
        display: proof_value(face.display.as_deref().unwrap_or("auto")),
        unicode_range: proof_range(face.unicode_range.as_deref().unwrap_or("u+0-10ffff")),
        asset_hashes,
    })
}

/// Compiler-output font-face inclusion proof. A face is represented by another document-linked
/// sheet only when every modeled descriptor and every local font asset hash is exactly reproduced
/// there. Formatting, class serialization and artifact layout may differ; identity, similarity,
/// directory names and file names never participate.
pub(crate) fn apply_included_font_face_evidence(
    project: &Path,
    resources: &DocumentResources,
    faces: &mut [m::FontFace],
) {
    let mut sheets = Vec::new();
    for (path, evidence) in &resources.stylesheet_evidence {
        let Ok(src) = fs::read_to_string(project.join(path)) else {
            continue;
        };
        let Ok(parsed) = dui_css::StylesheetFile::parse(path.clone(), src) else {
            continue;
        };
        let proofs = dui_css::fonts::scan_fonts(&parsed)
            .faces
            .iter()
            .filter_map(|rule| scanned_face_proof(project, path, rule))
            .collect::<Vec<_>>();
        if !proofs.is_empty() {
            sheets.push((evidence.clone(), proofs));
        }
    }
    for face in faces {
        if face
            .screen_evidence
            .as_ref()
            .is_some_and(|evidence| evidence.status == m::FontFaceScreenApplicability::Applies)
        {
            continue;
        }
        let Some(proof) = model_face_proof(face) else {
            continue;
        };
        let matches: Vec<m::FontFaceScreenEvidence> = sheets
            .iter()
            .filter(|(_, proofs)| proofs.contains(&proof))
            .map(|(evidence, _)| evidence.clone())
            .collect();
        if matches.is_empty() {
            continue;
        }
        if matches.iter().all(|evidence| *evidence == matches[0]) {
            face.screen_evidence = Some(matches[0].clone());
        } else {
            face.screen_evidence = Some(m::FontFaceScreenEvidence {
                status: m::FontFaceScreenApplicability::Unknown,
                media: None,
                owner_has_event_handler: None,
                reason: Some(
                    "matching font-face rules appear in sheets with conflicting screen applicability evidence"
                        .to_owned(),
                ),
            });
        }
    }
}
