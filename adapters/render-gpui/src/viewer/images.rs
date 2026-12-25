//! Read only content-addressed image siblings named by the versioned model.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

const MAX_FILE: usize = 8 << 20;
const MAX_TOTAL: usize = 32 << 20;
const MAX_FILES: usize = 128;
type Bytes = Arc<[u8]>;
#[derive(Default, Clone)]
pub(super) struct Images {
    pub base: String,
    pub assets: BTreeMap<String, Bytes>,
}
#[derive(Default)]
pub(super) struct Cache {
    files: BTreeMap<String, Option<Bytes>>,
    total: usize,
}
fn digest(name: &str) -> Option<&str> {
    let (sha, ext) = name.strip_prefix("asset-")?.split_once('.')?;
    (sha.len() == 64
        && sha
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        && matches!(
            ext,
            "png"
                | "jpg"
                | "jpeg"
                | "gif"
                | "webp"
                | "avif"
                | "svg"
                | "ttf"
                | "otf"
                | "ttc"
                | "otc"
                | "woff"
                | "woff2"
        ))
    .then_some(sha)
}
fn collect(node: &Value, names: &mut BTreeSet<String>) {
    if names.len() >= MAX_FILES {
        return;
    }
    if node["kind"] == "element"
        && node["tag"] == "img"
        && let Some(name) = crate::string_prop(node, "assetSrc")
        && digest(&name).is_some()
    {
        names.insert(name);
    }
    // A list-marker image (`list-style-image`) is an archive asset reference.
    if let Some(name) = node
        .pointer("/marker/content/image/paint/reference")
        .filter(|reference| reference["kind"] == "asset")
        .and_then(|reference| reference["asset"].as_str())
        .filter(|name| digest(name).is_some())
    {
        names.insert(name.to_owned());
    }
    // The image boxes of `content: url()` live in the generated boxes.
    for side in ["before", "after"] {
        if let Some(generated) = node.pointer(&format!("/generatedBoxes/{side}")) {
            collect(generated, names);
        }
    }
    if let Some(font) = node["symbol"]["glyph"]["asset"].as_str()
        && digest(font).is_some()
    {
        names.insert(font.to_owned());
    }
    if let Some(document) = node.get("embeddedDocument") {
        for component in document["components"].as_array().into_iter().flatten() {
            collect(&component["root"], names);
        }
    }
    for child in node["children"].as_array().into_iter().flatten() {
        collect(child, names)
    }
}

/// The models of the documents inside the frames below `node`.
pub(super) fn embedded_documents(node: &Value) -> Vec<&Value> {
    let mut found = Vec::new();
    let mut open = vec![node];
    while let Some(node) = open.pop() {
        if let Some(document) = node.get("embeddedDocument") {
            found.push(document);
            let components = document["components"].as_array().into_iter().flatten();
            open.extend(components.map(|component| &component["root"]));
        }
        open.extend(node["children"].as_array().into_iter().flatten());
    }
    found
}
impl Images {
    pub async fn load(
        &mut self,
        component: &Value,
        cache: &mut Cache,
        read: &mut impl AsyncFnMut(&str, usize) -> Option<Vec<u8>>,
    ) {
        let mut names = BTreeSet::new();
        collect(&component["root"], &mut names);
        for name in names {
            if let Some(data) = cache.fetch(&self.base, &name, read).await {
                self.assets.insert(name, data);
            }
        }
    }
}
impl Cache {
    /// The archive file `name` beside the archive at `base`, read once and kept only when its
    /// bytes have the digest of its name. Every file counts against one total.
    pub(super) async fn fetch(
        &mut self,
        base: &str,
        name: &str,
        read: &mut impl AsyncFnMut(&str, usize) -> Option<Vec<u8>>,
    ) -> Option<Bytes> {
        let path = format!("{base}{name}");
        if !self.files.contains_key(&path) {
            if self.files.len() >= MAX_FILES || self.total >= MAX_TOTAL {
                return None;
            }
            let limit = MAX_FILE.min(MAX_TOTAL - self.total);
            let data = read(&path, limit).await.and_then(|bytes| {
                self.total = self.total.saturating_add(bytes.len());
                if bytes.is_empty()
                    || bytes.len() > limit
                    || format!("{:x}", Sha256::digest(&bytes)) != digest(name)?
                {
                    return None;
                }
                Some(Arc::from(bytes))
            });
            self.files.insert(path.clone(), data);
        }
        self.files.get(&path).cloned().flatten()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_fetches_verified_siblings_once_across_viewports() {
        let bytes = b"<svg xmlns='http://www.w3.org/2000/svg'/>";
        let name = format!("asset-{:x}.svg", Sha256::digest(bytes));
        let wrong = format!("asset-{}.svg", "0".repeat(64));
        let img = |key: &str| json!({"kind":"element","tag":"img","props":{"src":{"kind":"literal","value":"file:///private"},"assetSrc":{"kind":"literal","value":key}}});
        let component = json!({"root":{"kind":"fragment","children":[img(&name),img(&wrong),img(&format!("../{name}")),img("https://example.org/file.svg")]}});
        let mut cache = Cache::default();
        let mut calls = vec![];
        for _ in 0..2 {
            let mut images = Images {
                base: "nested/".into(),
                ..Default::default()
            };
            gpui::block_on(
                images.load(&component, &mut cache, &mut async |path, limit| {
                    assert_eq!(limit, MAX_FILE);
                    calls.push(path.to_string());
                    Some(bytes.to_vec())
                }),
            );
            assert_eq!(images.assets.len(), 1);
            assert_eq!(&*images.assets[&name], bytes);
        }
        assert_eq!(
            calls,
            vec![format!("nested/{wrong}"), format!("nested/{name}")]
        );
    }

    #[test]
    fn collects_marker_images_and_generated_content_images() {
        let name = |byte: char| format!("asset-{}.png", byte.to_string().repeat(64));
        let (marker, generated) = (name('a'), name('b'));
        let root = json!({"kind":"element","tag":"li",
        "marker":{"content":{"kind":"image","image":{"kind":"image","paint":{"kind":"image",
            "reference":{"kind":"asset","asset":marker,"sha256":"a","bytes":1}}}}},
        "generatedBoxes":{"before":{"kind":"element","tag":"dui:before","children":[
            {"kind":"element","tag":"img","props":{"assetSrc":{"kind":"literal","value":generated}}}
        ]}}});
        let mut names = BTreeSet::new();
        collect(&root, &mut names);
        assert_eq!(names, BTreeSet::from([marker, generated]));
    }
}
