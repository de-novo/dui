//! Owns the cascade sheet of one extraction's built CSS.

use super::{remote_stylesheets::RemoteStylesheets, request::ExtractionRequest};
use crate::built_css::{self, BuiltCssFiles, BuiltCssInput};
use crate::fingerprints::built_sheet_key;
use crate::fonts::OrderedStylesheetLink;
use crate::phase_log::log_extract_phase;
use crate::style::built::{Sheet, ThemeClasses};
use crate::symbols::Files;
use crate::syntax::{CachedBuiltSheet, CachedSheet, CachedSheetTryBuilder, ParseCache};
use dui_core::source_model as m;
use std::{sync::Arc, time::Instant};

pub(super) const THEME_CLASSES: ThemeClasses = ThemeClasses {
    dark: true,
    light: true,
};

#[derive(Default)]
pub(super) struct BuiltSheet {
    sheet: Option<Arc<CachedSheet>>,
    pub(super) unreadable: Vec<m::UnreadableStylesheet>,
}

impl BuiltSheet {
    /// Read the built CSS in document order; `linked` places remote sheets between built ones.
    pub(super) fn load(
        request: &ExtractionRequest<'_>,
        artifact: &[String],
        files: &Files,
        linked: &[OrderedStylesheetLink],
        remote: &RemoteStylesheets,
        cache: &mut ParseCache,
        diagnostics: &mut Vec<m::Diagnostic>,
    ) -> Self {
        let start = Instant::now();
        let mut built = Self::default();
        if let Some(input) = request.built_css.filter(|_| !artifact.is_empty()) {
            let sheet = built_css::load(files, input).and_then(|mut bundle| {
                built_css::weave_remote_stylesheets(&mut bundle, linked, &remote.files);
                cached_sheet(bundle, input, request, cache)
            });
            match sheet {
                Ok(sheet) => built.sheet = Some(sheet),
                Err(reason) => built.record_unreadable(input, reason, diagnostics),
            }
        }
        let unparseable: Vec<_> = built
            .sheet()
            .into_iter()
            .flat_map(|sheet| sheet.unparseable_stylesheets())
            .map(|entry| m::UnreadableStylesheet {
                href: entry.path.clone(),
                reason: entry.reason.clone(),
            })
            .collect();
        built.unreadable.extend(unparseable);
        log_extract_phase("built_sheet_parse", start);
        built
    }

    pub(super) fn sheet(&self) -> Option<&Sheet<'_>> {
        self.sheet.as_ref().map(|sheet| sheet.borrow_sheet())
    }

    fn record_unreadable(
        &mut self,
        input: &BuiltCssInput,
        reason: String,
        diagnostics: &mut Vec<m::Diagnostic>,
    ) {
        self.unreadable
            .extend(input.paths().iter().map(|path| m::UnreadableStylesheet {
                href: path.to_string_lossy().replace('\\', "/"),
                reason: reason.clone(),
            }));
        diagnostics.push(m::Diagnostic {
            code: "unparseable-built-css".into(),
            message: reason,
            location: None,
        });
    }
}

fn cached_sheet(
    bundle: BuiltCssFiles,
    input: &BuiltCssInput,
    request: &ExtractionRequest<'_>,
    cache: &mut ParseCache,
) -> Result<Arc<CachedSheet>, String> {
    let ExtractionRequest {
        width,
        root_attribute,
        ..
    } = *request;
    let key = built_sheet_key(&bundle.sha256, input, width, root_attribute, THEME_CLASSES);
    if let Some(cached) = cache
        .built_sheet
        .as_ref()
        .filter(|cached| cached.key == key)
    {
        return Ok(cached.sheet.clone());
    }
    let sheet = CachedSheetTryBuilder {
        built: bundle,
        sheet_builder: |built| {
            let (files, order) = built.inputs();
            Sheet::independent(&files, &order, width, root_attribute, THEME_CLASSES)
        },
    }
    .try_build()?;
    let sheet = Arc::new(sheet);
    cache.built_sheet = Some(CachedBuiltSheet {
        key,
        sheet: sheet.clone(),
    });
    Ok(sheet)
}
