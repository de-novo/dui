//! Background layers of the model in the text form of computed background values.

use super::{color, style::bare_length};
use crate::js::{self, items, number_or, number_text, truthy};
use regex::{Captures, Regex};
use serde_json::Value;
use std::sync::LazyLock;

fn rounded(value: f64, steps: f64) -> String {
    number_text(js::round(value * steps) / steps)
}

fn number(value: f64) -> String {
    rounded(value, 1000.)
}

fn alpha(value: f64) -> String {
    rounded(value, 100.)
}

fn color_text(value: &Value) -> Option<String> {
    let channels = color::parse(&js::text(value))?;
    let [r, g, b, _] = channels.map(|channel| number_text(js::round(channel * 255.)));
    Some(if channels[3] >= 0.999 {
        format!("rgb({r}, {g}, {b})")
    } else {
        format!("rgba({r}, {g}, {b}, {})", alpha(channels[3]))
    })
}

fn length(value: &Value, root: f64) -> Option<String> {
    if !truthy(value) {
        return None;
    }
    if value["unit"] == "percent" {
        let percent = number_or(&value["value"], f64::NAN);
        return Some(format!("{}%", number(percent)));
    }
    bare_length(value, root).map(|px| format!("{}px", number(px)))
}

fn axis(value: &Value, root: f64) -> String {
    if !truthy(value) {
        return "0%".into();
    }
    let alignment = format!("{}%", number(number_or(&value["alignment"], 0.) * 100.));
    match length(&value["offset"], root) {
        Some(offset) => format!("calc({alignment} + {offset})"),
        None => alignment,
    }
}

fn stop(value: &Value, root: f64) -> Option<String> {
    let mut parts = vec![color_text(&value["color"])?];
    parts.extend(
        ["start", "end"]
            .iter()
            .filter_map(|name| length(&value[name], root)),
    );
    Some(parts.join(" "))
}

fn is_centered(center: &Value) -> bool {
    ["x", "y"].iter().all(|name| {
        let axis = &center[name];
        (number_or(&axis["alignment"], 0.5) - 0.5).abs() < 0.001 && !truthy(&axis["offset"])
    })
}

fn paint(value: &Value, root: f64) -> Option<String> {
    let stops: Vec<_> = items(&value["stops"])
        .iter()
        .map(|value| stop(value, root))
        .collect::<Option<_>>()?;
    let stops = stops.join(", ");
    let center = &value["center"];
    let position = || format!("{} {}", axis(&center["x"], root), axis(&center["y"], root));
    let repeating = if truthy(&value["repeating"]) {
        "repeating-"
    } else {
        ""
    };
    match value["kind"].as_str()? {
        "solid" => {
            let color = color_text(&value["color"])?;
            Some(format!("linear-gradient({color}, {color})"))
        }
        "linearGradient" => {
            let angle = number_or(&value["angle"], 180.);
            let direction = if (angle - 180.).abs() < 0.001 {
                String::new()
            } else {
                format!("{}deg, ", number(angle))
            };
            Some(format!("{repeating}linear-gradient({direction}{stops})"))
        }
        "radialGradient" => {
            let shape = value["shape"].as_str().unwrap_or("ellipse");
            let extent = value["extent"].as_str().unwrap_or("farthestCorner");
            let default = extent == "farthestCorner" && shape == "ellipse" && is_centered(center);
            let prefix = if default {
                String::new()
            } else {
                format!("{shape} {} at {}, ", kebab(extent), position())
            };
            Some(format!("{repeating}radial-gradient({prefix}{stops})"))
        }
        "conicGradient" => {
            let angle = number(number_or(&value["fromAngle"], 0.));
            let center = position();
            Some(format!(
                "{repeating}conic-gradient(from {angle}deg at {center}, {stops})"
            ))
        }
        "image" => {
            let reference = &value["reference"];
            (reference["kind"] == "external")
                .then(|| format!("url(\"{}\")", js::text(&reference["url"])))
        }
        _ => None,
    }
}

