//! The model of a card that is drawn already, small until the card has to be laid out anew.

use super::{Archive, mocked, page_errors, reading::without_screens};
use dui_core::source_model::unshare_styles;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde_json::{Value, json};
use std::{
    io::{Read as _, Write as _},
    rc::Rc,
};

/// What a card that gives its model up still says beside its picture.
pub(super) fn facts_beside_the_picture(metadata: &Value) -> Value {
    let errors: Vec<&Value> = page_errors::notes(metadata).collect();
    json!({"mockValues": mocked::only_origins(metadata), "diagnostics": errors})
}

/// A shared-style file is already compact. For a plain archive, keep the
/// validated component separately so redrawing it never parses its siblings.
pub(super) enum KeptModel {
    Shared(Box<[u8]>),
    Component {
        metadata: Rc<Value>,
        bytes: Box<[u8]>,
    },
}

impl KeptModel {
    pub(super) fn new(text: &str) -> Option<Self> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(text.as_bytes()).ok()?;
        encoder
            .finish()
            .ok()
            .map(|bytes| Self::Shared(bytes.into_boxed_slice()))
    }

    fn component(metadata: &Rc<Value>, component: &Value) -> Option<Self> {
        if component["root"].is_null() {
            return None;
        }
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        serde_json::to_writer(&mut encoder, component).ok()?;
        Some(Self::Component {
            metadata: metadata.clone(),
            bytes: encoder.finish().ok()?.into_boxed_slice(),
        })
    }

    pub(super) fn open(&self, id: &Value) -> Result<(Value, Value), String> {
        let bytes = match self {
            Self::Shared(bytes) | Self::Component { bytes, .. } => bytes,
        };
        let mut text = String::new();
        GzDecoder::new(&bytes[..])
            .read_to_string(&mut text)
            .map_err(|error| error.to_string())?;
        let document: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        match self {
            Self::Shared(_) => {
                let mut model = unshare_styles(document)?;
                let components = model["components"].take();
                let component = components
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|component| component["id"] == *id)
                    .ok_or("the kept model has no such screen")?;
                Ok((without_screens(model), component.clone()))
            }
            Self::Component { metadata, .. } if document["id"] == *id => {
                Ok(((**metadata).clone(), document))
            }
            Self::Component { .. } => Err("the kept model has no such screen".into()),
        }
    }
}

/// Keep the original component if packing it fails. A missing model stays missing.
fn pack(metadata: &Rc<Value>, component: &mut Rc<Value>, kept: &mut Option<Rc<KeptModel>>) {
    if kept.is_some() {
        return;
    }
    if let Some(model) = KeptModel::component(metadata, component) {
        *kept = Some(Rc::new(model));
        *component = Rc::new(json!({"id": component["id"]}));
    }
}

impl Archive {
    /// Called after images and fonts have been read. Both viewport sizes
    /// can otherwise hold a full tree for every screen at the same time.
    pub(super) fn pack_plain_models(&mut self) {
        for other in self.other_viewports.values_mut().flatten() {
            pack(&other.metadata, &mut other.component, &mut other.kept);
        }
        for card in &mut self.cards {
            pack(&card.metadata, &mut card.component, &mut card.kept);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RenderEnv;
    use dui_core::source_model::{SourceModel, share_styles};

    fn paired(shared: bool) -> Archive {
        let source = SourceModel::from_json(&crate::viewer::demo()).expect("valid example");
        let mut doc = serde_json::to_value(source).expect("model");
        let read = |input: &Value| {
            let raw = if shared {
                share_styles(input.clone())
            } else {
                input.clone()
            };
            Archive::read(&raw.to_string()).expect("archive")
        };
        let mut archive = read(&doc);
        archive.add_viewport((390, 844), None).expect("small");
        doc["extractor"]["name"] = json!("wide");
        doc["components"][0]["name"] = json!("Other component");
        archive
            .add_viewport((1440, 920), Some(read(&doc)))
            .expect("wide");
        archive
    }

    #[test]
    fn a_reopened_card_uses_only_its_own_component_and_viewport() {
        for shared in [false, true] {
            let mut full = paired(shared);
            let mut packed = paired(shared);
            packed.pack_plain_models();
            packed.pack_plain_models();
            for (width, height) in [(390., 844.), (1440., 920.), (390., 844.)] {
                let env = RenderEnv {
                    width,
                    height,
                    ..RenderEnv::default()
                };
                full.select_viewport(&env).expect("original");
                packed.select_viewport(&env).expect("packed");
                for (original, reopened) in full.cards.iter().zip(&mut packed.cards) {
                    assert!(reopened.kept.is_some());
                    if !shared {
                        assert!(reopened.component["root"].is_null());
                    }
                    assert_eq!(original.source, reopened.source);
                    assert_eq!(original.opened_component(), reopened.opened_component());
                    assert_eq!(original.model(&env), reopened.model(&env));
                    reopened.put_model_away();
                    assert_eq!(original.model(&env), reopened.model(&env));
                }
            }
        }
    }

    #[test]
    fn absent_and_mismatched_components_cannot_supply_a_picture() {
        let metadata = Rc::new(json!({"components":[]}));
        let mut missing = Rc::new(Value::Null);
        let mut kept = None;
        pack(&metadata, &mut missing, &mut kept);
        assert!(kept.is_none());
        assert!(missing.is_null());
        let mut component = Rc::new(json!({"id":"a","root":{"kind":"text"}}));
        pack(&metadata, &mut component, &mut kept);
        assert!(kept.expect("reopenable model").open(&json!("b")).is_err());
    }
}
