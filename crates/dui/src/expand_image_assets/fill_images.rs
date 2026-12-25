//! The pictures that paint a box: backgrounds, masks and any other paint of a style.
//!
//! A page names such a picture by an address. The file behind it is published beside the model
//! when the page itself served it, when the execution recorded its answer, or when the address
//! holds the picture (`data:`). Any other address stays as it is written.

use super::{MaterializeOutcome, Materializer, natural_size::data_url};
use dui_core::source_model as sm;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// The names of the values that [`super::style_images`] publishes with their natural size.
const WITH_NATURAL_SIZE: [&str; 2] = ["listStyleImage", "wrapShape"];

/// Whether a style of the element paints with a picture.
pub(crate) fn paints_with_a_picture(element: &sm::Element) -> bool {
    element.style.iter().any(|declaration| {
        matches!(&declaration.value, sm::StyleValue::FillLayers { layers }
            if layers.iter().any(|layer| matches!(layer.paint, sm::FillPaint::Image { .. })))
    })
}

pub(super) fn materialize_fill_images(
    node: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    let declarations = node.get_mut("style").and_then(Value::as_array_mut);
    for declaration in declarations.into_iter().flatten() {
        let has_own_way = (declaration["property"].as_str())
            .is_some_and(|name| WITH_NATURAL_SIZE.contains(&name));
        if !has_own_way && let Some(value) = declaration.get_mut("value") {
            materialize_paints(value, materializer, outcome);
        }
    }
}

fn materialize_paints(
    value: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    match value {
        Value::Object(object) => {
            if object.get("kind").is_some_and(|kind| kind == "image")
                && let Some(reference) = object.get_mut("reference")
                && let Some(asset) = materializer.publish_paint(reference)
            {
                *reference = asset;
                outcome.linked += 1;
            }
            for child in object.values_mut() {
                materialize_paints(child, materializer, outcome);
            }
        }
        Value::Array(items) => {
            for item in items {
                materialize_paints(item, materializer, outcome);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

impl Materializer {
    /// The published file of a picture reference that is not published yet.
    fn publish_paint(&mut self, reference: &Value) -> Option<Value> {
        if reference["kind"] == "project" {
            return Some(self.publish_css_image(reference["path"].as_str()?)?.0);
        }
        let address = reference["url"].as_str()?;
        if reference["kind"] != "external" {
            return None;
        }
        if let Some((_, bytes)) = data_url(address) {
            return self.publish_paint_bytes(bytes);
        }
        if let Some(path) = self.own_path(address) {
            return Some(self.publish_css_image(&path)?.0);
        }
        let (bytes, _) = self.remote.read(address)?;
        self.publish_paint_bytes(bytes)
    }

    /// The path of an address of the page's own origin, whose files are the served output.
    fn own_path(&self, address: &str) -> Option<String> {
        let address = url::Url::parse(address).ok()?;
        let own = self.page.as_ref()?.origin() == address.origin();
        (own && address.query().is_none()).then(|| address.path().to_owned())
    }

    fn publish_paint_bytes(&mut self, bytes: Vec<u8>) -> Option<Value> {
        let extension = super::format::image_type(&bytes)?;
        let size = bytes.len();
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let (asset, _) = self.materialize_bytes(bytes, extension)?;
        Some(json!({"kind": "asset", "asset": asset, "sha256": digest, "bytes": size}))
    }
}

/// The address of the executed page of a model that is read as plain JSON.
pub(super) fn page_of(model: &Value) -> Option<url::Url> {
    url::Url::parse(model.get("executedDocument")?.get("url")?.as_str()?).ok()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use std::fs;

    #[test]
    fn pictures_of_the_page_are_published_and_others_keep_their_address() {
        let site = tempfile::tempdir().expect("site");
        let run = tempfile::tempdir().expect("run");
        let svg = "<svg xmlns='http://www.w3.org/2000/svg'/>";
        fs::write(site.path().join("banner.svg"), svg).expect("picture");
        let root = url::Url::from_directory_path(site.path()).expect("address");
        let external = |url: &str| json!({"kind": "external", "url": url});
        let references = [
            external("https://dui.local/banner.svg"),
            json!({"kind": "project", "path": "banner.svg"}),
            external("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' id='a'/%3E"),
            external("https://example.com/banner.svg"),
            external("https://dui.local/missing.svg"),
        ];
        let layers: Vec<_> = (references.iter())
            .map(|reference| json!({"paint": {"kind": "image", "reference": reference}}))
            .collect();
        let mut model = json!({
            "executedDocument": {"url": "https://dui.local/page", "servedRoot": root.as_str()},
            "components": [{"root": {"kind": "element", "tag": "div", "style": [
                {"property": "fillLayers", "value": {"kind": "fillLayers", "layers": layers}}]}}],
        });
        let path = run.path().join("source-model.json");
        super::super::materialize_expanded_model(&mut model, &path, None);
        let painted = |index: usize| {
            &model["components"][0]["root"]["style"][0]["value"]["layers"][index]["paint"]["reference"]
        };
        let file = |index: usize| {
            let name = painted(index)["asset"].as_str().expect("a published file");
            fs::read_to_string(run.path().join(name)).expect("the file")
        };
        assert_eq!((file(0), file(1)), (svg.to_owned(), svg.to_owned()));
        assert!(file(2).contains("id='a'"));
        let kept: [&Value; 2] = [painted(3), painted(4)];
        assert_eq!(kept, [&references[3], &references[4]]);
    }
}
