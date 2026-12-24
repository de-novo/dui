//! The font files a page names with `@font-face`, read from the archive's siblings like its
//! images, and handed to the page fonts before any card is laid out.

use super::images::Cache;
use serde_json::Value;

/// Read every archived font file `document` names from beside the archive at `base`, but none
/// that an earlier picture brought.
/// A file that is missing or whose bytes do not have the digest of its name is left out;
/// the page-font report then names its face as not loaded.
pub(super) async fn load(
    document: &Value,
    base: &str,
    cache: &mut Cache,
    read: &mut impl AsyncFnMut(&str, usize) -> Option<Vec<u8>>,
) {
    for name in crate::page_fonts::font_assets(document) {
        if crate::page_fonts::provided(&name) {
            continue;
        }
        if let Some(bytes) = cache.fetch(base, &name, read).await {
            crate::page_fonts::provide_font_file(name, bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sha2::{Digest, Sha256};

    #[test]
    fn only_font_files_with_their_digest_are_given_to_the_page() {
        let bytes = b"wOF2 not really a font".to_vec();
        let good = format!("asset-{:x}.woff2", Sha256::digest(&bytes));
        let bad = format!("asset-{}.woff2", "0".repeat(64));
        let source = |asset: &str| json!({"kind": "asset", "asset": asset});
        let document = json!({"documentStyle": {"fontFaces": [
            {"family": "A", "screenEvidence": {"status": "applies"}, "sources": [source(&good)]},
            {"family": "B", "screenEvidence": {"status": "applies"}, "sources": [source(&bad)]},
        ]}});
        let mut cache = Cache::default();
        let mut asked = Vec::new();
        gpui::block_on(load(&document, "dir/", &mut cache, &mut async |path, _| {
            asked.push(path.to_owned());
            Some(bytes.clone())
        }));
        asked.sort();
        assert_eq!(asked, [format!("dir/{bad}"), format!("dir/{good}")]);
        assert!(crate::page_fonts::provided(&good));
        assert!(!crate::page_fonts::provided(&bad));
        asked.clear();
        gpui::block_on(load(
            &document,
            "dir/",
            &mut Cache::default(),
            &mut async |path, _| {
                asked.push(path.to_owned());
                None
            },
        ));
        assert_eq!(
            asked,
            [format!("dir/{bad}")],
            "the other one is here already"
        );
    }
}
