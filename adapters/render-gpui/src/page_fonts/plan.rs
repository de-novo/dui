//! The page's own faces as the model declares them, read into what loading and matching
//! need: the descriptors, the `src` entries a browser would try in order, and the reason for
//! every face or entry a browser would not use.

use super::descriptors::FaceRanges;
use crate::font_files::Metrics;
use dui_core::source_model::{font_format_supported, font_tech_supported};
use serde_json::Value;

/// A `src` entry a browser would try.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Source {
    /// An archived font file, by asset name.
    Asset(String),
    /// An installed font, by full or PostScript name.
    Local(String),
}

/// One applicable `@font-face` rule.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlannedFace {
    pub family: String,
    pub ranges: FaceRanges,
    /// Whether the rule declares `font-weight`. Without it a variable font's weight axis
    /// follows the text's weight, as in Chrome.
    pub weight_declared: bool,
    pub sources: Vec<Source>,
    /// Why `src` entries before the usable ones were passed over.
    pub skipped: Vec<String>,
    /// Whether a browser would have used one of the skipped entries: the archive lacks it.
    pub skipped_gap: bool,
    pub metrics: Metrics,
    pub features: Vec<(String, u32)>,
    pub variations: Vec<([u8; 4], f32)>,
}

/// A face that cannot take part, with the reason.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Refused {
    pub family: String,
    pub reason: String,
    /// Whether a browser would have used the face: the archive or the model lacks evidence a
    /// browser has.
    pub gap: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Plan {
    /// The usable faces in cascade order.
    pub faces: Vec<PlannedFace>,
    pub refused: Vec<Refused>,
}

/// Read the faces of `model` (`documentStyle.fontFaces`).
pub(crate) fn plan(model: &Value) -> Plan {
    let mut faces: Vec<(u64, &Value)> = model["documentStyle"]["fontFaces"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(at, face)| (face["order"].as_u64().unwrap_or(at as u64), face))
        .collect();
    faces.sort_by_key(|(order, _)| *order);
    let mut plan = Plan::default();
    for (_, face) in faces {
        let family = face["family"].as_str().unwrap_or_default().to_owned();
        match planned(face, &family) {
            Ok(Some(planned)) => plan.faces.push(planned),
            // A face behind media that does not match is no face of this screen.
            Ok(None) => {}
            Err((reason, gap)) => plan.refused.push(Refused {
                family,
                reason,
                gap,
            }),
        }
    }
    plan
}

