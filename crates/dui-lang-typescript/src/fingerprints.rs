//! Owns the cache keys that tell when earlier extraction results still hold.

use super::{built_css, dependencies::hash_part, fonts, style, symbols::Files};
use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

#[derive(Clone, Copy)]
pub(crate) struct SemanticStyleFingerprint<'a> {
    pub(crate) artifact: &'a [String],
    pub(crate) sheet_order: &'a [String],
    pub(crate) width: Option<u32>,
    pub(crate) root_attribute: Option<(&'a str, &'a str)>,
    pub(crate) theme_classes: style::built::ThemeClasses,
    pub(crate) stylesheet_needs_build: bool,
}

pub(crate) fn semantic_fingerprint(
    files: &Files,
    dependency_hash: &str,
    entry: &str,
    style: SemanticStyleFingerprint<'_>,
) -> String {
    let SemanticStyleFingerprint {
        artifact,
        sheet_order,
        width,
        root_attribute,
        theme_classes,
        stylesheet_needs_build,
    } = style;
    let mut hasher = Sha256::new();
    hash_part(&mut hasher, "semantic-v1");
    // Indexed factory defaults change the extracted model for unchanged source text.
    // A warm cache would otherwise replay the external slot and hide the repair.
    hash_part(&mut hasher, "indexed-factory-defaults");
    // Opaque factory fields and element node values change the extracted model.
    hash_part(&mut hasher, "factory-field-facts");
    // The source keyword `undefined` is a proven value, distinct from opaque text.
    hash_part(&mut hasher, "source-proven-undefined");
    hash_part(&mut hasher, "mutable-local-degrade");
    hash_part(&mut hasher, "built-css-evidence-v2");
    hash_part(&mut hasher, entry);
    hash_part(&mut hasher, &artifact.len().to_string());
    for path in artifact {
        hash_part(&mut hasher, path);
    }
    hash_part(
        &mut hasher,
        &width.map_or(String::new(), |width| width.to_string()),
    );
    if let Some((key, value)) = root_attribute {
        hash_part(&mut hasher, key);
        hash_part(&mut hasher, value);
    }
    hash_part(&mut hasher, if theme_classes.dark { "dark" } else { "" });
    hash_part(&mut hasher, if theme_classes.light { "light" } else { "" });
    hash_part(
        &mut hasher,
        if stylesheet_needs_build {
            "needs-build"
        } else {
            ""
        },
    );
    // Global stylesheet order affects the cascade of every component. Module stylesheets are
    // included conservatively because their extracted theme tokens are currently global.
    for path in files
        .values()
        .filter(|file| file.path.ends_with(".css"))
        .map(|file| &file.path)
    {
        hash_part(&mut hasher, path);
        hash_part(&mut hasher, &files[path].sha256);
    }
    for path in sheet_order {
        hash_part(&mut hasher, path);
    }
    hash_part(&mut hasher, dependency_hash);
    format!("{:x}", hasher.finalize())
}

pub(crate) fn font_intake_key(
    files: &Files,
    artifact: &[String],
    resources: &fonts::DocumentResources,
    containers: &[built_css::BuiltCssStylesheetContainer],
) -> String {
    let mut hasher = Sha256::new();
    hash_part(&mut hasher, "font-intake-v1");
    hash_part(&mut hasher, &artifact.len().to_string());
    for path in artifact {
        hash_part(&mut hasher, path);
    }
    for file in files.values().filter(|file| file.path.ends_with(".css")) {
        hash_part(&mut hasher, &file.path);
        hash_part(&mut hasher, &file.sha256);
    }
    if let Some(html) = &resources.html_file {
        hash_part(&mut hasher, &html.path);
        hash_part(&mut hasher, &html.sha256);
    }
    for url in &resources.external_stylesheets {
        hash_part(&mut hasher, url);
    }
    for (path, location) in &resources.local_stylesheets {
        hash_part(&mut hasher, path);
        hash_part(&mut hasher, &location.start.to_string());
        hash_part(&mut hasher, &location.end.to_string());
    }
    for proof in containers {
        hash_part(&mut hasher, &proof.stylesheet.to_string_lossy());
        hash_part(&mut hasher, &proof.stylesheet_sha256);
        hash_part(&mut hasher, &proof.artifact.to_string_lossy());
        hash_part(&mut hasher, &proof.artifact_sha256);
    }
    format!("{:x}", hasher.finalize())
}

pub(crate) fn cached_font_inputs_current(project: &Path, intake: &fonts::FontIntake) -> bool {
    intake.extra_files.iter().all(|file| {
        fs::read(project.join(&file.path))
            .ok()
            .is_some_and(|bytes| format!("{:x}", Sha256::digest(&bytes)) == file.sha256)
    }) && intake.faces.iter().all(|face| {
        face.sources.iter().all(|source| match source {
            m::FontSource::Asset { path, sha256, .. } => fs::read(project.join(path))
                .ok()
                .is_some_and(|bytes| format!("{:x}", Sha256::digest(&bytes)) == *sha256),
            _ => true,
        })
    })
}

pub(crate) fn document_supplement_key(
    files: &Files,
    order: &[String],
    artifact: &[String],
    stylesheet_needs_build: bool,
    base: Option<&m::DocumentStyle>,
) -> String {
    let mut hasher = Sha256::new();
    hash_part(&mut hasher, "document-supplement-v2");
    hash_part(
        &mut hasher,
        if stylesheet_needs_build {
            "needs-build"
        } else {
            "source"
        },
    );
    hash_part(&mut hasher, &artifact.len().to_string());
    for artifact_path in artifact {
        hash_part(&mut hasher, artifact_path);
    }
    for path in order {
        if artifact.iter().any(|built| built == path)
            || !path.ends_with(".css")
            || path.ends_with(".module.css")
        {
            continue;
        }
        let Some(file) = files.get(path) else {
            continue;
        };
        hash_part(&mut hasher, path);
        hash_part(&mut hasher, &file.sha256);
    }
    hash_part(
        &mut hasher,
        &serde_json::to_string(&base).unwrap_or_default(),
    );
    format!("{:x}", hasher.finalize())
}

pub(crate) fn built_sheet_key(
    files_sha256: &str,
    input: &built_css::BuiltCssInput,
    width: Option<u32>,
    root_attribute: Option<(&str, &str)>,
    theme_classes: style::built::ThemeClasses,
) -> String {
    let mut hasher = Sha256::new();
    hash_part(&mut hasher, "built-sheet-v3");
    hash_part(&mut hasher, files_sha256);
    for ordered in &input.files {
        hash_part(&mut hasher, &ordered.path.to_string_lossy());
        hash_part(&mut hasher, &ordered.order_group.to_string());
        hash_part(
            &mut hasher,
            if ordered.order_tied {
                "tied"
            } else {
                "ordered"
            },
        );
    }
    hash_part(
        &mut hasher,
        &width.map_or(String::new(), |width| width.to_string()),
    );
    if let Some((key, value)) = root_attribute {
        hash_part(&mut hasher, key);
        hash_part(&mut hasher, value);
    }
    hash_part(&mut hasher, if theme_classes.dark { "dark" } else { "" });
    hash_part(&mut hasher, if theme_classes.light { "light" } else { "" });
    format!("{:x}", hasher.finalize())
}
