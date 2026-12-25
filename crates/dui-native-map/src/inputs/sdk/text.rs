use super::{dp, keyword, length, percent, scalar, tidy};
use serde_json::{Value as V, json};

// NSUnderlineStyle selects at most one line and one dash pattern.
// byWord affects placement only. A pattern alone draws nothing.
fn decoration(kind: &str, v: &V, o: &V) -> Option<V> {
    let mut line = None;
    let mut pattern = None;
    if v.as_f64() != Some(0.) {
        for name in v.as_array().map_or(std::slice::from_ref(v), Vec::as_slice) {
            let name = name.as_str()?;
            match name {
                "byWord" => {}
                "single" | "thick" | "double" if line.is_none() => line = Some(name),
                "patternDot" if pattern.is_none() => pattern = Some("dotted"),
                "patternDash" if pattern.is_none() => pattern = Some("dashed"),
                _ => return None,
            }
        }
    }
    let word = match (line, pattern) {
        (Some("double"), Some(_)) => return None,
        (None, _) if kind == "underlineLine" => "none",
        (None, _) => "solid",
        (Some(_), _) if kind == "underlineLine" => o["line"].as_str()?,
        (Some("double"), None) => "double",
        (Some(_), p) => p.unwrap_or("solid"),
    };
    Some(keyword(word.into()))
}

// AttributedString.LineHeight specifies a factor or an exact height.
// The other named multiples and leading increases have no documented scale.
fn line_height(v: &V, tag: Option<&str>) -> Option<V> {
    if v == "variable" {
        return Some(keyword("normal".into()));
    }
    if tag != Some("lineHeight") || v.as_object()?.len() != 1 {
        return None;
    }
    if let Some(factor) = scalar(&v["multiple"]).filter(|f| *f >= 0.) {
        return Some(json!({"kind":"number","value":factor}));
    }
    let exact = &v["exact"];
    let height = exact["value"].as_f64()?;
    (exact["unit"] == "dp" && height >= 0.).then(|| length(dp(height)))
}

pub(super) fn read(kind: &str, v: &V, o: &V, tag: Option<&str>) -> Option<V> {
    match kind {
        "underlineLine" | "underlineStyle" => return decoration(kind, v, o),
        "appleLineHeight" => return line_height(v, tag),
        _ => {}
    }
    let n = v.as_f64()?;
    Some(match kind {
        "lineHeightFactor" if n > 0. => json!({"kind":"number","value":n}),
        "lineHeightFactor" => keyword("none".into()),
        "exponent" if n.abs() < 10. => json!({"kind":"number","value":tidy(n.exp())}),
        // Measured on macOS 26.5 across three families at 10 to 400 points.
        "scriptSteps" if n.fract() == 0. => length(percent(n * 0.4)),
        "strokePercent" => length(json!({"value":tidy(n.abs()/100.),"unit":"em"})),
        "strokeOnly" if n > 0. => json!({"kind":"color","value":"#00000000"}),
        "strokeOnly" => keyword("currentcolor".into()),
        _ => return None,
    })
}
