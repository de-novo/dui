//! File API §8.3. A revoked name cannot be opened again. A read already
//! acquired by XMLHttpRequest stays valid. Keep no Blob handles or bytes.
use std::collections::BTreeSet;

#[derive(Default)]
pub struct RevokedUrls(BTreeSet<String>);

impl RevokedUrls {
    /// Only successful removals from the bounded object URL store reach here.
    pub fn removed(&mut self, name: String) {
        self.0.insert(name);
    }

    pub fn contains(&self, url: &str) -> bool {
        self.0
            .contains(url.split_once('#').map_or(url, |(name, _)| name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_removed_names_match_and_resolution_ignores_fragments() {
        let mut urls = RevokedUrls::default();
        let name = "blob:https://example.test/a";
        assert!(!urls.contains(name));
        urls.removed(name.to_owned());
        assert!(urls.contains(name));
        assert!(urls.contains(&format!("{name}#fragment")));
        assert!(!urls.contains(&format!("{name}?other")));
        assert!(!urls.contains("blob:https://example.test/b"));
        assert!(!RevokedUrls::default().contains(name));
    }
}
