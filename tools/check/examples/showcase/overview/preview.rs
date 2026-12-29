//! Interpret the portable source preview as data. An archive cannot supply markup, URLs or
//! event handlers.
use serde_json::{Value, json};

const MAX_FRAMES: usize = 32;
const MAX_DEPTH: usize = 128;
const MAX_CONTROLS: usize = 16;

fn frame(raw: &Value, count: usize) -> Option<Value> {
    let next = raw["next"].as_array()?;
    // Each level holds the row or column that opened it and the items inside.
    let mut stack: Vec<(&str, Vec<Value>)> = vec![("", Vec::new())];
    let mut controls = 0;
    for token in raw["tokens"].as_array()? {
        let token = token.as_array()?;
        let at = |index: usize| token.get(index).unwrap_or(&Value::Null);
        let item = match at(0).as_str()? {
            kind @ ("row" | "column") => {
                if stack.len() > MAX_DEPTH {
                    return None;
                }
                stack.push((kind, Vec::new()));
                continue;
            }
            "end" => {
                if stack.len() < 2 {
                    return None;
                }
                let (kind, children) = stack.pop()?;
                json!({"kind":kind,"children":children})
            }
            "text" => json!({"kind":"text","text":at(1).as_str()?}),
            "switch" => {
                let control = controls;
                controls += 1;
                json!({
                    "kind": "switch",
                    "checked": at(1).as_bool()?,
                    "label": at(2).as_str()?,
                    "control": control,
                })
            }
            _ => return None,
        };
        stack.last_mut()?.1.push(item);
    }
    let [(_, items)] = &stack[..] else {
        return None;
    };
    let valid = controls == next.len()
        && controls <= MAX_CONTROLS
        && next
            .iter()
            .all(|index| index.as_u64().is_some_and(|index| index < count as u64));
    valid.then(|| json!({"items":items,"next":next}))
}

pub(super) fn decode(raw: &Value, entry: &str, screen: &str) -> Value {
    let failed = |status: &str, reason: &str| json!({"status":status,"reason":reason});
    if !(raw.is_object() || raw.is_array()) {
        return failed("missing", "missing-preview");
    }
    if let Some(status @ ("missing" | "stale" | "unsupported")) = raw["status"].as_str() {
        return failed(status, raw["reason"].as_str().unwrap_or(status));
    }
    let scene = &raw["scene"];
    let frames = scene["frames"].as_array();
    let Some(frames) = frames.filter(|frames| {
        raw["status"] == "ready"
            && scene["version"].as_f64() == Some(1.0)
            && (1..=MAX_FRAMES).contains(&frames.len())
    }) else {
        return failed("unsupported", "invalid-preview-format");
    };
    let digest = &raw["sourceSha256"];
    if !digest.as_str().is_some_and(crate::files::is_digest)
        || raw["screenId"] != screen
        || scene["entry"] != entry
        || scene["sourceSha256"] != *digest
    {
        return failed("stale", "source-identity-mismatch");
    }
    let decoded: Option<Vec<_>> = frames.iter().map(|raw| frame(raw, frames.len())).collect();
    match decoded {
        Some(frames) => json!({"status":"ready","frames":frames,"digest":digest}),
        None => failed("unsupported", "invalid-preview-frame"),
    }
}
