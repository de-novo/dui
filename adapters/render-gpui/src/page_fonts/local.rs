//! Face registrations owned by the live picture. No file is added to the archive.
use super::{Page, aliases, registry};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, rc::Rc, sync::Arc};

#[derive(Clone, Default)]
pub(crate) struct LocalFaces {
    pages: Vec<Rc<Page>>,
    pub(crate) unavailable: bool,
}

impl LocalFaces {
    pub(crate) fn register(&mut self, faces: &Value, files: &[Arc<[u8]>]) -> Option<String> {
        let mut sources = BTreeMap::new();
        let mut rules = Vec::new();
        for choice in faces.as_array()? {
            let file = files.get(usize::try_from(choice["slot"].as_u64()?).ok()?)?;
            let asset = format!("local-{:x}.ttf", Sha256::digest(file));
            let weight = choice["weight"].as_u64()?.to_string();
            let style = if choice["italic"].as_bool()? {
                "italic"
            } else {
                "normal"
            };
            rules.push(json!({"family":"Local","weight":weight,"style":style,
                "screenEvidence":{"status":"applies"},"sources":[{"kind":"asset","asset":asset}]}));
            sources.insert(asset, file.clone());
        }
        let model = json!({"documentStyle":{"fontFaces":rules}});
        let page = registry::page(&model, &mut |name| sources.get(name).cloned())?;
        if page.families.first()?.failed() {
            return None;
        }
        let alias = aliases::alias(&page.key, 0);
        self.pages.push(page);
        Some(alias)
    }

    pub(crate) fn bind(&mut self, document: &mut Value, index: &Value, files: &[Arc<[u8]>]) {
        self.unavailable = index["unavailable"] == true;
        let Some(declarations) = document
            .pointer_mut("/sharedStyles/declarations")
            .and_then(Value::as_array_mut)
        else {
            return;
        };
        for slot in index["slots"].as_array().into_iter().flatten() {
            let Some(declaration) = slot["declaration"]
                .as_u64()
                .and_then(|i| usize::try_from(i).ok())
                .and_then(|i| declarations.get_mut(i))
            else {
                continue;
            };
            if !matches!(
                declaration["property"].as_str(),
                Some("fontFamily" | "lineStrutFontFamily")
            ) {
                continue;
            }
            let mut value = &mut declaration["value"];
            while value["resolved"].is_object() {
                value = &mut value["resolved"];
            }
            if let Some(stack) = value["value"].as_str() {
                let Some(alias) = self.register(&slot["faces"], files) else {
                    self.unavailable = true;
                    continue;
                };
                value["value"] = Value::String(format!("{alias}, {stack}"));
            }
        }
    }
}
