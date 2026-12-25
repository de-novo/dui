//! A web fallback is a family of its own, using the same variable instances,
//! synthetic italic and font registration as an archived face.

use super::{Page, aliases, registry};
use dui_layout::font_matching::{WEB_MONO, WEB_MONO_FILE as PATH, packaged_family};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

const SHA: &str = "7d933841c1086c47dad91b2f249b1f8ecabce0d78469242e8bb52ef43cdc925b";

thread_local! {
    static FAILED: Cell<bool> = const { Cell::new(false) };
    static MONO: RefCell<Option<Rc<Page>>> = const { RefCell::new(None) };
}

pub(crate) fn alias() -> Option<String> {
    MONO.with(|page| {
        page.borrow()
            .as_ref()
            .map(|page| aliases::alias(&page.key, 0))
    })
}

pub(crate) fn loaded() -> bool {
    MONO.with(|page| page.borrow().is_some())
}

pub(crate) async fn load(read: &mut impl AsyncFnMut(&str, usize) -> Option<Vec<u8>>) {
    let ready = read(PATH, 256 * 1024).await.is_some_and(provide);
    FAILED.set(!ready && !loaded());
}

pub(super) fn missing(model: &Value) -> bool {
    FAILED.get() && needed(model)
}

pub(crate) fn provide(bytes: Vec<u8>) -> bool {
    if format!("{:x}", Sha256::digest(&bytes)) != SHA {
        return false;
    }
    let model = json!({"documentStyle":{"fontFaces":[{
        "family": WEB_MONO, "screenEvidence":{"status":"applies"},
        "sources":[{"kind":"asset","path":PATH,"asset":format!("asset-{SHA}.ttf"),
                    "sha256":SHA,"bytes":bytes.len()}]
    }]}});
    let bytes: Arc<[u8]> = bytes.into();
    let page = registry::page(&model, &mut |_| Some(bytes.clone()))
        .filter(|page| page.families.iter().any(|family| !family.failed()));
    let ready = page.is_some();
    if ready {
        MONO.with(|cell| cell.replace(page));
        super::resolve::forget();
    }
    ready
}

fn stack(value: &Value) -> bool {
    (value["kind"] == "keyword"
        && value["value"]
            .as_str()
            .is_some_and(|s| packaged_family(s) == WEB_MONO))
        || value.get("resolved").is_some_and(stack)
}

/// Inspect all declarations, including inactive themes, viewport variants,
/// resolved tokens and marker styles. Never inspect a page's raw CSS or text.
pub(crate) fn needed(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(needed),
        Value::Object(object) => {
            if object.contains_key("symbol") {
                return false;
            }
            if aliases::names_families(object) {
                return stack(&value["value"]);
            }
            object.get("family").is_some_and(stack) || object.values().any(needed)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_in_inactive_styles_and_resolved_tokens() {
        let list = json!({"kind":"keyword","value":"ui-monospace, Menlo, monospace"});
        assert!(needed(&json!({"variants":[{"property":"fontFamily",
            "value":{"kind":"token","resolved":list}}]})));
        assert!(needed(&json!({"marker":{"family":list}})));
        assert!(!needed(&json!({"property":"content","value":list})));
        assert!(!needed(
            &json!({"property":"fontFamily","value":{"kind":"keyword","value":"ui-sans-serif, Inter"}})
        ));
    }

    #[test]
    fn the_packaged_file_is_checked_and_resolves_as_a_variable_face() {
        assert!(!provide(vec![0; 12]));
        assert!(provide(
            include_bytes!("../../fonts/RobotoMono.ttf").to_vec()
        ));
        let page = MONO.with(|cell| cell.take()).expect("page");
        let file = page.families[0].faces[0].file.as_ref().expect("mono");
        assert!(file.has('a') && file.axis(b"wght").is_some());
    }
}
