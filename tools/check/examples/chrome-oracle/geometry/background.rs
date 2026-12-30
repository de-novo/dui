//! Compare background layers after CSS list repetition, retaining the original values.
use super::{Value, js, json};
use crate::audit::color;

fn layers(text: &str) -> Vec<&str> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    text.split(|c| {
        let split = quote.is_none() && depth == 0 && c == ',';
        if let Some(q) = quote {
            if c == q && !escaped {
                quote = None;
            }
        } else {
            match c {
                '"' | '\'' => quote = Some(c),
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        escaped = c == '\\';
        split
    })
    .map(js::trim)
    .filter(|s| !s.is_empty())
    .collect()
}

fn normalize(key: &str, text: &str) -> String {
    let text = js::collapse(text).to_lowercase();
    match key {
        "position" => text
            .split(' ')
            .map(|s| if s == "0px" { "0%" } else { s })
            .collect::<Vec<_>>()
            .join(" "),
        "repeat" | "size"
            if let Some((a, b)) = text.split_once(' ')
                && a == b =>
        {
            a.to_owned()
        }
        _ => text,
    }
}

fn channels(text: &str) -> Option<color::Color> {
    let name = js::trim(text).split_once('(')?.0.to_ascii_lowercase();
    matches!(name.as_str(), "rgb" | "rgba" | "oklch" | "color").then(|| color::parse(text))?
}

pub fn compare(renderer: &Value, oracle: &Value) -> Option<Value> {
    if renderer["rendererPlaceholder"] == true {
        return Some(json!({
            "comparable": false,
            "reason": super::fallback(&renderer["rendererPlaceholderReason"],"renderer placeholder")
        }));
    }
    let (a, b) = (&renderer["background"], &oracle["computed"]);
    if !js::truthy(a) || !js::truthy(b) {
        return None;
    }
    if let Some(reason) = a["gap"].as_str() {
        return Some(json!({"comparable": false, "reason": reason}));
    }
    let mut details = json!({});
    let mut mismatches = Vec::new();
    let count = layers(&js::text(&a["image"]))
        .len()
        .max(layers(&js::text(&b["backgroundImage"])).len())
        .max(1);
    for (key, property) in [
        ("image", "backgroundImage"),
        ("size", "backgroundSize"),
        ("position", "backgroundPosition"),
        ("repeat", "backgroundRepeat"),
        ("origin", "backgroundOrigin"),
        ("clip", "backgroundClip"),
    ] {
        // A background read from the model has only what the model says.
        if a["source"] == "model" && a[key].is_null() {
            continue;
        }
        let parts = |value: &Value| {
            layers(value.as_str().unwrap_or_default())
                .into_iter()
                .cycle()
                .take(count)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let actual = parts(&a[key]);
        let expected = parts(&b[property]);
        let equal = actual
            .iter()
            .map(|s| normalize(key, s))
            .eq(expected.iter().map(|s| normalize(key, s)));
        details[key] = json!({"actual": actual, "expected": expected, "equal": equal});
        if !equal {
            mismatches.push(key);
        }
    }
    let left = js::text(&a["color"]);
    let right = js::text(&b["backgroundColor"]);
    let equal = normalize("color", &left) == normalize("color", &right)
        || channels(&left)
            .zip(channels(&right))
            .is_some_and(|(l, r)| l.iter().zip(r).all(|(x, y)| ((x - y) * 255.).abs() <= 2.5));
    details["color"] = json!({"equal": equal});
    if let Some(v) = a.get("color") {
        details["color"]["actual"] = v.clone();
    }
    if let Some(v) = b.get("backgroundColor") {
        details["color"]["expected"] = v.clone();
    }
    if !equal {
        mismatches.push("color");
    }
    Some(json!({"equal": mismatches.is_empty(), "mismatches": mismatches, "details": details}))
}
