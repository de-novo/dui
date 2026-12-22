//! Owns the global stylesheets read from source when no built CSS decides the cascade.

use crate::css_source::NEEDS_BUILD_REASON;
use crate::dependencies::stylesheet_order;
use crate::phase_log::log_extract_phase;
use crate::style::built::Sheet;
use crate::symbols::Files;
use dui_core::source_model as m;
use std::{collections::BTreeSet, time::Instant};

pub(super) struct SourceSheets<'a> {
    pub(super) sheets: Vec<Sheet<'a>>,
    /// Import order of every stylesheet the entry reaches.
    pub(super) order: Vec<String>,
    /// Global stylesheets whose rules exist only after a build.
    pub(super) build_time: BTreeSet<String>,
    pub(super) diagnostics: Vec<m::Diagnostic>,
}

impl<'a> SourceSheets<'a> {
    pub(super) fn load(
        files: &'a Files,
        entry: &str,
        artifact: &[String],
        has_built_sheet: bool,
    ) -> Self {
        let start = Instant::now();
        let mut source = Self {
            sheets: Vec::new(),
            order: stylesheet_order(files, entry),
            build_time: BTreeSet::new(),
            diagnostics: Vec::new(),
        };
        if !has_built_sheet {
            source.find_build_time_sheets(files, artifact);
            source.spread_build_time_over_imports(files);
            source.parse_sheets(files, artifact);
        }
        log_extract_phase("source_sheet_parse", start);
        source
    }

    pub(super) fn needs_build(&self) -> bool {
        !self.build_time.is_empty()
    }

    fn find_build_time_sheets(&mut self, files: &Files, artifact: &[String]) {
        for path in self
            .order
            .iter()
            .filter(|path| is_global_sheet(path) && !artifact.contains(path))
        {
            let Some(finding) = files.get(path).and_then(|file| {
                file.build_time_imports
                    .first()
                    .or_else(|| file.build_time_at_rules.first())
            }) else {
                continue;
            };
            self.build_time.insert(path.clone());
            self.diagnostics.push(m::Diagnostic {
                code: "stylesheet-needs-build".into(),
                message: format!("{NEEDS_BUILD_REASON}: {}", finding.summary),
                location: Some(finding.location.clone()),
            });
        }
    }

    /// A stylesheet that imports a build-time-only stylesheet also requires a build.
    fn spread_build_time_over_imports(&mut self, files: &Files) {
        loop {
            let before = self.build_time.len();
            for path in self.order.iter().filter(|path| is_global_sheet(path)) {
                if files.get(path).is_some_and(|file| {
                    file.imports
                        .iter()
                        .any(|imported| self.build_time.contains(imported))
                }) {
                    self.build_time.insert(path.clone());
                }
            }
            if self.build_time.len() == before {
                return;
            }
        }
    }

    fn parse_sheets(&mut self, files: &'a Files, artifact: &[String]) {
        for path in self.order.iter().filter(|path| {
            is_global_sheet(path) && !artifact.contains(path) && !self.build_time.contains(*path)
        }) {
            let Some(file) = files.get(path) else {
                continue;
            };
            match Sheet::source(file) {
                Ok(sheet) => {
                    // A successfully parsed sheet can still carry evidence such as
                    // declarations dropped at parse time; none of it may be silent.
                    self.diagnostics.extend(sheet.diagnostics().iter().cloned());
                    self.sheets.push(sheet);
                }
                Err(reason) => self.diagnostics.push(m::Diagnostic {
                    code: "unsupported-stylesheet".into(),
                    message: reason,
                    location: None,
                }),
            }
        }
    }
}

fn is_global_sheet(path: &str) -> bool {
    path.ends_with(".css") && !path.ends_with(".module.css")
}
