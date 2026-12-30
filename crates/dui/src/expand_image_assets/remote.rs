//! The images an executed page loaded from other origins, by the address it loaded them from.

use super::format::image_type;
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::BTreeMap;

/// The content address of each image response the execution read.
#[derive(Default)]
pub(super) struct RemoteImages(BTreeMap<String, String>);

impl RemoteImages {
    pub(super) fn of(document: Option<&sm::ExecutedDocument>) -> Self {
        let records = document.map_or(&[][..], |document| &document.remote_resources);
        let images = records.iter().filter(|one| is_image(one.kind));
        Self(
            images
                .map(|one| (one.url.clone(), one.sha256.clone()))
                .collect(),
        )
    }

    /// Those of a model that is read as plain JSON.
    pub(super) fn of_metadata(metadata: &Value) -> Self {
        let document = metadata
            .get("executedDocument")
            .and_then(|document| serde_json::from_value(document.clone()).ok());
        Self::of(document.as_ref())
    }

    /// The bytes behind an address and the type they have. The content type of the answer is
    /// not asked: a browser tells images by their bytes (MIME Sniffing §7).
    pub(super) fn read(&self, url: &str) -> Option<(Vec<u8>, &'static str)> {
        kept_image(self.0.get(url)?)
    }
}

/// The kept bytes with this digest, and the type they have.
pub(super) fn kept_image(digest: &str) -> Option<(Vec<u8>, &'static str)> {
    let bytes = dui_built_css::remote::cached_blob(digest).ok()??;
    let extension = image_type(&bytes)?;
    Some((bytes, extension))
}

fn is_image(kind: sm::RemoteResourceKind) -> bool {
    use sm::RemoteResourceKind as Kind;
    match kind {
        Kind::Img => true,
        Kind::Stylesheet
        | Kind::Font
        | Kind::Fetch
        | Kind::XmlHttpRequest
        | Kind::SvgImage
        | Kind::SvgUse
        | Kind::Icon => false,
    }
}