/// The face of one rule, `None` when it is no face of this screen, or why it takes no part
/// and whether a browser would have used it.
fn planned(face: &Value, family: &str) -> Result<Option<PlannedFace>, (String, bool)> {
    let evidence = &face["screenEvidence"];
    match evidence["status"].as_str() {
        Some("applies") => {}
        Some("does-not-apply") => return Ok(None),
        _ => {
            let why = evidence["reason"].as_str().unwrap_or("it was not proven");
            return Err((
                format!("whether the face applies to the screen is unknown: {why}"),
                true,
            ));
        }
    }
    if family.is_empty() {
        return Err(("the rule has no font-family".to_owned(), false));
    }
    if face["display"]
        .as_str()
        .is_some_and(|display| display.trim().eq_ignore_ascii_case("optional"))
    {
        // Chrome 161 keeps the fallback for the life of a page whose optional face was not
        // ready when the text was first drawn, as on a first visit; only a cached face draws.
        return Err((OPTIONAL.to_owned(), false));
    }
    let invalid = |reason: String| (reason, false);
    let text = |name: &str| face[name].as_str();
    let ranges = FaceRanges::parse(
        text("weight"),
        text("stretch"),
        text("style"),
        text("unicodeRange"),
    )
    .map_err(invalid)?;
    let settings = &face["settings"];
    let setting = |name: &str| settings[name].as_str();
    let (sources, skipped, skipped_gap) = sources(
        face["sources"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default(),
    );
    if sources.is_empty() {
        return Err((skipped.join("; "), skipped_gap));
    }
    Ok(Some(PlannedFace {
        family: family.to_owned(),
        ranges,
        weight_declared: text("weight").is_some_and(|weight| !weight.eq_ignore_ascii_case("auto")),
        sources,
        skipped,
        skipped_gap,
        metrics: Metrics {
            size_adjust: percentage(setting("sizeAdjust"), "size-adjust").map_err(invalid)?,
            ascent: percentage(setting("ascentOverride"), "ascent-override").map_err(invalid)?,
            descent: percentage(setting("descentOverride"), "descent-override").map_err(invalid)?,
            line_gap: percentage(setting("lineGapOverride"), "line-gap-override")
                .map_err(invalid)?,
        },
        features: features(setting("featureSettings")).map_err(invalid)?,
        variations: variations(setting("variationSettings")).map_err(invalid)?,
    }))
}

const OPTIONAL: &str = "font-display: optional: Chrome 161 draws the fallback on a first visit, \
     when the face is not ready at the first paint, and keeps it after the face loads; a \
     visit with the face cached draws the face";

/// The entries a browser would try, and why the others are passed over (CSS Fonts 4 §4.3:
/// an entry with a `format()` or `tech()` the browser does not support is skipped).
fn sources(entries: &[Value]) -> (Vec<Source>, Vec<String>, bool) {
    let mut usable = Vec::new();
    let mut skipped = Vec::new();
    let mut gap = false;
    for entry in entries {
        let label = entry["url"]
            .as_str()
            .or(entry["path"].as_str())
            .or(entry["name"].as_str())
            .unwrap_or_default();
        if let Some(format) = entry["format"]
            .as_str()
            .filter(|format| !font_format_supported(format))
        {
            skipped.push(format!(
                "{label}: format(\"{format}\") is not a format browsers load"
            ));
            continue;
        }
        let techs = entry["tech"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str);
        if let Some(tech) = techs.into_iter().find(|tech| !font_tech_supported(tech)) {
            skipped.push(format!(
                "{label}: tech({tech}) is not a technology browsers load"
            ));
            continue;
        }
        match (
            entry["kind"].as_str(),
            entry["asset"].as_str(),
            entry["name"].as_str(),
        ) {
            (Some("local"), _, Some(name)) => usable.push(Source::Local(name.to_owned())),
            (Some("asset" | "external"), Some(asset), _) => {
                usable.push(Source::Asset(asset.to_owned()))
            }
            (Some("external"), None, _) => {
                gap = true;
                skipped.push(format!(
                    "{label}: the remote font was not fetched, so the archive has no bytes for it"
                ));
            }
            _ => {
                gap = true;
                skipped.push(format!(
                    "{label}: the source is not one the archive can hold"
                ));
            }
        }
    }
    (usable, skipped, gap)
}

/// A `<percentage>` descriptor as a fraction; `normal` is `None`.
fn percentage(text: Option<&str>, name: &str) -> Result<Option<f64>, String> {
    let Some(text) = text.map(str::trim) else {
        return Ok(None);
    };
    if text.eq_ignore_ascii_case("normal") {
        return Ok(None);
    }
    text.strip_suffix('%')
        .and_then(|number| number.trim().parse::<f64>().ok())
        .filter(|value| *value >= 0.0)
        .map(|value| Some(value / 100.0))
        .ok_or_else(|| format!("{name}: \"{text}\" is not a percentage"))
}

/// `font-feature-settings`: quoted four-letter tags with an optional value, `on` or `off`.
pub(crate) fn features(text: Option<&str>) -> Result<Vec<(String, u32)>, String> {
    tagged(text, "font-feature-settings", |value| match value {
        None | Some("on") => Some(1),
        Some("off") => Some(0),
        Some(number) => number.parse().ok(),
    })
}

/// `font-variation-settings`: quoted four-letter axis tags, each with a number.
pub(crate) fn variations(text: Option<&str>) -> Result<Vec<([u8; 4], f32)>, String> {
    let list = tagged(text, "font-variation-settings", |value| {
        value?.parse::<f32>().ok()
    })?;
    Ok(list
        .into_iter()
        .filter_map(|(tag, value)| Some((tag.as_bytes().try_into().ok()?, value)))
        .collect())
}

fn tagged<T>(
    text: Option<&str>,
    name: &str,
    value: impl Fn(Option<&str>) -> Option<T>,
) -> Result<Vec<(String, T)>, String> {
    let Some(text) = text
        .map(str::trim)
        .filter(|text| !text.eq_ignore_ascii_case("normal"))
    else {
        return Ok(Vec::new());
    };
    text.split(',')
        .map(|part| {
            let invalid = || format!("{name}: \"{}\" is not a tag setting", part.trim());
            let part = part.trim();
            let quote = part
                .chars()
                .next()
                .filter(|ch| matches!(ch, '"' | '\''))
                .ok_or_else(invalid)?;
            let rest = &part[1..];
            let end = rest.find(quote).ok_or_else(invalid)?;
            let tag = &rest[..end];
            if tag.len() != 4 || !tag.bytes().all(|byte| (0x20..=0x7e).contains(&byte)) {
                return Err(invalid());
            }
            let argument = rest[end + 1..].trim();
            let argument = (!argument.is_empty()).then_some(argument);
            Ok((tag.to_owned(), value(argument).ok_or_else(invalid)?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn face(order: u64, family: &str, extra: Value) -> Value {
        let mut face = json!({
            "id": format!("a.css#font-face-{order}"),
            "order": order,
            "family": family,
            "screenEvidence": {"status": "applies"},
            "sources": [{"kind": "asset", "path": "a.ttf", "asset": "asset-a.ttf", "sha256": "a", "bytes": 1}],
        });
        if let (Some(face), Some(extra)) = (face.as_object_mut(), extra.as_object()) {
            face.extend(extra.clone());
        }
        face
    }

    #[test]
    fn faces_keep_cascade_order_and_their_settings() {
        let model = json!({"documentStyle": {"fontFaces": [
            face(1, "Late", json!({})),
            face(0, "Brand", json!({"weight": "300 700", "settings": {
                "sizeAdjust": "110%", "ascentOverride": "normal", "lineGapOverride": "0%",
                "featureSettings": "\"ss01\", \"liga\" off", "variationSettings": "'wght' 650"
            }})),
        ]}});
        let plan = plan(&model);
        assert!(plan.refused.is_empty(), "{:?}", plan.refused);
        let brand = &plan.faces[0];
        assert_eq!(
            (brand.family.as_str(), plan.faces[1].family.as_str()),
            ("Brand", "Late")
        );
        assert!(brand.weight_declared && !plan.faces[1].weight_declared);
        assert_eq!(brand.metrics.size_adjust, Some(1.1));
        assert_eq!(
            (brand.metrics.ascent, brand.metrics.line_gap),
            (None, Some(0.0))
        );
        assert_eq!(
            brand.features,
            vec![("ss01".to_owned(), 1), ("liga".to_owned(), 0)]
        );
        assert_eq!(brand.variations, vec![(*b"wght", 650.0)]);
    }

    #[test]
    fn entries_a_browser_skips_are_named() {
        let sources = json!([
            {"kind": "asset", "path": "a.eot", "asset": "asset-a.ttf", "sha256": "a", "bytes": 1, "format": "embedded-opentype"},
            {"kind": "asset", "path": "b.ttf", "asset": "asset-b.ttf", "sha256": "b", "bytes": 1, "tech": ["color-svg"]},
            {"kind": "external", "url": "https://x.test/c.woff2"},
            {"kind": "local", "name": "Brand Sans"},
            {"kind": "asset", "path": "d.ttf", "asset": "asset-d.ttf", "sha256": "d", "bytes": 1, "format": "truetype"},
        ]);
        let plan = plan(
            &json!({"documentStyle": {"fontFaces": [face(0, "B", json!({"sources": sources}))]}}),
        );
        let face = &plan.faces[0];
        assert_eq!(
            face.sources,
            vec![
                Source::Local("Brand Sans".to_owned()),
                Source::Asset("asset-d.ttf".to_owned())
            ]
        );
        assert_eq!(face.skipped.len(), 3);
        assert!(face.skipped[2].contains("not fetched"));
    }

    #[test]
    fn faces_that_cannot_take_part_say_why() {
        let model = json!({"documentStyle": {"fontFaces": [
            face(0, "Unknown", json!({"screenEvidence": {"status": "unknown", "reason": "media"}})),
            face(1, "Print", json!({"screenEvidence": {"status": "does-not-apply"}})),
            face(2, "Heavy", json!({"weight": "heavy"})),
            face(3, "Svg", json!({"sources": [{"kind": "asset", "path": "a.svg", "asset": "asset-a.ttf", "format": "svg"}]})),
        ]}});
        let plan = plan(&model);
        assert!(plan.faces.is_empty());
        let reasons: Vec<_> = plan
            .refused
            .iter()
            .map(|refused| refused.family.as_str())
            .collect();
        assert_eq!(reasons, ["Unknown", "Heavy", "Svg"]);
        assert!(plan.refused[2].reason.contains("format(\"svg\")"));
    }
}
