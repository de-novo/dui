//! Owns adding the document's font faces, and the files they come from, to the model.

use super::request::ExtractionRequest;
use crate::built_css::BuiltCssStylesheetContainer;
use crate::fingerprints::{cached_font_inputs_current, font_intake_key};
use crate::fonts::{self, DocumentResources, FontIntake};
use crate::symbols::Files;
use crate::syntax::{CachedFontIntake, ParseCache};
use dui_core::source_model as m;

/// Read the font faces the document can use and record the files that prove them.
pub(super) fn font_faces(
    request: &ExtractionRequest<'_>,
    files: &Files,
    artifact: &[String],
    resources: &DocumentResources,
    model: &mut m::SourceModel,
    cache: &mut ParseCache,
) -> Vec<m::FontFace> {
    let containers = request
        .built_css
        .map_or(&[][..], |input| input.stylesheet_containers.as_slice());
    let mut intake = cached_intake(
        request,
        files,
        artifact,
        resources,
        containers,
        &mut model.diagnostics,
        cache,
    );
    fonts::apply_included_font_face_evidence(request.project, resources, &mut intake.faces);
    for file in intake.extra_files {
        if !model
            .files
            .iter()
            .any(|existing| existing.path == file.path)
        {
            model.files.push(file);
        }
    }
    intake.faces
}

/// An intake that reported a diagnostic is not cached, so the diagnostic is reported again.
fn cached_intake(
    request: &ExtractionRequest<'_>,
    files: &Files,
    artifact: &[String],
    resources: &DocumentResources,
    containers: &[BuiltCssStylesheetContainer],
    diagnostics: &mut Vec<m::Diagnostic>,
    cache: &mut ParseCache,
) -> FontIntake {
    let key = font_intake_key(files, artifact, resources, containers);
    if let Some(cached) = cache.fonts.as_ref().filter(|cached| {
        cached.key == key && cached_font_inputs_current(request.project, &cached.intake)
    }) {
        return cached.intake.clone();
    }
    let before = diagnostics.len();
    let intake = fonts::font_faces(
        request.project,
        files,
        artifact,
        resources,
        containers,
        diagnostics,
    );
    cache.fonts = (diagnostics.len() == before).then(|| CachedFontIntake {
        key,
        intake: intake.clone(),
    });
    intake
}
