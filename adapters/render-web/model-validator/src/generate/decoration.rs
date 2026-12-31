//! Paint the frame beneath the text without resizing its containing box.
use super::{Result, Value, css};

fn length(value: &Value, basis: f64, auto: f64) -> Result<f64> {
    if value == "auto" {
        return Ok(auto);
    }
    let n = value["value"].as_f64().ok_or("missing decoration length")?;
    match value["unit"].as_str() {
        Some("percent") => Ok(n * basis / 100.),
        Some("px") => Ok(n),
        _ => Err(format!("unexpected decoration length {value}").into()),
    }
}

pub(super) fn layer(values: &Value) -> Result<String> {
    let shape = &values["decorationArea"]["clips"][0]["shape"];
    let border = values["borderWidth"]["value"].as_f64().unwrap_or_default();
    let frame = if values["boxSizing"]["value"] == "border-box" {
        0.
    } else {
        2. * border
    };
    let w = length(&values["width"], 0., 0.)? + frame;
    let h = length(&values["height"], 0., 0.)? + frame;
    let (x, y, width, height) = if let Some(rect) = shape.get("xywh") {
        (
            length(&rect["x"], w, 0.)?,
            length(&rect["y"], h, 0.)?,
            length(&rect["width"], w, 0.)?,
            length(&rect["height"], h, 0.)?,
        )
    } else {
        let inset = shape.get("inset");
        let edges = inset.unwrap_or(&shape["rect"]);
        let far = |edge: &Value, basis: f64| -> Result<f64> {
            if inset.is_some() {
                Ok(basis - length(edge, basis, 0.)?)
            } else {
                length(edge, basis, basis)
            }
        };
        let x = length(&edges["left"], w, 0.)?;
        let y = length(&edges["top"], h, 0.)?;
        (
            x,
            y,
            far(&edges["right"], w)? - x,
            far(&edges["bottom"], h)? - y,
        )
    };
    if width <= 0. || height <= 0. {
        return Ok(String::new());
    }
    let style = |p: &str, default: &str| values.get(p).map_or_else(|| Ok(default.to_owned()), css);
    Ok(format!(
        "<div style=\"position: absolute; z-index: -1; box-sizing: border-box; left: {}px; top: {}px; width: {width}px; height: {height}px; background-color: {}; border: {border}px {} {}; border-radius: {}\"></div>",
        x - border,
        y - border,
        style("background", "transparent")?,
        style("borderStyle", "none")?,
        style("borderColor", "currentcolor")?,
        style("borderRadius", "0")?
    ))
}
