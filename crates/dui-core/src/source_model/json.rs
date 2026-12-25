//! Reads and writes a source model and finds its screens' edges.

use super::component::Component;
use super::model::SourceModel;
use super::reader::{ReaderCapabilities, ReaderFeature};
use super::tree::Node;
use super::validate::{ModelError, validate};
use serde::{Deserialize as _, Serialize};
use std::collections::BTreeSet;

fn unreadable(error: serde_json::Error) -> Vec<ModelError> {
    vec![ModelError {
        pointer: String::new(),
        message: error.to_string(),
    }]
}

impl SourceModel {
    /// Build a working model for a replacement tree without copying the source
    /// component library. Keep cross-screen evidence for expansion. The caller
    /// must scope references to the selected component before serialization.
    pub fn with_component_root(&self, selected: &Component, root: Node) -> Self {
        let component = Component {
            id: selected.id.clone(),
            name: selected.name.clone(),
            location: selected.location.clone(),
            slots: selected.slots.clone(),
            root,
        };
        Self {
            schema_version: self.schema_version,
            extractor: self.extractor.clone(),
            files: self.files.clone(),
            screens: self.screens.clone(),
            components: vec![component],
            document_style: self.document_style.clone(),
            document_ancestry: self.document_ancestry.clone(),
            built_css_cascade: self.built_css_cascade.clone(),
            motion: self.motion.clone(),
            animations: self.animations.clone(),
            item_schemas: self.item_schemas.clone(),
            session_reads: self.session_reads.clone(),
            session_writes: self.session_writes.clone(),
            fetch_reads: self.fetch_reads.clone(),
            tokens: self.tokens.clone(),
            edges: self.edges.clone(),
            redirect_edges: self.redirect_edges.clone(),
            diagnostics: self.diagnostics.clone(),
            mock_values: self.mock_values.clone(),
            viewport_values: self.viewport_values.clone(),
            environment: self.environment.clone(),
            executed_document: self.executed_document.clone(),
            // Expansion sets the selection of the expanded tree.
            text_selection: None,
        }
    }

    /// Parses and validates a model document for a reader that supports every v1 addition
    /// known to this crate.
    pub fn from_json(text: &str) -> Result<Self, Vec<ModelError>> {
        Self::from_json_with_capabilities(text, &ReaderCapabilities::current())
    }

    /// Parses and validates a model document, then rejects additive v1 features the reader
    /// did not declare. Readers built before an addition already reject it through strict
    /// deserialization; this negotiation gives newer readers the same explicit boundary.
    pub fn from_json_with_capabilities(
        text: &str,
        capabilities: &ReaderCapabilities,
    ) -> Result<Self, Vec<ModelError>> {
        let model: Self = serde_json::from_str(text).map_err(unreadable)?;
        model.checked(capabilities)
    }

    /// The same for a document that was parsed already.
    pub fn from_document(document: &serde_json::Value) -> Result<Self, Vec<ModelError>> {
        let model = Self::deserialize(document).map_err(unreadable)?;
        model.checked(&ReaderCapabilities::current())
    }

    fn checked(self, capabilities: &ReaderCapabilities) -> Result<Self, Vec<ModelError>> {
        validate(&self)?;
        self.validate_reader_capabilities(capabilities)?;
        Ok(self)
    }

    /// Additive v1 features this document uses.
    pub fn required_features(&self) -> BTreeSet<ReaderFeature> {
        super::validate::required_features(self)
    }

    /// Checks whether this reader declared every additive feature used by the document.
    pub fn validate_reader_capabilities(
        &self,
        capabilities: &ReaderCapabilities,
    ) -> Result<(), Vec<ModelError>> {
        super::validate::validate_reader_capabilities(self, capabilities)
    }

    /// Canonical JSON text: two-space indentation and a trailing newline.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self).map(|text| text + "\n")
    }

    pub fn component(&self, id: &str) -> Option<&Component> {
        self.components
            .binary_search_by(|component| component.id.as_str().cmp(id))
            .ok()
            .and_then(|index| self.components.get(index))
    }

    /// Screen-to-screen relations: for each screen, the edges whose trigger node is drawn
    /// on it, following component instances and enclosing `layout_chain` components.
    /// Pairs are sorted and unique.
    pub fn screen_edges(&self) -> Vec<ScreenEdge> {
        let mut out = BTreeSet::new();
        for screen in &self.screens {
            let mut nodes = BTreeSet::new();
            let mut seen = BTreeSet::new();
            self.collect_nodes(&screen.component, &mut seen, &mut nodes);
            for layout in &screen.layout_chain {
                self.collect_nodes(layout, &mut seen, &mut nodes);
            }
            for edge in &self.edges {
                if nodes.contains(edge.from.as_str()) {
                    out.insert(ScreenEdge {
                        from: screen.id.clone(),
                        edge: edge.id.clone(),
                    });
                }
            }
        }
        out.into_iter().collect()
    }

    fn collect_nodes<'a>(
        &'a self,
        component: &'a str,
        seen: &mut BTreeSet<&'a str>,
        nodes: &mut BTreeSet<&'a str>,
    ) {
        if !seen.insert(component) {
            return;
        }
        let Some(component) = self.component(component) else {
            return;
        };
        let mut stack = vec![&component.root];
        while let Some(node) = stack.pop() {
            nodes.insert(node.id());
            if let Node::Instance(instance) = node {
                self.collect_nodes(&instance.component, seen, nodes);
            }
            stack.extend(node.children());
        }
    }
}

/// An edge that starts on a screen. A shared component's edge starts on every screen
/// that draws it.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenEdge {
    pub from: String,
    pub edge: String,
}
