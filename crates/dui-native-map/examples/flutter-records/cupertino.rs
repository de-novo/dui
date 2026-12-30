//! Replace only measured lines. Handwritten widget parts and states keep their layout.
use serde_json::{Value as V, json};

const SOURCE: &str = "rules/controls/measured/flutter.v1.json (scripts/platforms/flutter-host, flutter test): CupertinoColors, the inks of CupertinoCheckbox and CupertinoRadio, and the places of the wheels";

fn version(source: &str) -> Result<String, String> {
    for (i, s) in source.match_indices("Flutter ") {
        let tail = &source[i + s.len()..];
        let mut parts = tail.split('.');
        let (Some(a), Some(b), Some(c)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let c = &c[..c.bytes().take_while(u8::is_ascii_digit).count()];
        if [a, b, c]
            .iter()
            .all(|v| !v.is_empty() && v.bytes().all(|x| x.is_ascii_digit()))
        {
            return Ok(format!("Flutter {a}.{b}.{c}"));
        }
    }
    Err(format!("no Flutter version in: {source}"))
}

fn insert(
    lines: &mut Vec<String>,
    marker: &str,
    key: &str,
    value: &str,
    error: &str,
) -> Result<(), String> {
    let at = lines.iter().position(|s| s == marker).ok_or(error)? + 1;
    let line = format!("{key}{},", json!(value));
    if lines.get(at).is_some_and(|s| s.starts_with(key)) {
        lines[at] = line
    } else {
        lines.insert(at, line)
    }
    Ok(())
}

fn compact(entry: &V) -> String {
    let priority = ["light", "dark", "source", "author"];
    let mut fields: Vec<_> = entry.as_object().expect("color token").iter().collect();
    fields.sort_by_key(|(k, _)| {
        priority
            .iter()
            .position(|p| p == k)
            .unwrap_or(priority.len())
    });
    let pairs = fields
        .into_iter()
        .map(|(key, value)| format!("{}: {value}", json!(key)))
        .collect::<Vec<_>>();
    format!("{{{}}}", pairs.join(", "))
}

pub fn rewrite(text: &str, measured: &V) -> Result<String, String> {
    let table: V = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut lines: Vec<_> = text.split('\n').map(String::from).collect();
    let system = version(measured["source"].as_str().unwrap_or("undefined"))?;
    insert(
        &mut lines,
        "  \"look\": \"cupertino\",",
        "  \"system\": ",
        &system,
        "no look line",
    )?;
    insert(
        &mut lines,
        "  \"sources\": {",
        "    \"measured\": ",
        SOURCE,
        "no sources block",
    )?;
    let start = lines
        .iter()
        .position(|s| s == "  \"colors\": {")
        .ok_or("no colors block")?
        + 1;
    let count = lines[start..]
        .iter()
        .position(|s| s == "  },")
        .ok_or("no colors block")?;
    let block = &mut lines[start..start + count];
    for (token, entry) in table["colors"].as_object().ok_or("no colors block")? {
        let mut next = entry.clone();
        if entry["source"] == "colors"
            && let Some(color) = measured["colors"].get(token).filter(|v| !v.is_null())
        {
            for scheme in ["light", "dark"] {
                next[scheme] = color[scheme].clone()
            }
        } else if matches!(token.as_str(), "checkFill" | "checkMark") {
            next["source"] = json!("measured");
            let layer = if token == "checkFill" { "fill" } else { "mark" };
            for scheme in ["light", "dark"] {
                if layer == "fill" && scheme == "light" {
                    continue;
                }
                let name = "checkbox-cupertino-checked";
                let ink =
                    &measured["cases"][name]["scenes"][scheme]["measured"]["inks"]["box"][layer];
                if ink.as_str().is_none_or(str::is_empty) {
                    return Err(format!("{name} {scheme}: no box {layer} ink measured"));
                }
                next[scheme] = ink.clone();
            }
        } else {
            continue;
        }
        let prefix = format!("    {}: ", json!(token));
        let mut matches: Vec<_> = block
            .iter_mut()
            .filter(|s| {
                s.strip_prefix(&prefix).is_some_and(|v| {
                    v.starts_with('{') && v.strip_suffix(',').unwrap_or(v).ends_with('}')
                })
            })
            .collect();
        if matches.len() != 1 {
            return Err(format!("{token}: {} lines match", matches.len()));
        }
        let suffix = if matches[0].ends_with(',') { "," } else { "" };
        *matches[0] = format!("{prefix}{}{suffix}", compact(&next));
    }
    let result = lines.join("\n");
    serde_json::from_str::<V>(&result).map_err(|e| e.to_string())?;
    Ok(result)
}
