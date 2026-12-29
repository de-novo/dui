//! Cache observations are private to the search. A response can change the
//! cascade without changing DOM evidence. Its absence also affects the result.
use dui_built_css::remote::{self, RemoteResource, RequestMode};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Resource {
    Stylesheet,
    Font,
}

type Response = Result<RemoteResource, String>;

impl Resource {
    fn policy(self) -> (u64, RequestMode) {
        match self {
            Self::Stylesheet => (remote::MAX_STYLESHEET_BYTES, RequestMode::NoCors),
            Self::Font => (remote::MAX_FONT_BYTES, RequestMode::Cors),
        }
    }

    fn cached(self, url: &str) -> Response {
        let (bound, mode) = self.policy();
        remote::replay_cached(url, bound, mode)
    }

    pub(super) fn read(self, url: &str, reads: Option<&mut CacheReads>) -> Response {
        let Some(reads) = reads else {
            let (bound, mode) = self.policy();
            return remote::fetch(url, bound, mode);
        };
        let response = self.cached(url);
        reads.record((self, url.to_owned()), fingerprint(&response));
        response
    }
}

// The cache reader has already verified the bytes. Bind the headers and
// provenance that can affect MIME, imports, fallback order or the saved model.
fn fingerprint(response: &Response) -> [u8; 32] {
    let facts = match response {
        Ok(entry) => serde_json::json!([
            entry.url,
            entry.final_url,
            entry.status,
            entry.content_type,
            entry.request_origin,
            entry.access_control_allow_origin,
            entry.sha256,
            entry.fetched_at,
        ]),
        Err(reason) => serde_json::json!([reason]),
    };
    Sha256::digest(facts.to_string().as_bytes()).into()
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CacheReads {
    entries: BTreeMap<(Resource, String), [u8; 32]>,
    changed: bool,
}

impl CacheReads {
    fn record(&mut self, key: (Resource, String), value: [u8; 32]) {
        if self
            .entries
            .insert(key, value)
            .is_some_and(|old| old != value)
        {
            self.changed = true;
        }
    }

    pub(crate) fn extend(&mut self, other: &Self) -> bool {
        self.changed |= other.changed;
        for (key, value) in &other.entries {
            self.record(key.clone(), *value);
        }
        !self.changed
    }

    pub(crate) fn covers(&self, other: &Self) -> bool {
        !self.changed
            && !other.changed
            && other
                .entries
                .iter()
                .all(|(key, observed)| self.entries.get(key) == Some(observed))
    }

    pub(crate) fn current(&self) -> bool {
        !self.changed
            && self
                .entries
                .iter()
                .all(|((kind, url), saved)| *saved == fingerprint(&kind.cached(url)))
    }

    pub(crate) fn bytes(&self) -> usize {
        self.entries.keys().map(|(_, url)| url.len() + 128).sum()
    }

    /// Preserve the identity of graphs without cached document inputs.
    pub(crate) fn update(&self, hash: &mut Sha256) {
        if self.entries.is_empty() {
            return;
        }
        hash.update(b"\0document-cache-v1\0");
        for ((kind, url), value) in &self.entries {
            hash.update([match kind {
                Resource::Stylesheet => 0,
                Resource::Font => 1,
            }]);
            hash.update((url.len() as u64).to_be_bytes());
            hash.update(url.as_bytes());
            hash.update(value);
        }
    }
}
