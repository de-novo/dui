//! Pages in the dark color scheme (CSS Color Adjust 1 §2.2): the canvas and the initial
//! text color follow the scheme of the root element.

use crate::document::{model_root, proven_document_color_scheme};
use crate::{RenderEnv, condition_applies};
use serde_json::Value;

/// `Canvas` and `CanvasText` of a dark page as Chrome draws them.
pub(crate) const CANVAS: u32 = 0x121212ff;
pub(crate) const TEXT: u32 = 0xffffffff;

/// Whether the page is drawn dark.
pub(crate) fn is_dark(model: &Value, env: &RenderEnv) -> bool {
    model_root(model)
        .and_then(|root| root_color_scheme(root, env))
        .unwrap_or_else(|| proven_document_color_scheme(model) == Some("dark"))
}

/// Whether the root element itself asks for the dark scheme, which also colors the canvas
/// (CSS Color Adjust 1 §2.2). `None` when it says nothing.
fn root_color_scheme(root: &Value, env: &RenderEnv) -> Option<bool> {
    let words = root
        .get("style")?
        .as_array()?
        .iter()
        .rev()
        .find(|own| {
            own.get("property").and_then(Value::as_str) == Some("colorScheme")
                && condition_applies(own.get("when"), env)
        })?
        .pointer("/value/value")?
        .as_str()?;
    let has = |scheme: &str| words.split(' ').any(|word| word == scheme);
    match (has("light"), has("dark")) {
        (true, true) => Some(env.color_scheme == "dark"),
        (light, dark) => (light || dark).then_some(dark),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::env;
    use serde_json::json;

    #[test]
    fn the_scheme_of_the_root_colors_the_page() {
        // CSS Color Adjust 1 §2.2: the canvas follows the root element. `light dark` is what
        // the reader prefers, and `normal` is no choice.
        let page = |scheme: &str| {
            json!({"components": [{"id": "c", "root": {"kind": "element", "id": "r", "tag": "div",
                "style": [{"property": "colorScheme",
                    "value": {"kind": "keyword", "value": scheme}}], "children": []}}]})
        };
        let mut dark = env();
        dark.color_scheme = "dark".to_owned();
        for (scheme, light_reader, dark_reader) in [
            ("dark", true, true),
            ("light", false, false),
            ("light dark", false, true),
            ("normal", false, false),
        ] {
            let page = page(scheme);
            assert_eq!(is_dark(&page, &env()), light_reader, "{scheme}");
            assert_eq!(is_dark(&page, &dark), dark_reader, "{scheme}");
        }
    }
}
