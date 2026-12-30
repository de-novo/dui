//! The CSS text of single model values, written from the CSS specifications on its own.
//! Nothing here reads the adapter.
use serde_json::{Map, Value};

/// The winning values of an element.
pub type Values = Map<String, Value>;

pub const FONT_SCALE: f64 = 1.5;

/// A number as JavaScript writes it.
pub fn js(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else if value.abs() < 1e-6 {
        format!("{value:e}")
    } else {
        value.to_string()
    }
}

/// The text of a string or number, `undefined` for anything else.
pub fn text(value: &Value) -> String {
    match (value.as_str(), value.as_f64()) {
        (Some(text), _) => text.to_owned(),
        (None, Some(number)) => js(number),
        (None, None) => "undefined".to_owned(),
    }
}

/// The amount of a number or length, `NaN` where it has none.
pub fn amount(value: &Value) -> f64 {
    value["value"].as_f64().unwrap_or(f64::NAN)
}

pub fn is(value: Option<&Value>, kind: &str) -> bool {
    value.is_some_and(|value| value["kind"] == kind)
}

/// The word of a keyword value.
pub fn word(value: Option<&Value>) -> Option<&str> {
    value
        .filter(|value| value["kind"] == "keyword")?
        .get("value")?
        .as_str()
}

/// The declared pixels of a length.
pub fn pixels(value: Option<&Value>) -> Option<f64> {
    value
        .filter(|value| value["kind"] == "length" && value["unit"] == "px")
        .map(amount)
}

/// `borderTopWidth` as `border-top-width`.
pub fn kebab(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for letter in name.chars() {
        if letter.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(letter.to_ascii_lowercase());
    }
    out
}

pub fn length_css(value: &Value) -> String {
    let amount = amount(value);
    match value["unit"].as_str().unwrap_or("undefined") {
        "percent" => format!("{}%", js(amount)),
        "dp" => format!("{}px", js(amount)),
        "sp" => format!("{}px", js(amount * FONT_SCALE)),
        unit => format!("{}{unit}", js(amount)),
    }
}

/// The text of a scalar value: a length, clamp, number, colour or keyword.
pub fn scalar(value: Option<&Value>) -> Option<String> {
    let value = value?;
    match value["kind"].as_str()? {
        "length" => Some(length_css(value)),
        "clamp" => Some(format!(
            "clamp({}, {}, {})",
            length_css(&value["min"]),
            length_css(&value["preferred"]),
            length_css(&value["max"])
        )),
        "number" | "color" | "keyword" => Some(text(&value["value"])),
        _ => None,
    }
}

/// `alignment` of the free space plus an offset, as a CSS position writes an axis.
fn axis_css(axis: &Value) -> String {
    let alignment = axis["alignment"].as_f64().unwrap_or(0.0) * 100.0;
    let Some(offset) = axis.get("offset").map(length_css) else {
        return format!("{}%", js(alignment));
    };
    if alignment == 0.0 {
        return offset;
    }
    match offset.strip_prefix('-').filter(|_| alignment == 100.0) {
        Some(inset) => format!("calc(100% - {inset})"),
        None => format!("calc({}% + {offset})", js(alignment)),
    }
}

pub fn position_css(position: &Value) -> String {
    format!("{} {}", axis_css(&position["x"]), axis_css(&position["y"]))
}

/// A `filters` list as the Filter Effects 1 functions of the same names (§13), in list order:
/// amounts are fractions, `hueRotate` turns by degrees, and `dropShadow` without a colour is
/// `currentcolor`. `None` for a function CSS does not have.
pub fn filters_css(value: &Value) -> Option<String> {
    let mut parts = Vec::new();
    for operation in value["operations"].as_array()? {
        parts.push(match operation["kind"].as_str()? {
            "blur" => format!("blur({})", length_css(&operation["radius"])),
            "hueRotate" => format!("hue-rotate({}deg)", text(&operation["degrees"])),
            "dropShadow" => {
                let color = operation["color"].as_str().unwrap_or("currentcolor");
                let lengths = ["x", "y", "blur"]
                    .into_iter()
                    .filter_map(|part| operation.get(part).map(length_css));
                let parts: Vec<String> = [color.to_owned()].into_iter().chain(lengths).collect();
                format!("drop-shadow({})", parts.join(" "))
            }
            name => format!("{name}({})", js(operation["amount"].as_f64()?)),
        });
    }
    Some(if parts.is_empty() {
        "none".to_owned()
    } else {
        parts.join(" ")
    })
}

/// A gradient paint as CSS.
pub fn gradient_css(paint: &Value) -> Option<String> {
    let mut stops = Vec::new();
    for stop in paint["stops"].as_array()? {
        let places = ["start", "end"]
            .into_iter()
            .filter_map(|place| stop.get(place).map(length_css));
        let parts: Vec<String> = [text(&stop["color"])].into_iter().chain(places).collect();
        stops.push(parts.join(" "));
    }
    let stops = stops.join(", ");
    let prefix = if paint["repeating"] == true {
        "repeating-"
    } else {
        ""
    };
    match paint["kind"].as_str()? {
        "linearGradient" => Some(format!(
            "{prefix}linear-gradient({}deg, {stops})",
            text(&paint["angle"])
        )),
        _ => None,
    }
}
