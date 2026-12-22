//! Owns the style of the document around every screen of one extraction.

use super::source_sheets::SourceSheets;
use crate::fingerprints::document_supplement_key;
use crate::phase_log::{log_extract_phase, record_phase};
use crate::root_classes::default_document_classes;
use crate::style::{
    built::Sheet,
    document::{supplement, unresolved_for_build},
};
use crate::symbols::Files;
use crate::syntax::{CachedDocumentSupplement, ParseCache};
use dui_core::source_model as m;
use std::time::Instant;

pub(super) fn document_style(
    files: &Files,
    artifact: &[String],
    built: Option<&Sheet<'_>>,
    source: &SourceSheets<'_>,
    cache: &mut ParseCache,
) -> Option<m::DocumentStyle> {
    let root_classes = default_document_classes(files);
    let start = Instant::now();
    let style = if let Some(sheet) = built {
        sheet.document_style(&root_classes)
    } else {
        let base = source
            .sheets
            .iter()
            .rev()
            .find_map(|sheet| sheet.document_style(&root_classes));
        supplemented(base, files, artifact, source, cache)
    };
    log_extract_phase("document_style", start);
    style
}

/// Add what the source sheets say about the document beyond the cascade's own answer.
fn supplemented(
    base: Option<m::DocumentStyle>,
    files: &Files,
    artifact: &[String],
    source: &SourceSheets<'_>,
    cache: &mut ParseCache,
) -> Option<m::DocumentStyle> {
    let needs_build = source.needs_build();
    let key = document_supplement_key(files, &source.order, artifact, needs_build, base.as_ref());
    let start = Instant::now();
    let cached = cache
        .document_supplement
        .as_ref()
        .filter(|cached| cached.key == key);
    let style = if let Some(cached) = cached {
        cached.style.clone()
    } else {
        let style = if needs_build {
            unresolved_for_build(base, files, &source.order, artifact)
        } else {
            supplement(base, files, &source.order, artifact, false)
        };
        cache.document_supplement = Some(CachedDocumentSupplement {
            key,
            style: style.clone(),
        });
        style
    };
    record_phase("document_style_supplement", start, false);
    style
}
