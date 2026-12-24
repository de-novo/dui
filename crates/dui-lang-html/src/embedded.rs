//! The document that an `iframe` holds in its `srcdoc` attribute (HTML §4.8.5).

use super::{dom::parse_html_in_site, elements::Build, extraction::extract_embedded};
use dui_core::{html_parser::HtmlDocumentMode, source_model as m};
use serde_json::Value;
use std::collections::BTreeMap;

impl Build<'_> {
    /// The model of the document inside the frame `index`, when its text is literal. Its file
    /// is the text of the attribute, so its locations count from the start of that text.
    pub(super) fn embedded_document(
        &mut self,
        index: usize,
        props: &BTreeMap<String, m::Expr>,
    ) -> Option<Box<m::SourceModel>> {
        let Some(m::Expr::Literal {
            value: Value::String(text),
        }) = props.get("srcdoc")
        else {
            return None;
        };
        let node = &self.dom.nodes[index];
        let path = format!("{}#srcdoc-{}", self.dom.path, node.offset_key());
        let read = parse_html_in_site(&path, &self.dom.site_path, text.clone()).and_then(|dom| {
            // Such a document is in no-quirks mode, with or without a doctype.
            let dom = super::dom::Dom {
                document_mode: HtmlDocumentMode::NoQuirks,
                ..dom
            };
            extract_embedded(self.site_root, self.site_prefix, dom)
        });
        match read {
            Ok(inside) => {
                for asset in inside.assets {
                    self.assets.entry(asset.path.clone()).or_insert(asset);
                }
                Some(Box::new(inside.model))
            }
            Err(reason) => {
                self.diagnostics.push(m::Diagnostic {
                    code: "embedded-document-unread".into(),
                    message: format!("the document inside the frame was not read: {reason}"),
                    location: Some(node.location.clone()),
                });
                None
            }
        }
    }
}
