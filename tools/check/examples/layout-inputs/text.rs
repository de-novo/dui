//! Deduplicate by all measured properties while retaining input order and source occurrences.
use super::{Path, Result, Serialize, fs, pretty};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Measurement {
    text: String,
    font_family: String,
    font_size: Value,
    font_weight: Value,
    font_style: String,
    letter_spacing: Value,
    line_height: Value,
    white_space: String,
}
#[derive(Serialize)]
struct Case {
    id: String,
    #[serde(flatten)]
    measurement: Measurement,
    sources: Vec<String>,
}
fn number(n: f64) -> Value {
    if n.is_finite() && n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        json!(n as i64)
    } else {
        json!(n)
    }
}
fn px(v: &Value) -> Option<Value> {
    let s = v.as_str()?.strip_suffix("px")?;
    let digits = s.strip_prefix('-').unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    Some(s.parse().map(number).unwrap_or(Value::Null))
}
fn weight(v: Option<&Value>) -> Value {
    match v {
        Some(Value::String(s)) => match s.as_str() {
            "bold" | "bolder" => json!(700),
            "lighter" => json!(300),
            _ if s.trim().is_empty() => json!(0),
            _ => s
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .map(number)
                .unwrap_or(json!(400)),
        },
        Some(Value::Null) => json!(0),
        Some(Value::Bool(b)) => json!(u8::from(*b)),
        _ => number(v.and_then(Value::as_f64).unwrap_or(400.0)),
    }
}
fn value(v: &Value, fallback: &str) -> String {
    match v {
        Value::Null => fallback.into(),
        Value::String(s) => s.clone(),
        Value::Bool(_) | Value::Number(_) => v.to_string(),
        Value::Array(items) => items
            .iter()
            .map(|item| value(item, ""))
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}
fn extract(element: &Value) -> Option<Measurement> {
    let rendered = match &element["rendered"] {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    };
    if !rendered {
        return None;
    }
    let own = value(&element["text"]["own"], "");
    let text = own
        .split(|ch: char| ch == '\u{feff}' || (ch.is_whitespace() && ch != '\u{85}'))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() {
        return None;
    }
    let style = &element["computed"];
    Some(Measurement {
        text,
        font_family: value(&style["fontFamily"], "sans-serif"),
        font_size: px(&style["fontSize"])?,
        font_weight: weight(style.get("fontWeight")),
        font_style: value(&style["fontStyle"], "normal"),
        letter_spacing: px(&style["letterSpacing"]).unwrap_or(json!(0)),
        line_height: if style["lineHeight"] == "normal" {
            json!("normal")
        } else {
            px(&style["lineHeight"]).unwrap_or(Value::Null)
        },
        white_space: value(&style["whiteSpace"], "normal"),
    })
}
pub(super) fn generate(out: &Path, inputs: &[String]) -> Result {
    let mut indexes = BTreeMap::new();
    let mut cases: Vec<Case> = Vec::new();
    for input in inputs {
        let oracle: Value = serde_json::from_slice(&fs::read(input)?)?;
        let file = Path::new(input)
            .file_name()
            .ok_or("expected input filename")?
            .to_string_lossy();
        let label = file.strip_suffix(".json").unwrap_or(&file);
        let elements = &oracle["elements"];
        if elements.is_null() {
            continue;
        }
        for item in elements
            .as_array()
            .ok_or("expected an elements array")?
            .iter()
            .filter_map(extract)
        {
            let key = serde_json::to_string(&item)?;
            let index = *indexes.entry(key).or_insert_with(|| {
                let index = cases.len();
                cases.push(Case {
                    id: format!("case-{index}"),
                    measurement: item,
                    sources: Vec::new(),
                });
                index
            });
            cases[index].sources.push(label.into());
        }
    }
    fs::write(out, pretty(&cases)?)?;
    eprintln!("text cases: {}", cases.len());
    Ok(())
}
#[test]
fn repeated_sources_preserve_order_and_whitespace_normalization() -> Result {
    let dir = tempfile::tempdir()?;
    let mut inputs = Vec::new();
    for name in ["second", "first"] {
        let path = dir.path().join(format!("{name}.json"));
        let a = json!({"rendered":true,"text":{"own":"   a\n\t b\u{feff}"},"computed":{"fontSize":"12px","fontWeight":"bolder","letterSpacing":"-.5px","lineHeight":"normal"}});
        let mut b = a.clone();
        b["computed"]["fontWeight"] = json!("lighter");
        fs::write(&path,json!({"elements":[a,a,b,{"rendered":false},{"rendered":true,"text":{"own":"missing size"}}]}).to_string())?;
        inputs.push(path.to_string_lossy().into_owned());
    }
    let out = dir.path().join("out");
    generate(&out, &inputs)?;
    let cases: Vec<Value> = serde_json::from_slice(&fs::read(out)?)?;
    assert_eq!(cases.len(), 2);
    assert_eq!(
        cases[0],
        json!({"id":"case-0","text":"a b","fontFamily":"sans-serif","fontSize":12,"fontWeight":700,"fontStyle":"normal","letterSpacing":-0.5,"lineHeight":"normal","whiteSpace":"normal","sources":["second","second","first","first"]})
    );
    assert_eq!(cases[1]["fontWeight"], 300);
    assert_eq!(cases[1]["id"], "case-1");
    Ok(())
}
#[test]
fn invalid_oracle_does_not_replace_an_existing_output() -> Result {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("input.json");
    let output = dir.path().join("cases.json");
    fs::write(&output, "previous")?;
    for input in ["{", r#"{"elements":false}"#] {
        fs::write(&file, input)?;
        assert!(generate(&output, &[file.to_string_lossy().into_owned()]).is_err());
        assert_eq!(fs::read_to_string(&output)?, "previous");
    }
    Ok(())
}
