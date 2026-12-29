//! Give a Chrome page the clock, randomness and language of the browserless executor.
use crate::{Result, chrome::Page, command, files, repository};
use serde_json::{Value, json};
use std::{env, process::Command, time::Duration};

// The page script consists of the executor's own JavaScript functions, which only a JavaScript
// host can print. This entry point transfers that text and the executor's constants.
const HOST: &str = r#"
const [script, inputs] = await Promise.all(process.argv.slice(1).map((file) => import(file)));
process.stdout.write(JSON.stringify({
  source: script.buildChromeDeterminismScript({ locale: "en-US" }),
  schemaVersion: inputs.determinismSchemaVersion,
  fixedNow: inputs.defaultNow,
  seed: inputs.defaultSeed,
  timezone: inputs.defaultTimezone,
}));
"#;

pub(crate) struct Inputs {
    script: String,
    record: Value,
}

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

pub(crate) fn load() -> Result<Inputs> {
    let root = repository().canonicalize()?;
    let module = |path: &str| {
        url::Url::from_file_path(root.join(path))
            .map(String::from)
            .map_err(|()| format!("Unsupported path {path}"))
    };
    let mut host: Value = serde_json::from_str(&command::output(
        Command::new("node")
            .args(["--input-type=module", "--eval", HOST])
            .arg(module("scripts/chrome-determinism-script.mts")?)
            .arg(module("adapters/browserless-execute/determinism.mts")?),
        Duration::from_secs(60),
        4 * 1024 * 1024,
    )?)?;
    let script = host["source"]
        .as_str()
        .ok_or("Missing page inputs")?
        .to_owned();
    let record = host.as_object_mut().ok_or("Missing page inputs")?;
    record.remove("source");
    record.insert("locale".into(), "en-US".into());
    record.insert("acceptLanguage".into(), "en-US".into());
    Ok(Inputs {
        script,
        record: host,
    })
}

impl Inputs {
    /// Applies the inputs before a navigation and returns what the page received.
    pub(crate) fn apply(&self, page: &mut Page) -> Result<Value> {
        let mut record = self.record.clone();
        if let Some(language) = page.evaluate("navigator.language")?.as_str()
            && !language.trim().is_empty()
        {
            let baseline =
                repository().join("crates/dui-css/rules/browser-chromium-ua-baseline.v1.json");
            record["uiLanguage"] = language.trim().into();
            if let Some(sizes) = font_minimums(&files::json(&baseline)?, env::consts::OS, language)
            {
                record["fontMinimums"] = sizes;
            }
        }
        page.call("Network.enable", json!({}))?;
        page.call(
            "Network.setExtraHTTPHeaders",
            json!({"headers":{"Accept-Language":record["acceptLanguage"]}}),
        )?;
        page.call(
            "Emulation.setLocaleOverride",
            json!({"locale":record["locale"]}),
        )?;
        page.call(
            "Emulation.setTimezoneOverride",
            json!({"timezoneId":record["timezone"]}),
        )?;
        page.call(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({"source":self.script}),
        )?;
        Ok(record)
    }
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
