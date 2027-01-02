use crate::{Result, inputs};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const USAGE: &str = "usage: cargo run --locked -p dui-check --example capture-chrome-reference -- --capture (--url URL | --html FILE [--root DIR]) --out FILE [--width PX] [--height PX] [--color-scheme light|dark] [--fixed-now MS] [--seed UINT32] [--locale TAG] [--timezone IANA] [--accept-language TAG] [--ui-language TAG] [--font-hard-px PX --font-logical-px PX] [--settle-ms MS]";
const BASELINE: &str =
    include_str!("../../../../crates/dui-css/rules/browser-chromium-ua-baseline.v1.json");

pub struct Options {
    pub url: Option<String>,
    pub html: Option<String>,
    pub root: Option<String>,
    pub out: String,
    pub width: i64,
    pub height: i64,
    pub scheme: &'static str,
    pub settle: i64,
    pub language: Option<String>,
    pub determinism: Value,
}

fn integer(s: &str, key: &str) -> Result<i64> {
    let raw = s.trim();
    // Node's Number accepts prefixed integer seeds as well as decimal notation.
    let radix = match raw.as_bytes() {
        [b'0', b'x' | b'X', ..] => Some(16),
        [b'0', b'b' | b'B', ..] => Some(2),
        [b'0', b'o' | b'O', ..] => Some(8),
        _ => None,
    };
    let number = if raw.is_empty() {
        Some(0.0)
    } else if let Some(base) = radix {
        u64::from_str_radix(&raw[2..], base).ok().map(|v| v as f64)
    } else {
        raw.parse::<f64>().ok()
    };
    number
        .filter(|v| v.fract() == 0.0 && v.abs() <= 9_007_199_254_740_991.0)
        .map(|v| v as i64)
        .ok_or_else(|| format!("--{key} must be an integer, got {s}").into())
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self> {
        let mut flags = BTreeMap::new();
        let mut capture = false;
        while let Some(arg) = args.next() {
            if arg == "--capture" {
                capture = true;
                continue;
            }
            let (name, value) = match arg.split_once('=') {
                Some((name, v)) => (name, Some(v.to_owned())),
                None => (arg.as_str(), None),
            };
            let key = name
                .strip_prefix("--")
                .ok_or_else(|| format!("unexpected argument {name}"))?;
            if !matches!(
                key,
                "url"
                    | "html"
                    | "root"
                    | "out"
                    | "width"
                    | "height"
                    | "color-scheme"
                    | "fixed-now"
                    | "seed"
                    | "locale"
                    | "timezone"
                    | "accept-language"
                    | "ui-language"
                    | "font-hard-px"
                    | "font-logical-px"
                    | "settle-ms"
            ) {
                return Err(format!("unknown option {name}").into());
            }
            let value = value
                .or_else(|| args.next().filter(|v| !v.starts_with("--")))
                .ok_or_else(|| format!("missing value for {name}"))?;
            flags.insert(key.to_owned(), value);
        }
        let path = |key: &str| flags.get(key).filter(|s| !s.is_empty()).cloned();
        let url = path("url");
        let html = path("html");
        if !capture || (url.is_none() && html.is_none()) {
            return Err(USAGE.into());
        }
        let out = path("out").ok_or(USAGE)?;
        let num = |key: &str| flags.get(key).map(|s| integer(s, key)).transpose();
        let tag = |key: &str| flags.get(key).map(|s| s.trim()).filter(|s| !s.is_empty());
        let locale = tag("locale").unwrap_or("en-US");
        let mut determinism = json!({
            "schemaVersion":1,"fixedNow":num("fixed-now")?.unwrap_or(inputs::dui_epoch() as i64),
            "seed":num("seed")?.map(|n|n as u32).unwrap_or_else(|| inputs::dui_default_seed()),
            "locale":locale,"timezone":tag("timezone").unwrap_or("UTC"),
            "acceptLanguage":tag("accept-language").unwrap_or(locale)
        });
        match (num("font-hard-px")?, num("font-logical-px")?) {
            (Some(h), Some(l)) if h >= 0 && l >= 0 => {
                determinism["fontMinimums"] = json!({"hardPx":h,"logicalPx":l})
            }
            (None, None) | (Some(_), Some(_)) => {}
            _ => return Err("Pass both --font-hard-px and --font-logical-px together".into()),
        }
        Ok(Self {
            url,
            html,
            root: path("root"),
            out,
            width: num("width")?.unwrap_or(1440),
            height: num("height")?.unwrap_or(920),
            settle: num("settle-ms")?.unwrap_or(200),
            scheme: if tag("color-scheme") == Some("dark") {
                "dark"
            } else {
                "light"
            },
            language: tag("ui-language").map(str::to_owned),
            determinism,
        })
    }
}

pub fn baseline() -> Result<Value> {
    Ok(serde_json::from_str(BASELINE)?)
}

pub fn minimums(platform: &str, language: &str) -> Result<Option<Value>> {
    let data = &baseline()?["fontSizeMinimums"];
    let mut defaults = data["platformDefaults"][platform].clone();
    if !defaults.is_object() {
        return Ok(None);
    }
    let primary = language
        .trim()
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let logical = &data["uiLanguageLogicalOverridesPx"][primary];
    if logical.is_u64() {
        defaults["logicalPx"] = logical.clone();
    }
    Ok(Some(defaults))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(s: &str) -> Result<Options> {
        Options::parse(s.split_whitespace().map(str::to_owned))
    }
    #[test]
    fn explicit_capture_required() {
        for args in ["--html x --out y", "--capture --url x", "--capture --out x"] {
            assert_eq!(parse(args).err().expect("usage").to_string(), USAGE);
        }
        for flag in [
            "--width 1.1",
            "--seed 9007199254740992",
            "--font-hard-px 2",
            "--height",
            "--unknown a",
        ] {
            assert!(parse(&format!("--capture --url x --out y {flag}")).is_err());
        }
    }
    #[test]
    fn defaults_and_overrides() -> Result {
        let defaults = parse("--capture --html a --out b")?;
        assert_eq!(
            (
                defaults.width,
                defaults.height,
                defaults.settle,
                defaults.scheme
            ),
            (1440, 920, 200, "light")
        );
        assert_eq!(defaults.determinism["fixedNow"], 1_735_689_600_000_i64);
        assert_eq!(defaults.determinism["seed"], 0x762762);
        assert_eq!(integer("0x762762", "seed")?, 0x762762);
        let custom = parse(
            "--capture --url=x --out y --seed=-1 --locale ko-KR --font-hard-px 2 --font-logical-px 9 --color-scheme dark",
        )?;
        assert_eq!(custom.determinism["seed"], u32::MAX);
        assert_eq!(custom.determinism["acceptLanguage"], "ko-KR");
        assert_eq!(
            custom.determinism["fontMinimums"],
            json!({"hardPx":2,"logicalPx":9})
        );
        assert_eq!(custom.scheme, "dark");
        assert_eq!(
            minimums("linux", "KO_kr")?,
            Some(json!({"hardPx":0,"logicalPx":10}))
        );
        for (platform, language, size) in [
            ("linux", "en-US", 6),
            ("macos", "en-US", 9),
            ("macos", "ko", 10),
        ] {
            let sizes = json!({"hardPx":0,"logicalPx":size});
            assert_eq!(minimums(platform, language)?, Some(sizes));
        }
        assert_eq!(minimums("other", "ko")?, None);
        Ok(())
    }
}
