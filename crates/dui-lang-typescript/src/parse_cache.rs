//! Keeps parsed files and what was derived from them between extractions.

use crate::syntax::{File, KnownDeclarations};
use dui_core::source_model::{
    BuiltCssCandidateSet, Component, Diagnostic, DocumentStyle, Edge, FetchRead, ItemSchema,
    SessionRead, SessionWrite, Slot, Token,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(crate) use cached_sheet::{CachedSheet, CachedSheetTryBuilder};

#[derive(Clone)]
pub(crate) struct RenderedPart {
    pub components: Vec<Component>,
    pub edges: Vec<Edge>,
    pub diagnostics: Vec<Diagnostic>,
    /// Scratch interned sets referenced by `components`. Final ids are assigned only after
    /// the whole model is assembled, so cached parts must carry their rule-id evidence.
    pub cascade_candidate_sets: Vec<BuiltCssCandidateSet>,
    pub catalog: crate::catalog_preview::CatalogDependency,
}

pub(crate) struct RenderedFile {
    pub fingerprint: String,
    pub cacheable: bool,
    pub parts: Vec<RenderedPart>,
}

pub(super) struct CachedFile {
    pub(super) built_css: bool,
    pub(super) has_built_css: bool,
    pub(super) compiler_used: bool,
    pub(super) sha256: String,
    pub(super) len: u64,
    pub(super) modified: Option<std::time::SystemTime>,
    pub(super) file: Arc<File>,
}

#[allow(dead_code)] // ouroboros accesses the owned head field via raw pointers, triggering dead_code on `built`
mod cached_sheet {
    #[ouroboros::self_referencing(pub_extras)]
    pub(crate) struct CachedSheet {
        built: crate::built_css::BuiltCssFiles,
        #[borrows(built)]
        #[covariant]
        pub(crate) sheet: crate::style::built::Sheet<'this>,
    }
}

pub(crate) struct CachedBuiltSheet {
    pub key: String,
    pub sheet: Arc<CachedSheet>,
}

pub(crate) struct CachedFontIntake {
    pub key: String,
    pub intake: crate::fonts::FontIntake,
}

pub(crate) struct CachedDocumentSupplement {
    pub key: String,
    pub style: Option<DocumentStyle>,
}

pub(crate) struct ComponentSignature {
    pub id: String,
    pub bindings: Vec<Slot>,
    /// Public property keys for parameter bindings that use a different lexical name.
    pub public_names: BTreeMap<String, String>,
}

pub(crate) struct FileFacts {
    pub sample_diagnostics: Vec<Diagnostic>,
    pub tokens: Vec<Token>,
    pub item_schemas: Vec<ItemSchema>,
    pub signatures: Vec<ComponentSignature>,
    pub session_reads: Vec<SessionRead>,
    pub session_writes: Vec<SessionWrite>,
    pub fetch_reads: Vec<FetchRead>,
}

#[derive(Default)]
pub struct ParseCache {
    pub(super) member: Option<PathBuf>,
    pub(super) files: BTreeMap<String, CachedFile>,
    pub(super) known_declarations: KnownDeclarations,
    pub(crate) rendered: BTreeMap<String, RenderedFile>,
    pub(crate) fonts: Option<CachedFontIntake>,
    pub(crate) built_sheet: Option<CachedBuiltSheet>,
    pub(crate) document_supplement: Option<CachedDocumentSupplement>,
    pub(crate) facts: BTreeMap<String, (String, Arc<FileFacts>)>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LoadStats {
    pub parsed: Vec<String>,
    pub reused: Vec<String>,
}

impl ParseCache {
    /// Bound implicit member maps. Explicit maps retain the caller-selected root.
    pub fn for_source_root(root: &Path, project: &Path) -> Self {
        let root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
        let project = project
            .canonicalize()
            .unwrap_or_else(|_| project.to_owned());
        Self {
            member: (project != root).then_some(project),
            ..Self::default()
        }
    }

    pub(crate) fn member(&self) -> Option<&Path> {
        self.member.as_deref()
    }
}
