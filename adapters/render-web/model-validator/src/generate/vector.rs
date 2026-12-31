//! SVG attributes, paint keywords and resource references for src/cell-rows/vector.ts.
use super::{Result, VECTOR, Value, css, css_name, word};

pub(super) fn attributes(node: &Value, values: &Value) -> String {
    let mut attrs = String::new();
    if let Some(rect) = values["vectorViewBox"]["clips"][0]["shape"].get("xywh") {
        let parts = ["x", "y", "width", "height"].map(|key| rect[key]["value"].to_string());
        attrs.push_str(&format!(" viewBox=\"{}\"", parts.join(" ")));
    }
    if let Some(props) = node["props"].as_object() {
        for (key, v) in props {
            let value = &v["value"];
            let text = value
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| value.to_string());
            attrs.push_str(&format!(" {key}=\"{text}\""));
        }
    }
    attrs
}

pub(super) fn scope(node: &Value, html: &mut String, suffix: &str) {
    if let Some(id) = node["props"]["id"]["value"].as_str() {
        for (prefix, end) in [("id=\"", "\""), ("url(#", ")"), ("href=\"#", "\"")] {
            *html = html.replace(
                &format!("{prefix}{id}{end}"),
                &format!("{prefix}{id}-{suffix}{end}"),
            );
        }
    }
    for child in node["children"].as_array().into_iter().flatten() {
        scope(child, html, suffix);
    }
}

pub(super) fn write(p: &str, v: &Value, all: &Value, out: &mut Vec<String>) -> Result<()> {
    let name = match p {
        "vectorViewBox" => return Ok(()),
        "fillPaint" => "fill",
        "strokePaint" => "stroke",
        "transform" => "transform",
        "transformOriginX" | "transformOriginY" => "transform-origin",
        _ => word(&VECTOR["rows"][p]["css"]),
    };
    let raw = v["value"].as_str().unwrap_or_default();
    let value = match p {
        "transform" => format!("rotate({}deg)", v["operations"][0]["rotate"]["degrees"]),
        "transformOriginX" | "transformOriginY" => format!(
            "{} {}",
            css(&all["transformOriginX"])?,
            css(&all["transformOriginY"])?
        ),
        "transformReferenceBox" => css_name(raw),
        "pathData" if v["kind"] == "clipShape" => {
            let items = v["clips"][0]["shape"]["path"]["segments"]
                .as_array()
                .ok_or("missing path")?;
            let data = items
                .iter()
                .map(|s| {
                    if s["kind"] == "close" {
                        "Z".to_owned()
                    } else {
                        let cmd = if s["kind"] == "move" { "M" } else { "L" };
                        format!("{cmd} {} {}", s["x"], s["y"])
                    }
                })
                .collect::<Vec<_>>();
            format!("path(\"{}\")", data.join(" "))
        }
        "pathMarkerStart" | "pathMarkerMid" | "pathMarkerEnd" if raw != "none" => {
            format!("url({raw})")
        }
        _ if v["kind"] == "number" => v["value"].to_string(),
        _ => match raw {
            "fixed" => "non-scaling-stroke".into(),
            "scaled" => "none".into(),
            "speed" => "optimizeSpeed".into(),
            "crisp" => "crispEdges".into(),
            "precise" => "geometricPrecision".into(),
            "text-bottom" => "text-after-edge".into(),
            "text-top" => "text-before-edge".into(),
            "srgb" => "sRGB".into(),
            "linear-rgb" | "linear-srgb" => "linearRGB".into(),
            _ => css(v)?,
        },
    };
    out.push(format!("{name}: {value}"));
    Ok(())
}