fn kebab(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

fn size(value: &Value, root: f64) -> Option<String> {
    if !truthy(value) {
        return Some("auto".into());
    }
    match value["kind"].as_str()? {
        kind @ ("auto" | "cover" | "contain") => Some(kind.into()),
        "explicit" => {
            let side = |name: &str| {
                if truthy(&value[name]) {
                    length(&value[name], root)
                } else {
                    Some("auto".into())
                }
            };
            Some(format!("{} {}", side("width")?, side("height")?))
        }
        _ => None,
    }
}

/// The images on the first line and their sizes on the second. The model orders its layers
/// from the bottom up, CSS from the top down.
pub fn text(value: &Value, root: f64) -> Option<String> {
    let mut images = Vec::new();
    let mut sizes = Vec::new();
    for layer in value["layers"].as_array()?.iter().rev() {
        images.push(paint(&layer["paint"], root)?);
        sizes.push(size(&layer["size"], root)?);
    }
    if images.is_empty() {
        return Some("none\nauto".into());
    }
    Some(format!("{}\n{}", images.join(", "), sizes.join(", ")))
}

fn normalized(text: &str) -> String {
    static COLOR: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"(?i)rgba?\(([^)]*)\)").ok());
    let rounded_color = |found: &Captures<'_>| {
        let parts: Vec<_> = found[1]
            .split(',')
            .map(js::trim)
            .enumerate()
            .map(|(index, part)| match js::parse_float(part) {
                value if !value.is_finite() => part.to_owned(),
                value if index == 3 => alpha(value),
                value => number_text(js::round(value)),
            })
            .collect();
        let name = if parts.len() > 3 { "rgba" } else { "rgb" };
        format!("{name}({})", parts.join(","))
    };
    let text = match COLOR.as_ref() {
        Some(color) => color.replace_all(text, rounded_color),
        None => text.into(),
    };
    js::without_spaces(&text).to_lowercase()
}

pub fn matches(expected: &str, actual: &str) -> bool {
    // With no image layers there is nothing to size, so a computed background-size
    // has no rendered effect. Compare only the image list then, matching the
    // missing-layer check that ignores a Chrome `none` image.
    let no_image = |text: &str| normalized(text.split('\n').next().unwrap_or_default()) == "none";
    (no_image(expected) && no_image(actual)) || normalized(expected) == normalized(actual)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn layers_print_as_computed_backgrounds() {
        let px = |value: f64| json!({"value":value, "unit":"px"});
        let stops = json!([
            {"color":"#f00", "start":px(1.)},
            {"color":"rgba(0, 0, 0, 0)", "start":{"value":50, "unit":"percent"}, "end":px(2.5)},
        ]);
        let red = "rgb(255, 0, 0) 1px, rgba(0, 0, 0, 0) 50% 2.5px";
        let center = json!({"x":{"alignment":0.25, "offset":px(3.)}, "y":{"alignment":1}});
        for (paint, size, expected) in [
            (
                json!({"kind":"linearGradient", "stops":stops}),
                json!({"kind":"explicit", "width":px(20.)}),
                format!("linear-gradient({red})\n20px auto"),
            ),
            (
                json!({"kind":"linearGradient", "stops":stops, "angle":45.5, "repeating":true}),
                Value::Null,
                format!("repeating-linear-gradient(45.5deg, {red})\nauto"),
            ),
            (
                json!({"kind":"radialGradient", "stops":stops}),
                json!({"kind":"cover"}),
                format!("radial-gradient({red})\ncover"),
            ),
            (
                json!({"kind":"radialGradient", "stops":stops, "extent":"closestSide", "center":center}),
                Value::Null,
                format!(
                    "radial-gradient(ellipse closest-side at calc(25% + 3px) 100%, {red})\nauto"
                ),
            ),
            (
                json!({"kind":"conicGradient", "stops":stops}),
                Value::Null,
                format!("conic-gradient(from 0deg at 0% 0%, {red})\nauto"),
            ),
        ] {
            let layers = json!({"layers":[{"paint":paint, "size":size}]});
            assert_eq!(text(&layers, 16.), Some(expected));
        }
        let layers = json!({"layers":[
            {"paint":{"kind":"solid", "color":"#00f"}},
            {"paint":{"kind":"image", "reference":{"kind":"external", "url":"/a.png"}}},
        ]});
        let expected =
            "url(\"/a.png\"), linear-gradient(rgb(0, 0, 255), rgb(0, 0, 255))\nauto, auto";
        assert_eq!(text(&layers, 16.).as_deref(), Some(expected));
        assert_eq!(
            text(&json!({"layers":[]}), 16.).as_deref(),
            Some("none\nauto")
        );
        for paint in [
            json!({"kind":"image", "reference":{"kind":"asset"}}),
            json!({"kind":"linearGradient", "stops":[{"color":"var(--x)"}]}),
        ] {
            assert_eq!(text(&json!({"layers":[{"paint":paint}]}), 16.), None);
        }
    }

    #[test]
    fn patterns_ignore_spacing_and_the_size_of_no_image() {
        assert!(matches("none\nauto", "none\n20px 20px"));
        assert!(!matches("none\nauto", "url(a)\nauto"));
        assert!(matches(
            "linear-gradient(rgba(1, 2, 3, 0.5) 1px)\nauto",
            "linear-gradient(RGBA(1.2,2,3,0.501)  1px)\nauto",
        ));
        assert!(!matches("url(a)\nauto", "url(a)\ncover"));
    }
}
