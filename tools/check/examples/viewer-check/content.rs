//! The viewer's text and tap-target rules use the captured rectangles and text only.
use regex::RegexSet;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn text(node: &Value) -> &str {
    node["text"]
        .as_str()
        .unwrap_or_default()
        .trim_matches(|ch: char| ch == '\u{feff}' || (ch.is_whitespace() && ch != '\u{85}'))
}

fn prefix(value: &str) -> String {
    // Keep the original 120 UTF-16 code unit limit, also for supplementary characters.
    String::from_utf16_lossy(&value.encode_utf16().take(120).collect::<Vec<_>>())
}

pub(super) fn audit(
    input: &Value,
    tree: &[Value],
    findings: &mut Vec<Value>,
) -> Result<(), String> {
    let rules = &input["designSpec"]["content"];
    let paths = rules["localPath"]
        .as_array()
        .ok_or("missing localPath patterns")?
        .iter()
        .map(|value| value.as_str().ok_or("invalid localPath pattern"))
        .collect::<Result<Vec<_>, _>>()?;
    let patterns = RegexSet::new(paths).map_err(|err| err.to_string())?;
    let phone_width = rules["tapTarget"]["maxViewportWidth"]
        .as_f64()
        .ok_or("missing maximum viewport width")?;
    let minimum = rules["tapTarget"]["minSize"]
        .as_f64()
        .ok_or("missing minimum target size")?;
    let on_phone = input["width"]
        .as_f64()
        .is_some_and(|width| width <= phone_width);
    let parent_lengths: BTreeMap<_, _> = tree
        .iter()
        .filter_map(|node| Some((node["id"].as_str()?, text(node).encode_utf16().count())))
        .collect();

    for node in tree {
        let label = text(node);
        if !label.is_empty() && patterns.is_match(label) {
            findings.push(json!({
                "rule":"local-path","severity":"error","nodeId":node["id"],"rect":node["rect"],
                "summary":"A local build or checkout path is shown to users",
                "measured":prefix(label),"expected":"a project-relative source path",
            }));
        }
        let interactive = matches!(node["tag"].as_str(), Some("a" | "button"))
            || matches!(node["role"].as_str(), Some("link" | "button"));
        if !on_phone || !interactive {
            continue;
        }
        // The inline exception compares the parent sentence with the link text.
        if node["parentId"]
            .as_str()
            .and_then(|id| parent_lengths.get(id))
            .is_some_and(|length| *length > label.encode_utf16().count() + 10)
        {
            continue;
        }
        let rect = &node["rect"];
        let width = rect["width"].as_f64().unwrap_or_default();
        let height = rect["height"].as_f64().unwrap_or_default();
        if width > 0.0 && height > 0.0 && (width < minimum || height < minimum) {
            findings.push(json!({
                "rule":"tap-target","severity":"error","nodeId":node["id"],"rect":rect,
                "summary":"Tap target is smaller than 24 × 24 CSS px on a phone",
                "measured":format!("{width} × {height}"),
                "expected":format!("≥ {minimum} × {minimum}"),
                "specRef":"WCAG 2.2 SC 2.5.8",
            }));
        }
    }
    Ok(())
}
