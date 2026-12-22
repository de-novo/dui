//! Styles of the document around a screen and the evidence for them.

use super::document_element::{ClassDisplay, DocumentElementFacts, DocumentElementStyle};
use super::environment::ColorScheme;
use super::execution::RemoteResource;
use super::font_face::FontFace;
use super::font_palette::FontPaletteValues;
use super::length::Length;
use super::page_styles::PageStyles;
use super::stylesheet::StylesheetContainerProof;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentStyle {
    /// Mutually exclusive with a shared cascade. Removed when selecting the target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_styles: Option<PageStyles>,
    /// Ordered display declarations from the local stylesheets linked by each screen's document.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub display_classes: BTreeMap<String, Vec<ClassDisplay>>,

    /// Declarations effective on the document root element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<DocumentElementStyle>,
    /// Declarations effective on the document body element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<DocumentElementStyle>,
    /// Root font size selected by expansion for the target viewport. Renderers use this
    /// proven value for `rem` and the initial `em`; when it is absent the root font size
    /// is unproven and the renderer fallback must remain visibly marked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_font_size: Option<Length>,
    /// Document colour scheme selected by expansion from proven root `colorScheme`
    /// declarations. When it is absent the scheme is unproven and renderer fallbacks
    /// must remain visibly marked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_scheme: Option<ColorScheme>,
    /// External stylesheets declared by the document HTML. These are facts needed for
    /// resources such as web fonts; the renderer must not execute the document.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub external_stylesheets: Vec<String>,
    /// Remote stylesheet responses static extraction read for the document, with the same
    /// provenance shape as executed-document remote resources. The content-addressed asset
    /// lets a renderer or audit replay the exact bytes without network access.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remote_resources: Vec<RemoteResource>,
    /// Screen-scoped evidence about style-bearing input observed in served documents.
    /// Extraction writes the facts even when it cannot model the referenced styles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub style_evidence: Vec<ScreenStyleEvidence>,
    /// Web font faces declared by stylesheets. Local and materialized remote sources are
    /// content-addressed archive assets; the renderer never fetches a remote font itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font_faces: Vec<FontFace>,
    /// `@font-palette-values` rules declared by the same stylesheets, in source order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font_palette_values: Vec<FontPaletteValues>,
    /// Exact byte-concatenation proofs from build output, keyed by the retained constituent
    /// stylesheet they describe. A consumer may treat the constituent as represented when the
    /// combined artifact itself is the loaded sheet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stylesheet_containers: Vec<StylesheetContainerProof>,
    /// Static mount ancestor chain from the entry HTML document, ordered outermost-first
    /// from `html` through the element passed to the UI root mount. Absent means the chain
    /// is unproven; present entries are facts of the parsed document, with `closed`
    /// recording whether executable client scripts leave them runtime-closed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mount_ancestors: Vec<DocumentElementFacts>,
}

/// A kind of style-bearing source evidence observed in a served web document.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StyleEvidenceKind {
    ClassAttribute,
    StyleAttribute,
    StylesheetLink,
    StyleElement,
    StylesheetImport,
    IncompleteDocument,
    UnprovenScript,
}

/// A stylesheet in the served document whose rules extraction could not read.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnreadableStylesheet {
    pub href: String,
    pub reason: String,
}

/// A stylesheet in the served document whose text extraction could read.
/// `file` is the resolved project-relative stylesheet, or the containing HTML
/// document for an inline sheet. `cascadeFile` is additive extraction provenance
/// for a serialized sheet stored under a synthetic model file. Inline sheets use
/// `sourceStart`/`sourceEnd` byte offsets in `file` when those are known.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadableStylesheet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cascade_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_start: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_end: Option<u32>,
}

/// Style-bearing input evidence scoped to one screen's served document.
/// `observed` is input evidence, not a cascade decision; `unreadableStylesheets`
/// lists sheets whose rules are absent because they could not be read.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenStyleEvidence {
    pub screen: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observed: Vec<StyleEvidenceKind>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreadable_stylesheets: Vec<UnreadableStylesheet>,
    /// Readable initial stylesheets. These are document facts used to detect
    /// sheets whose rules never entered the cascade; they are not decisions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub readable_stylesheets: Vec<ReadableStylesheet>,
}

impl DocumentStyle {
    /// Whether no document fact is present. Expansion uses this after target-specific filtering.
    pub fn is_empty(&self) -> bool {
        self.display_classes.is_empty()
            && self.root.is_none()
            && self.body.is_none()
            && self.root_font_size.is_none()
            && self.color_scheme.is_none()
            && self.external_stylesheets.is_empty()
            && self.remote_resources.is_empty()
            && self.style_evidence.is_empty()
            && self.font_faces.is_empty()
            && self.stylesheet_containers.is_empty()
            && self.mount_ancestors.is_empty()
    }

    /// Record screen-scoped style input evidence without duplicating a kind or sheet.
    pub fn record_style_evidence(
        &mut self,
        screen: &str,
        observed: Option<StyleEvidenceKind>,
        unreadable: Option<UnreadableStylesheet>,
    ) {
        let index = self
            .style_evidence
            .iter()
            .position(|evidence| evidence.screen == screen)
            .unwrap_or_else(|| {
                self.style_evidence.push(ScreenStyleEvidence {
                    screen: screen.to_owned(),
                    observed: Vec::new(),
                    unreadable_stylesheets: Vec::new(),
                    readable_stylesheets: Vec::new(),
                });
                self.style_evidence.len() - 1
            });
        let evidence = &mut self.style_evidence[index];
        if let Some(kind) = observed
            && !evidence.observed.contains(&kind)
        {
            evidence.observed.push(kind);
            evidence.observed.sort();
        }
        if let Some(sheet) = unreadable
            && !evidence
                .unreadable_stylesheets
                .iter()
                .any(|existing| existing.href == sheet.href)
        {
            evidence.unreadable_stylesheets.push(sheet);
        }
    }

    /// Record one readable initial stylesheet for a screen. File-backed sheets
    /// deduplicate by file and inline byte range; otherwise exact href or
    /// synthetic cascade-file identity deduplicates repeated observations.
    pub fn record_readable_stylesheet(
        &mut self,
        screen: &str,
        observed: Option<StyleEvidenceKind>,
        sheet: ReadableStylesheet,
    ) {
        self.record_style_evidence(screen, observed, None);
        let Some(evidence) = self
            .style_evidence
            .iter_mut()
            .find(|evidence| evidence.screen == screen)
        else {
            return;
        };
        let duplicate = evidence.readable_stylesheets.iter().any(|existing| {
            let same_file = match (&existing.file, &sheet.file) {
                (Some(left), Some(right)) => {
                    left == right
                        && existing.source_start == sheet.source_start
                        && existing.source_end == sheet.source_end
                }
                _ => false,
            };
            let same_href = match (&existing.href, &sheet.href) {
                (Some(left), Some(right)) => left == right && sheet.file.is_none(),
                _ => false,
            };
            let same_cascade_file = match (&existing.cascade_file, &sheet.cascade_file) {
                (Some(left), Some(right)) => {
                    left == right && sheet.file.is_none() && sheet.href.is_none()
                }
                _ => false,
            };
            same_file || same_href || same_cascade_file
        });
        if !duplicate {
            evidence.readable_stylesheets.push(sheet);
        }
    }
}
