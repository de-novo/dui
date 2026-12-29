//! Give a Chrome page the clock, randomness and language of the browserless executor.
use crate::{Result, chrome::Page, files, repository};
use serde_json::{Value, json};
use std::env;

#[path = "page_script.rs"]
mod page_script;
use page_script::inputs;

/// Chrome's own minimum font sizes for an operating system and a browser language. The language
/// of a document does not select them.
fn font_minimums(baseline: &Value, platform: &str, language: &str) -> Option<Value> {
    let sizes = &baseline["fontSizeMinimums"];
    let defaults = &sizes["platformDefaults"][platform];
    let hard = defaults["hardPx"].as_u64()?;
    let mut logical = defaults["logicalPx"].as_u64()?;
    let primary = language.trim().split(['-', '_']).next().unwrap_or("");
    let overrides = sizes["uiLanguageLogicalOverridesPx"].as_object();
    for (key, size) in overrides.into_iter().flatten() {
        if !primary.is_empty()
            && key.eq_ignore_ascii_case(primary)
            && let Some(size) = size.as_u64()
        {
            logical = size;
        }
    }
    Some(json!({"hardPx":hard,"logicalPx":logical}))
}

/// Applies the inputs before a navigation and returns what the page received.
pub(crate) fn apply(page: &mut Page) -> Result<Value> {
    let mut record = json!({
        "schemaVersion": 1,
        "fixedNow": inputs::dui_epoch() as i64,
        "seed": inputs::dui_default_seed(),
        "timezone": "UTC",
        "locale": "en-US",
        "acceptLanguage": "en-US",
    });
    if let Some(language) = page.evaluate("navigator.language")?.as_str()
        && !language.trim().is_empty()
    {
        let baseline =
            repository().join("crates/dui-css/rules/browser-chromium-ua-baseline.v1.json");
        record["uiLanguage"] = language.trim().into();
        if let Some(sizes) = font_minimums(&files::json(&baseline)?, env::consts::OS, language) {
            record["fontMinimums"] = sizes;
        }
    }
    page_script::apply(page, &record)?;
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::font_minimums;
    use serde_json::json;

    #[test]
    fn the_browser_language_selects_the_logical_minimum() {
        let baseline = json!({"fontSizeMinimums":{
            "platformDefaults":{"linux":{"hardPx":0,"logicalPx":6}},
            "uiLanguageLogicalOverridesPx":{"ko":10}
        }});
        let sizes = |platform, language| font_minimums(&baseline, platform, language);
        assert_eq!(
            sizes("linux", "en-US"),
            Some(json!({"hardPx":0,"logicalPx":6}))
        );
        for language in ["ko", "KO_kr", " ko-KR "] {
            assert_eq!(
                sizes("linux", language),
                Some(json!({"hardPx":0,"logicalPx":10}))
            );
        }
        assert_eq!(sizes("plan9", "en"), None);
    }
}
