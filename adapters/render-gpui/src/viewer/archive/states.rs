//! Per-screen, digest-bound executed models from the current viewport manifest.

use super::{
    Archive,
    card::Card,
    executed_models::{StateRequest, Variant, ViewportCard},
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

impl StateRequest {
    pub fn read(&self, text: &str) -> Result<Archive, String> {
        if format!("{:x}", Sha256::digest(text.as_bytes())) != self.digest {
            return Err("State model digest mismatch".into());
        }
        let archive = Archive::read_member(text, &self.path)?;
        let [card] = archive.cards.as_slice() else {
            return Err("Expected a single state screen".into());
        };
        let status = format!("{}: executed", self.screen);
        let file = &card.component["root"]["location"]["file"];
        let digest = file
            .as_str()
            .and_then(|f| f.strip_prefix("browserless-dom-"))
            .and_then(|f| f.strip_suffix(".json"));
        if card.id != self.screen
            || card.route != self.route
            || card.component["id"] != self.component
            || !card.metadata["diagnostics"].as_array().is_some_and(|ds| {
                ds.iter()
                    .any(|d| d["code"] == "browserless-execution" && d["message"] == status)
            })
            || !digest.is_some_and(|hash| {
                valid_digest(hash)
                    && card.metadata["files"].as_array().is_some_and(|fs| {
                        fs.iter().any(|f| f["path"] == *file && f["sha256"] == hash)
                    })
            })
        {
            return Err("State execution or screen identity mismatch".into());
        }
        Ok(archive)
    }
}

fn valid_digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Archive {
    pub(in crate::viewer) fn register_states(&mut self, entries: &Value) -> Result<(), String> {
        let mut paths = BTreeSet::new();
        for entry in entries.as_array().ok_or("Invalid state models")? {
            let field = |name: &str| {
                entry[name]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or("Missing state model field")
            };
            let screen = field("screenId")?;
            let state = field("state")?;
            let path = field("expandedModel")?;
            let digest = field("sha256")?;
            crate::viewer::load::member(path)?;
            let mut matches = self.cards.iter_mut().filter(|c| c.id == screen);
            let card = matches.next().ok_or("Unknown state screen")?;
            if matches.next().is_some()
                || !valid_digest(digest)
                || !paths.insert(path)
                || card.variants.contains_key(state)
            {
                return Err("Invalid or ambiguous state model".into());
            }
            let request = StateRequest {
                path: path.into(),
                digest: digest.into(),
                screen: screen.into(),
                route: card.route.clone(),
                component: card.component["id"]
                    .as_str()
                    .ok_or("Missing state component")?
                    .into(),
                state: state.into(),
            };
            card.variants.insert(
                state.into(),
                Variant {
                    request,
                    loaded: None,
                },
            );
        }
        Ok(())
    }
}

impl Card {
    pub(in crate::viewer) fn state_request(
        &self,
        index: usize,
    ) -> Result<Option<StateRequest>, String> {
        let state = self.states.get(index).ok_or("Unknown declared state")?;
        if index == 0 || self.variants.is_empty() {
            return Ok(None);
        }
        let variant = self
            .variants
            .get(&state.id)
            .ok_or("Executed state unavailable")?;
        Ok(variant.loaded.is_none().then(|| variant.request.clone()))
    }

    pub(in crate::viewer) fn store_state(
        &mut self,
        request: &StateRequest,
        archive: Archive,
    ) -> Result<(), String> {
        let variant = self
            .variants
            .get_mut(&request.state)
            .filter(|v| &v.request == request)
            .ok_or("Stale state model")?;
        let card = archive
            .cards
            .into_iter()
            .next()
            .ok_or("Missing state screen")?;
        variant.loaded = Some(Rc::new(ViewportCard {
            component: card.component,
            links: card.links,
            kept: card.kept,
            metadata: card.metadata,
            images: card.images,
            variants: BTreeMap::new(),
        }));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_screen_and_execution_before_caching_a_state() {
        let mut model: Value =
            serde_json::from_str(include_str!("../../../fixtures/basic.json")).expect("fixture");
        let hash = "a".repeat(64);
        let root = format!("browserless-dom-{hash}.json");
        model["files"]
            .as_array_mut()
            .expect("files")
            .push(json!({"path":root,"sha256":hash,"language":"html"}));
        model["files"].as_array_mut().expect("files").reverse();
        model["screens"][0]["route"] = json!("/orders");
        model["components"][0]["root"]["location"]["file"] = json!(root);
        model["diagnostics"] = json!([{"code":"browserless-execution","message":"screen:app: executed","location":model["screens"][0]["location"]}]);
        let text = model.to_string();
        let digest = format!("{:x}", Sha256::digest(text.as_bytes()));
        let mut archive = Archive::read(&text).expect("executed archive");
        let entries = json!([{"screenId":"screen:app","state":"empty","expandedModel":"empty.json","sha256":digest}]);
        archive
            .register_states(&entries)
            .expect("state registration");
        assert!(archive.register_states(&entries).is_err());
        archive.enable_local_build();
        archive
            .replace_picture("screen:app", Archive::read(&text).expect("local result"))
            .expect("swap");
        let card = &mut archive.cards[0];
        let req = card.variants["empty"].request.clone();
        let loaded = req.read(&text).expect("verified state");
        let mut other = model.clone();
        other["components"][0]["root"]["tag"] = json!("aside");
        assert!(req.read(&other.to_string()).is_err());
        for (pointer, value) in [
            ("/screens/0/route", "/different"),
            ("/diagnostics/0/message", "screen:app: executed, unverified"),
        ] {
            let mut invalid = model.clone();
            *invalid.pointer_mut(pointer).expect("field") = json!(value);
            let bytes = invalid.to_string();
            let mut changed = req.clone();
            changed.digest = format!("{:x}", Sha256::digest(bytes.as_bytes()));
            assert!(changed.read(&bytes).is_err());
        }
        card.store_state(&req, loaded).expect("cache");
        assert!(card.variants["empty"].loaded.is_some());
        archive.restore_preview(0);
        assert!(archive.cards[0].variants["empty"].loaded.is_some());
    }
}
