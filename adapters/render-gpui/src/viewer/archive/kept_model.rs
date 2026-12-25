//! The model of a card that is drawn already, small until the card has to be laid out anew.

use super::{mocked, raised_errors};
use dui_core::source_model::unshare_styles;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde_json::{Value, json};
use std::io::{Read as _, Write as _};

/// What a card that gives its model up still says beside its picture.
pub(super) fn facts_beside_the_picture(metadata: &Value) -> Value {
    let errors: Vec<&Value> = raised_errors::notes(metadata).collect();
    json!({"mockValues": mocked::only_origins(metadata), "diagnostics": errors})
}

/// The compressed text of a model with shared styles.
pub(super) struct KeptModel(Box<[u8]>);

impl KeptModel {
    pub(super) fn new(text: &str) -> Option<Self> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(text.as_bytes()).ok()?;
        encoder
            .finish()
            .ok()
            .map(|bytes| Self(bytes.into_boxed_slice()))
    }

    pub(super) fn open(&self) -> Result<Value, String> {
        let mut text = String::new();
        GzDecoder::new(&self.0[..])
            .read_to_string(&mut text)
            .map_err(|error| error.to_string())?;
        unshare_styles(serde_json::from_str(&text).map_err(|error| error.to_string())?)
    }
}
