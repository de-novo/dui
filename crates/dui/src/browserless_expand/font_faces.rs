//! Owns matching mapped font faces to the font rules and files an execution used.

use super::{
    asset_prefix::valid_asset_prefix,
    evidence_values::{numeric_u32, project_relative_evidence_path},
    hashing::{file_sha256, sha256_hex},
    runtime_stylesheets::sheet_path,
    sheet_media::{FontSheetApplicability, font_sheet_applicability, preferred_color_scheme},
};
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

fn stylesheet_identity_candidates(sheet: &Value, project_root: &Path) -> BTreeSet<String> {
    let canonical_project_root = project_root
        .canonicalize()
        .unwrap_or_else(|_| project_root.to_path_buf());
    let mut out = BTreeSet::new();
    for key in ["finalUrl", "resolvedHref", "href"] {
        if let Some(value) = sheet.get(key).and_then(Value::as_str)
            && !value.is_empty()
        {
            out.insert(value.to_owned());
        }
    }
    if let Some(file) = sheet.get("file").and_then(Value::as_str)
        && !file.is_empty()
    {
        out.insert(file.to_owned());
        let path = Path::new(file);
        if let Ok(relative) = path.strip_prefix(&canonical_project_root) {
            out.insert(relative.to_string_lossy().replace('\\', "/"));
        } else if let Ok(relative) = path.strip_prefix(project_root) {
            out.insert(relative.to_string_lossy().replace('\\', "/"));
        } else if path.is_relative() {
            out.insert(path.to_string_lossy().replace('\\', "/"));
        }
    }
    out
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ExecutedFontFaceProof {
    family: String,
    style: String,
    weight: String,
    stretch: String,
    display: String,
    unicode_range: String,
    asset_hashes: Vec<String>,
}

fn font_value_norm(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

fn font_range_norm(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<String>()
        .to_ascii_lowercase()
}

pub(super) fn font_family_norm(value: &str) -> String {
    let trimmed = value.trim();
    let unquoted = if trimmed.len() >= 2
        && matches!(trimmed.as_bytes()[0], b'"' | b'\'')
        && trimmed.as_bytes()[trimmed.len() - 1] == trimmed.as_bytes()[0]
    {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    unquoted.split_whitespace().collect::<Vec<_>>().join(" ")
}

// Inline declarations share the document path, but not necessarily its
// applicability. Bind only the unchanged, unique byte range of the actual
// embedded sheet. A different style tag must never lend its media evidence.
struct InlineFontDocument {
    file: String,
    text: String,
    root: PathBuf,
    url: url::Url,
}

impl InlineFontDocument {
    fn verified(
        model: &SourceModel,
        execution: &Value,
        project: &Path,
        html: &Path,
    ) -> Option<Self> {
        let input = execution.get("input")?;
        let root = Path::new(input.get("root")?.as_str()?)
            .canonicalize()
            .ok()?;
        let html = html.canonicalize().ok()?;
        if !root.starts_with(project.canonicalize().ok()?)
            || Path::new(input.get("html")?.as_str()?)
                .canonicalize()
                .ok()?
                != html
            || !html.starts_with(&root)
            || !html.is_file()
            || html.metadata().ok()?.len() > 8 * 1024 * 1024
        {
            return None;
        }
        let file = project_relative_evidence_path(html.to_str()?, project)?;
        let source = model.files.iter().find(|source| source.path == file)?;
        let text = fs::read_to_string(&html).ok()?;
        if source.sha256 != sha256_hex(text.as_bytes()) {
            return None;
        }
        let url = url::Url::parse(input.get("baseUrl")?.as_str()?).ok()?;
        if !matches!(url.scheme(), "http" | "https") {
            return None;
        }
        Some(Self {
            file,
            text,
            root,
            url,
        })
    }

    fn start(&self, sheet: &Value, css: &str) -> Option<u32> {
        let start = numeric_u32(sheet.get("sourceStartByte"))?;
        let end = numeric_u32(sheet.get("sourceEndByte"))?;
        (sheet["initial"] == true
            && sheet["runtimeModified"] == false
            && sheet["usesDocumentUrl"] == true
            && sheet["initialText"] == css
            && sheet["initialCssText"] == css
            && !css.is_empty()
            && self.text.get(start as usize..end as usize) == Some(css)
            && self.text.match_indices(css).take(2).count() == 1)
            .then_some(start)
    }
}

// Mounted sheets can reference a different file at the same URL as a source-tree
// font. Prove the public sheet location and the exact local bytes under this build.
fn mounted_font_path(
    input: &Value,
    project: &Path,
    sheet: &Value,
    inline: Option<&InlineFontDocument>,
    source: &str,
) -> Option<PathBuf> {
    let prefix = input.get("assetPrefix")?.as_str()?;
    let root = Path::new(input.get("root")?.as_str()?)
        .canonicalize()
        .ok()?;
    if !valid_asset_prefix(prefix) || !root.starts_with(project.canonicalize().ok()?) {
        return None;
    }
    let page = url::Url::parse(input.get("baseUrl")?.as_str()?).ok()?;
    let local = |url: &url::Url| {
        if url.origin() != page.origin() || !url.username().is_empty() || url.password().is_some() {
            return None;
        }
        let tail = url.path().strip_prefix(prefix)?;
        if tail.contains('%') || tail.split('/').any(|s| matches!(s, "" | "." | "..")) {
            return None;
        }
        let file = root.join(tail);
        (file.canonicalize().ok()? == file && file.is_file()).then_some(file)
    };
    let base = if let Some(doc) = inline {
        doc.url.clone()
    } else {
        let link = url::Url::parse(sheet.get("resolvedHref")?.as_str()?).ok()?;
        if local(&link)?
            != Path::new(sheet.get("file")?.as_str()?)
                .canonicalize()
                .ok()?
        {
            return None;
        }
        link
    };
    local(&base.join(source).ok()?)
}

fn executed_font_asset_hashes(
    sheet: &Value,
    src: &str,
    project: &Path,
    inline: Option<&InlineFontDocument>,
    mount: Option<&Value>,
) -> Option<Vec<String>> {
    let entries = dui_css::fonts::parse_font_src(src);
    if entries.is_empty() {
        return None;
    }
    let mut hashes = Vec::new();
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
        if path_text.is_empty() || path_text.contains('\0') {
            return None;
        }
        if path_text.contains(['\\', ':', '%']) {
            return None;
        }
        let path = if let Some(input) = mount {
            mounted_font_path(input, project, sheet, inline, &url)?
        } else if let Some(doc) = inline {
            let resolved = doc.url.join(&url).ok()?;
            if resolved.origin() != doc.url.origin() {
                return None;
            }
            let path = doc
                .root
                .join(resolved.path().strip_prefix('/')?)
                .canonicalize()
                .ok()?;
            if !path.starts_with(&doc.root) {
                return None;
            }
            path
        } else {
            // Linked sheets have their own directory. Absolute web paths
            // must not be interpreted as host filesystem paths.
            if Path::new(path_text).is_absolute() {
                return None;
            }
            let file = Path::new(sheet.get("file")?.as_str()?);
            let path = file.parent()?.join(path_text).canonicalize().ok()?;
            if !path.starts_with(project.canonicalize().ok()?) {
                return None;
            }
            path
        };
        let meta = path.metadata().ok()?;
        if !meta.is_file() || meta.len() > dui_built_css::remote::MAX_FONT_BYTES {
            return None;
        }
        hashes.push(file_sha256(&path)?);
    }
    (!hashes.is_empty()).then_some(hashes)
}

struct ExecutedFontRule {
    owner: Option<(String, u32, u32)>,
    proof: ExecutedFontFaceProof,
}

fn executed_font_face_proofs(
    sheet: &Value,
    project: &Path,
    document: Option<&InlineFontDocument>,
    mount: Option<&Value>,
) -> Vec<ExecutedFontRule> {
    let Some(css) = sheet.get("cssText").and_then(Value::as_str) else {
        return Vec::new();
    };
    // Most stylesheets have no font rules. Avoid searching the full
    // document for each style tag or parsing unrelated CSS twice.
    if !css
        .as_bytes()
        .windows(b"@font-face".len())
        .any(|s| s.eq_ignore_ascii_case(b"@font-face"))
    {
        return Vec::new();
    }
    let inline = if sheet["kind"] == "style" {
        let Some(binding) =
            document.and_then(|doc| doc.start(sheet, css).map(|start| (doc, start)))
        else {
            return Vec::new();
        };
        Some(binding)
    } else {
        None
    };
    let Ok(parsed) = dui_css::StylesheetFile::parse("executed-font-sheet.css", css.to_owned())
    else {
        return Vec::new();
    };
    dui_css::fonts::scan_fonts(&parsed)
        .faces
        .iter()
        .filter_map(|rule| {
            let descriptors = &rule.descriptors;
            let src = descriptors.get("src")?;
            let owner = if let Some((doc, start)) = inline {
                Some((
                    doc.file.clone(),
                    start.checked_add(rule.location.start)?,
                    start.checked_add(rule.location.end)?,
                ))
            } else {
                None
            };
            let asset_hashes =
                executed_font_asset_hashes(sheet, src, project, inline.map(|(doc, _)| doc), mount)?;
            Some(ExecutedFontRule {
                owner,
                proof: ExecutedFontFaceProof {
                    family: font_family_norm(descriptors.get("font-family")?),
                    style: font_value_norm(
                        descriptors
                            .get("font-style")
                            .map_or("normal", String::as_str),
                    ),
                    weight: font_value_norm(
                        descriptors
                            .get("font-weight")
                            .map_or("normal", String::as_str),
                    ),
                    stretch: font_value_norm(
                        descriptors
                            .get("font-stretch")
                            .map_or("normal", String::as_str),
                    ),
                    display: font_value_norm(
                        descriptors
                            .get("font-display")
                            .map_or("auto", String::as_str),
                    ),
                    unicode_range: font_range_norm(
                        descriptors
                            .get("unicode-range")
                            .map_or("u+0-10ffff", String::as_str),
                    ),
                    asset_hashes,
                },
            })
        })
        .collect()
}

fn model_font_face_proof(face: &sm::FontFace) -> Option<ExecutedFontFaceProof> {
    let asset_hashes: Vec<String> = face
        .sources
        .iter()
        .filter_map(|source| match source {
            sm::FontSource::Asset { sha256, .. } => Some(sha256.clone()),
            _ => None,
        })
        .collect();
    if asset_hashes.is_empty() || face.sources.len() != asset_hashes.len() {
        return None;
    }
    Some(ExecutedFontFaceProof {
        family: font_family_norm(&face.family),
        style: font_value_norm(face.style.as_deref().unwrap_or("normal")),
        weight: font_value_norm(face.weight.as_deref().unwrap_or("normal")),
        stretch: font_value_norm(face.stretch.as_deref().unwrap_or("normal")),
        display: font_value_norm(face.display.as_deref().unwrap_or("auto")),
        unicode_range: font_range_norm(face.unicode_range.as_deref().unwrap_or("u+0-10ffff")),
        asset_hashes,
    })
}

/// Annotate every extracted font face with the executed sheet evidence that determines
/// whether it is screen font evidence. The declaration itself stays in the model even when
/// it does not apply or its applicability is unknown; renderers and measurement use it only
/// when the status is `applies`.
pub(super) fn annotate_screen_font_face_evidence(
    model: &mut SourceModel,
    execution: &Value,
    project_root: &Path,
    html: &Path,
    viewport_width: f64,
    viewport_height: Option<f64>,
) {
    let Some(sheets) = execution.get("stylesheets").and_then(Value::as_array) else {
        return;
    };
    if model
        .document_style
        .as_ref()
        .is_none_or(|doc| doc.font_faces.is_empty())
    {
        return;
    }
    let mount = execution
        .get("input")
        .filter(|input| input.get("assetPrefix").is_some());
    let inline = sheets
        .iter()
        .any(|s| s["kind"] == "style" && s["usesDocumentUrl"] == true)
        .then(|| InlineFontDocument::verified(model, execution, project_root, html))
        .flatten();
    let color_scheme = preferred_color_scheme(execution);
    let evidence: Vec<SheetFontEvidence> = sheets
        .iter()
        .map(|sheet| SheetFontEvidence {
            applicability: font_sheet_applicability(
                sheet,
                viewport_width,
                viewport_height,
                color_scheme,
            ),
            media: sheet
                .get("media")
                .and_then(Value::as_str)
                .map(str::to_owned),
            identities: stylesheet_identity_candidates(sheet, project_root),
            hashes: sheet_hashes(sheet),
            rules: executed_font_face_proofs(sheet, project_root, inline.as_ref(), mount),
        })
        .collect();
    let Some(document) = model.document_style.as_mut() else {
        return;
    };
    // A served inline face already has a verified owner and rule range. Identical
    // CSS in a different element must not supply that owner's media.
    let owners: BTreeMap<_, _> = sheets
        .iter()
        .enumerate()
        .filter(|(_, sheet)| sheet["kind"] == "style")
        .map(|(index, _)| (sheet_path(index, "style"), index))
        .collect();
    let mut unknown = Vec::new();
    for face in &mut document.font_faces {
        let candidates = face
            .stylesheet
            .as_ref()
            .and_then(|name| owners.get(name))
            .map_or(evidence.as_slice(), |&index| {
                std::slice::from_ref(&evidence[index])
            });
        let proof = model_font_face_proof(face);
        let sheets: Vec<&SheetFontEvidence> = candidates
            .iter()
            .filter(|sheet| {
                (mount.is_none() && sheet.is_source_of(face, &document.stylesheet_containers))
                    || proof
                        .as_ref()
                        .is_some_and(|proof| sheet.declares(face, proof))
            })
            .collect();
        if mount.is_none() && sheets.is_empty() && face.screen_evidence.is_some() {
            // An explicit deployment changes the asset namespace and requires fresh proof.
            // Static extraction may already prove the owner (for example an unconditional
            // inline stylesheet). An executed document that does not represent that proof
            // cannot revoke it; it can only strengthen an unknown face below.
            continue;
        }
        let evidence = screen_evidence_of(&sheets);
        if evidence.status == sm::FontFaceScreenApplicability::Unknown {
            unknown.push(format!(
                "{} ({})",
                face.family,
                evidence.reason.as_deref().unwrap_or_default()
            ));
        }
        face.screen_evidence = Some(evidence);
    }
    if !unknown.is_empty() {
        model.diagnostics.push(sm::Diagnostic {
            code: "screen-font-evidence-unknown".into(),
            message: format!(
                "{} font face(s) have unknown screen applicability: {}",
                unknown.len(),
                unknown.join("; ")
            ),
            location: None,
        });
    }
}

/// What one sheet of the executed document says about the font faces of the model.
struct SheetFontEvidence {
    applicability: FontSheetApplicability,
    media: Option<String>,
    identities: BTreeSet<String>,
    hashes: BTreeSet<String>,
    rules: Vec<ExecutedFontRule>,
}

impl SheetFontEvidence {
    /// Whether the face was read from this sheet, by its name or by its bytes.
    fn is_source_of(
        &self,
        face: &sm::FontFace,
        containers: &[sm::StylesheetContainerProof],
    ) -> bool {
        let named = |stylesheet: &String| {
            self.identities.contains(stylesheet)
                || containers.iter().any(|proof| {
                    proof.stylesheet == *stylesheet
                        && (self.identities.contains(&proof.artifact)
                            || self.hashes.contains(&proof.artifact_sha256))
                })
        };
        face.stylesheet.as_ref().is_some_and(named)
            || face
                .stylesheet_sha256
                .as_ref()
                .is_some_and(|sha| self.hashes.contains(sha))
    }

    /// Whether a rule of this sheet is the face, at the same place when the rule has one.
    fn declares(&self, face: &sm::FontFace, proof: &ExecutedFontFaceProof) -> bool {
        self.rules.iter().any(|rule| {
            rule.proof == *proof
                && rule.owner.as_ref().is_none_or(|(file, start, end)| {
                    face.stylesheet.as_ref() == Some(file)
                        && face.location.file == *file
                        && face.location.start == *start
                        && face.location.end == *end
                })
        })
    }
}

fn sheet_hashes(sheet: &Value) -> BTreeSet<String> {
    let mut hashes = BTreeSet::new();
    for key in ["sheetSha256", "cssSha256", "sha256"] {
        if let Some(value) = sheet.get(key).and_then(Value::as_str) {
            hashes.insert(value.to_owned());
        }
    }
    for key in ["initialCssText", "initialText", "cssText"] {
        if let Some(value) = sheet.get(key).and_then(Value::as_str)
            && !value.is_empty()
        {
            hashes.insert(sha256_hex(value.as_bytes()));
        }
    }
    hashes
}

/// The screen evidence of a face from the sheets it is in. One sheet that applies is enough;
/// all of them must be ruled out before the face is.
fn screen_evidence_of(sheets: &[&SheetFontEvidence]) -> sm::FontFaceScreenEvidence {
    let applicable = sheets
        .iter()
        .rfind(|sheet| sheet.applicability == FontSheetApplicability::Applies);
    let first_media = || sheets.first().and_then(|sheet| sheet.media.clone());
    let (status, media, reason) = if let Some(sheet) = applicable {
        (
            sm::FontFaceScreenApplicability::Applies,
            sheet.media.clone(),
            None,
        )
    } else if sheets.is_empty() {
        (
            sm::FontFaceScreenApplicability::Unknown,
            None,
            Some("its sheet is not represented in the executed document"),
        )
    } else if sheets
        .iter()
        .all(|sheet| sheet.applicability == FontSheetApplicability::DoesNotApply)
    {
        (
            sm::FontFaceScreenApplicability::DoesNotApply,
            first_media(),
            Some("the settled sheet does not apply to the screen medium"),
        )
    } else {
        (
            sm::FontFaceScreenApplicability::Unknown,
            first_media(),
            Some("its sheet's settled screen applicability is unknown"),
        )
    };
    sm::FontFaceScreenEvidence {
        status,
        media,
        owner_has_event_handler: None,
        reason: reason.map(str::to_owned),
    }
}

#[cfg(test)]
mod tests {
    use super::{annotate_screen_font_face_evidence, mounted_font_path};
    use crate::browserless_expand::hashing::sha256_hex;
    use dui_core::source_model::{self as sm, SourceModel};
    use serde_json::{Value, json};
    use std::fs;

    #[test]
    fn inline_font_evidence_requires_the_exact_initial_owner_and_ordered_local_bytes() {
        let temp = tempfile::tempdir().expect("project");
        let root = temp.path();
        let dist = root.join("dist");
        let nested = dist.join("docs");
        fs::create_dir_all(&nested).expect("output");
        let html = nested.join("index.html");
        let first = b"wOF2first";
        let second = b"wOFFsecond";
        fs::write(dist.join("font.woff2"), first).expect("root font");
        fs::write(nested.join("font.woff"), second).expect("relative font");
        let css =
            "@font-face{font-family:Example;font-weight:600;src:url(/font.woff2),url(font.woff)}";
        let prefix = "<!doctype html><!-- 한 --><style>";
        let text = format!("{prefix}{css}</style><style>body{{color:black}}</style>");
        fs::write(&html, &text).expect("page");
        let file = "dist/docs/index.html";
        let loc = json!({"file":file,"line":1,"column":1,"start":prefix.len(),"end":prefix.len()+css.len()});
        let model:SourceModel=serde_json::from_value(json!({
            "schemaVersion":1,"extractor":{"name":"test","version":"0"},
            "files":[{"path":file,"language":"html","sha256":sha256_hex(text.as_bytes())}],
            "screens":[],"components":[],
            "documentStyle":{"fontFaces":[{
                "id":"font","family":"Example","weight":"600","stylesheet":file,
                "sources":[{"kind":"asset","path":"dist/font.woff2","asset":"asset-a.woff2","sha256":sha256_hex(first),"bytes":first.len()},
                {"kind":"asset","path":"dist/docs/font.woff","asset":"asset-b.woff","sha256":sha256_hex(second),"bytes":second.len()}],
                "origin":"syntax","location":loc
            }]}
        })).expect("model");
        let execution = json!({"input":{"root":dist,"html":html,"baseUrl":"https://dui.local/docs/"},"stylesheets":[{
            "kind":"style","initial":true,"usesDocumentUrl":true,"runtimeModified":false,"status":"readable",
            "sourceStartByte":prefix.len(),"sourceEndByte":prefix.len()+css.len(),
            "cssText":css,"initialText":css,"initialCssText":css
        }]});
        let status = |mut m: SourceModel, e: &Value| {
            annotate_screen_font_face_evidence(&mut m, e, root, &html, 390.0, Some(844.0));
            m.document_style.expect("doc").font_faces[0]
                .screen_evidence
                .as_ref()
                .expect("evidence")
                .status
        };
        use sm::FontFaceScreenApplicability::{Applies, DoesNotApply, Unknown};
        assert_eq!(status(model.clone(), &execution), Applies);
        for (key, value, expected) in [
            ("media", json!("print"), DoesNotApply),
            ("disabled", json!(true), DoesNotApply),
            ("media", json!("(min-width: 800px)"), DoesNotApply),
            ("initial", json!(false), Unknown),
            ("runtimeModified", json!(true), Unknown),
            ("usesDocumentUrl", json!(false), Unknown),
            ("sourceStartByte", json!(0), Unknown),
            ("initialText", json!("changed"), Unknown),
            ("cssText", json!(""), Unknown),
        ] {
            let mut other = execution.clone();
            other["stylesheets"][0][key] = value;
            assert_eq!(status(model.clone(), &other), expected, "{key}");
        }
        let mut mismatched = execution.clone();
        mismatched["input"]["html"] = json!(dist.join("font.woff2"));
        assert_eq!(status(model.clone(), &mismatched), Unknown);
        let mut wrong = model.clone();
        wrong.document_style.as_mut().expect("doc").font_faces[0]
            .location
            .start += 1;
        assert_eq!(status(wrong, &execution), Unknown);
        let mut reversed = model.clone();
        reversed.document_style.as_mut().expect("doc").font_faces[0]
            .sources
            .reverse();
        assert_eq!(status(reversed, &execution), Unknown);
        let mut other = model.clone();
        other.document_style.as_mut().expect("doc").font_faces[0].weight = Some("400".to_owned());
        assert_eq!(status(other, &execution), Unknown);
        let mut duplicate = model.clone();
        let twice = format!("{text}<style>{css}</style>");
        fs::write(&html, &twice).expect("second sheet");
        duplicate.files[0].sha256 = sha256_hex(twice.as_bytes());
        assert_eq!(status(duplicate, &execution), Unknown);
        assert_eq!(status(model.clone(), &execution), Unknown);
        fs::write(&html, &text).expect("restore");
        fs::write(dist.join("font.woff2"), b"changed").expect("changed font");
        assert_eq!(status(model.clone(), &execution), Unknown);
        #[cfg(unix)]
        {
            fs::write(root.join("outside.woff2"), first).expect("outside");
            fs::remove_file(dist.join("font.woff2")).expect("fixture");
            std::os::unix::fs::symlink(root.join("outside.woff2"), dist.join("font.woff2"))
                .expect("link");
            assert_eq!(status(model, &execution), Unknown);
        }
    }

    #[test]
    fn mounted_font_assets_require_the_bound_sheet_and_stay_within_the_build() {
        let project = tempfile::tempdir().expect("fixture");
        let root = project.path().join("dist");
        fs::create_dir_all(root.join("css")).expect("css");
        let sheet_file = root.join("css/page.css");
        fs::write(&sheet_file, b"").expect("sheet");
        fs::write(root.join("font.woff2"), b"font").expect("font");
        fs::write(project.path().join("font.woff2"), b"other").expect("other");
        let input = json!({"root":root,"baseUrl":"https://dui.local/ko/","assetPrefix":"/app/v3/"});
        let sheet =
            json!({"file":sheet_file,"resolvedHref":"https://dui.local/app/v3/css/page.css"});
        let path = |src| mounted_font_path(&input, project.path(), &sheet, None, src);
        assert_eq!(
            path("../font.woff2"),
            root.join("font.woff2").canonicalize().ok()
        );
        assert_eq!(path("/app/v3/font.woff2"), path("../font.woff2"));
        assert!(path("../../font.woff2").is_none());
        assert!(path("/font.woff2").is_none());
        assert!(path("https://other.invalid/app/v3/font.woff2").is_none());
        let wrong = json!({"file":sheet_file,"resolvedHref":"https://dui.local/css/page.css"});
        assert!(mounted_font_path(&input, project.path(), &wrong, None, "../font.woff2").is_none());
    }
}
