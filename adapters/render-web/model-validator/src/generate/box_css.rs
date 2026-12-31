//! CSS written by the box rows, including properties composed from several values.
use super::{BOXES, Result, Value, css, css_name, word};

pub(super) fn factor(unit: &str) -> Option<f64> {
    Some(match unit {
        "px" | "dp" => 1.,
        "sp" => 1.5,
        "pt" => 4. / 3.,
        "rem" => 16.,
        "em" => 20.,
        _ => return None,
    })
}
fn shadow(all: &Value) -> Option<String> {
    if all["elevationLight"]["value"]
        .as_str()
        .is_some_and(|s| s != "levels")
    {
        return None;
    }
    let value = &all["elevation"];
    let height = value["value"].as_f64()? * factor(value["unit"].as_str()?)?;
    let levels = [
        (1, 1, 2, 1, 3, 1),
        (3, 1, 2, 2, 6, 2),
        (6, 1, 3, 4, 8, 3),
        (8, 2, 3, 6, 10, 4),
        (12, 4, 4, 8, 12, 6),
    ];
    let (_, ky, kb, y, b, s) = levels
        .into_iter()
        .find(|(h, ..)| (height - f64::from(*h)).abs() < 0.001)?;
    let mix = |p: &str, n: u32| {
        format!(
            "color-mix(in srgb, {} {n}%, transparent)",
            all[p]["value"].as_str().unwrap_or("#000000")
        )
    };
    Some(format!(
        "box-shadow: 0px {y}px {b}px {s}px {}, 0px {ky}px {kb}px 0px {}",
        mix("elevationAmbientColor", 15),
        mix("elevationSpotColor", 30)
    ))
}

fn length(v: &Value) -> String {
    format!(
        "{}{}",
        v["value"],
        if v["unit"] == "percent" {
            "%"
        } else {
            word(&v["unit"])
        }
    )
}
pub(super) fn shape(v: &Value) -> Result<String> {
    if v["kind"] == "keyword" {
        return css(v);
    }
    let s = &v["clips"][0]["shape"];
    for name in ["inset", "rect", "xywh"] {
        if let Some(r) = s.get(name) {
            let sides = if name == "xywh" {
                ["x", "y", "width", "height"]
            } else {
                ["top", "right", "bottom", "left"]
            };
            let mut parts = sides.map(|k| length(&r[k])).join(" ");
            if let Some(round) = r.get("round") {
                parts.push_str(" round ");
                parts.push_str(
                    &["topLeft", "topRight", "bottomRight", "bottomLeft"]
                        .map(|k| length(&round[k]["x"]))
                        .join(" "),
                );
            }
            return Ok(format!("{name}({parts})"));
        }
    }
    if let Some(c) = s.get("circle") {
        let mut radius = length(&c["radius"]);
        if let Some(center) = c.get("center") {
            let xy = ["x", "y"].map(|a| {
                format!(
                    "{}%",
                    center[a]["alignment"].as_f64().unwrap_or_default() * 100.
                )
            });
            radius.push_str(&format!(" at {}", xy.join(" ")));
        }
        return Ok(format!("circle({radius})"));
    }
    if let Some(e) = s.get("ellipse") {
        return Ok(format!(
            "ellipse({} {})",
            length(&e["radiusX"]),
            length(&e["radiusY"])
        ));
    }
    if let Some(poly) = s.get("polygon") {
        let points = poly["points"]
            .as_array()
            .ok_or("missing points")?
            .iter()
            .map(|pt| format!("{} {}", length(&pt["x"]), length(&pt["y"])))
            .collect::<Vec<_>>();
        return Ok(format!(
            "polygon({}, {})",
            word(&poly["fillRule"]),
            points.join(", ")
        ));
    }
    if let Some(b) = s["box"].as_str() {
        return Ok(css_name(b));
    }
    Err(format!("unsupported fixture shape {s}").into())
}

fn nine_slice(prefix: &str, v: &Value, out: &mut Vec<String>) {
    let stops = v["source"]["stops"]
        .as_array()
        .expect("gradient stops")
        .iter()
        .map(|s| word(&s["color"]))
        .collect::<Vec<_>>();
    out.push(format!(
        "{prefix}-source: linear-gradient({}deg, {})",
        v["source"]["angle"],
        stops.join(", ")
    ));
    for part in ["slice", "width", "outset"] {
        let values = ["top", "right", "bottom", "left"].map(|side| {
            let n = &v[part][side];
            n.as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| n.to_string())
        });
        let fill = if part == "slice" && v["fill"] == true {
            " fill"
        } else {
            ""
        };
        out.push(format!("{prefix}-{part}: {}{fill}", values.join(" ")));
    }
    out.push(format!(
        "{prefix}-repeat: {} {}",
        word(&v["repeat"]["x"]),
        word(&v["repeat"]["y"])
    ));
}

pub(super) fn write(p: &str, v: &Value, all: &Value, out: &mut Vec<String>) -> Result<()> {
    if p.starts_with("elevation") {
        out.extend(shadow(all));
        return Ok(());
    }
    let mut name = match p {
        "marginStart" => "margin-inline-start".into(),
        "paddingStart" => "padding-inline-start".into(),
        "paddingEnd" => "padding-inline-end".into(),
        _ => BOXES["rows"][p]["css"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| css_name(p)),
    };
    let value = match p {
        "borderImage" | "maskBorder" if v["kind"] == "nineSlice" => {
            nine_slice(&name, v, out);
            return Ok(());
        }
        "reflection" if v["kind"] == "reflection" => {
            format!("{} {}", word(&v["direction"]), length(&v["offset"]))
        }
        "reflection" => "initial".into(),
        "boxShape" => shape(v)?,
        "overflowClipMargin" | "overflowClipBox" => {
            let b = all["overflowClipBox"]["value"]
                .as_str()
                .unwrap_or("padding-box");
            let m = all
                .get("overflowClipMargin")
                .map(css)
                .transpose()?
                .unwrap_or_else(|| "0px".into());
            format!("{b} {m}")
        }
        _ if p.starts_with("corner") => {
            name = css_name(p);
            if v["kind"] == "number" {
                format!("superellipse({})", v["value"])
            } else {
                css(v)?
            }
        }
        _ if p.ends_with("RadiusY") => {
            let horizontal = &p[..p.len() - 1];
            name = css_name(horizontal);
            let x = all
                .get(horizontal)
                .or_else(|| all.get("borderRadius"))
                .map(css)
                .transpose()?
                .unwrap_or_else(|| "0px".into());
            if v["value"] == "auto" {
                x
            } else {
                format!("{x} {}", css(v)?)
            }
        }
        _ if v["kind"] == "tracks" => v["tracks"]
            .as_array()
            .ok_or("missing tracks")?
            .iter()
            .map(length)
            .collect::<Vec<_>>()
            .join(" "),
        _ if v["kind"] == "number" => v["value"].to_string(),
        _ => css(v)?,
    };
    out.push(format!("{name}: {value}"));
    Ok(())
}
