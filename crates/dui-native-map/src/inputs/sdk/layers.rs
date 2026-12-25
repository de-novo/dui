//! Layer geometry depends on assignment order. For properties made of
//! independent parts, only the last assignment to each part is effective.
use super::{
    ElementInputs, Shadow, bytes, dp, filters, keyword, length, only, percent, points, scalar, tidy,
};
use crate::{FactValue as F, drawing};
use serde_json::{Value as V, json};
use std::collections::BTreeMap;

fn write(property: &str, value: V) -> V {
    json!({"property":property,"value":value})
}

fn flipped(f: &V) -> bool {
    f["platform"] == "iOS" || f["yAxis"] == "down"
}

type Parts = BTreeMap<String, V>;

pub(crate) fn group(kind: &str, entries: &[F], element: &ElementInputs) -> Option<Vec<V>> {
    let mut parts = Parts::new();
    let mut frame = Frame::default();
    for entry in entries {
        let name = entry.at("rule").string("part")?;
        let fact = entry.at("fact").to_json();
        if kind == "layerFrame" {
            frame.apply(name, &fact)?;
        } else {
            parts.insert(name.into(), fact);
        }
    }
    match kind {
        "layerFrame" => frame.writes(crate::inputs::constraints::placed(element)),
        "paragraphIndent" => indent(&parts),
        "layerGradient" => gradient(&parts),
        "layerShadow" => shadow(&parts, element),
        _ => super::effects::group(
            kind,
            &parts,
            entries
                .iter()
                .rev()
                .find_map(|e| e.at("fact").string("direction")),
        ),
    }
}

fn indent(parts: &Parts) -> Option<Vec<V>> {
    let read = |key: &str| parts.get(key).map_or(Some(0.), points);
    let (first, head, tail) = (read("first")?, read("head")?, read("tail")?);
    if first < 0. || head < 0. || tail > 0. {
        return None;
    }
    Some(vec![
        write("textIndent", length(dp(first - head))),
        write("paddingStart", length(dp(head))),
        write("paddingEnd", length(dp(-tail + 0.))),
    ])
}

fn pair(v: &V, read: fn(&V) -> Option<f64>) -> Option<[f64; 2]> {
    only(v, &["x", "y"])?;
    Some([read(&v["x"])?, read(&v["y"])?])
}

fn gradient(parts: &Parts) -> Option<Vec<V>> {
    let value = |key: &str| parts.get(key).map(|v| &v["value"]);
    if value("type").is_some_and(|t| t != "axial") {
        return None;
    }
    let point = |key: &str, y: f64| {
        let [x, y] = value(key).map_or(Some([0.5, y]), |v| pair(v, scalar))?;
        Some(json!({"x":x,"y":y}))
    };
    let gradient = json!({"colors":value("colors")?,"stops":value("locations"),"begin":point("startPoint",0.)?,"end":point("endPoint",1.)?});
    Some(vec![write("fillLayers", drawing::unit_gradient(gradient)?)])
}

// CALayer defaults to opaque black ink, no opacity, (0, -3) and a 3pt radius.
// A layer masking to its bounds hides the shadow even with nonzero opacity.
fn shadow(parts: &Parts, element: &ElementInputs) -> Option<Vec<V>> {
    let opacity = parts.get("opacity").map_or(Some(0.), scalar)?;
    let sigma = parts.get("radius").map_or(Some(3.), points)?;
    let color = parts
        .get("color")
        .map_or(Some([0, 0, 0, 255]), |f| bytes(&f["value"]))?;
    let clips = parts
        .get("clips")
        .map_or(Some(false), |f| f["value"].as_bool())?;
    let offset = if let Some(f) = parts.get("offset") {
        if f.get("unit").is_some() {
            return None;
        }
        only(&f["value"], &["width", "height"])?;
        &f["value"]
    } else {
        &json!({"width":dp(0.),"height":dp(-3.)})
    };
    if clips || opacity == 0. {
        return Some(vec![write("filter", filters(&[]))]);
    }
    if !parts.values().all(flipped) && points(&offset["height"]) != Some(0.) {
        return None;
    }
    let read = |k: &str| offset.get(k).map_or(Some(0.), points);
    let model = Shadow {
        x: read("width")?,
        y: read("height")?,
        sigma,
        color,
        opacity,
    }
    .model()?;
    let path = element.siblings.get("path").and_then(|v| v.get("value"));
    if !path.is_some_and(|v| !v.is_null() && v != false && v != "" && v != 0) {
        return Some(vec![write("filter", filters(&[model]))]);
    }
    Some(vec![
        write("shadowX", length(model["x"].clone())),
        write("shadowY", length(model["y"].clone())),
        write("shadowBlur", length(model["blur"].clone())),
        write("shadowSpread", length(dp(0.))),
        write(
            "shadowColor",
            json!({"kind":"color","value":model["color"]}),
        ),
    ])
}

#[derive(Default)]
struct Frame {
    size: Option<[f64; 2]>,
    position: Option<[f64; 2]>,
    anchor: Option<[f64; 2]>,
    moved: bool,
    unknown_axis: bool,
}

impl Frame {
    fn anchor(&self) -> [f64; 2] {
        self.anchor.unwrap_or([0.5; 2])
    }

    fn extent(v: &V) -> Option<[f64; 2]> {
        let (w, h) = (points(&v["width"])?, points(&v["height"])?);
        (w >= 0. && h >= 0.).then_some([w, h])
    }

    fn apply(&mut self, part: &str, f: &V) -> Option<()> {
        if f.get("unit").is_some() {
            return None;
        }
        let v = &f["value"];
        match part {
            "frame" => {
                only(v, &["x", "y", "width", "height"])?;
                let [w, h] = Self::extent(v)?;
                let [ax, ay] = self.anchor();
                self.size = Some([w, h]);
                self.position = Some([points(&v["x"])? + ax * w, points(&v["y"])? + ay * h]);
                self.unknown_axis |= !flipped(f);
            }
            "bounds" => {
                only(v, &["x", "y", "width", "height"])?;
                // Moving a bounds origin scrolls the content.
                for key in ["x", "y"] {
                    if v.get(key)
                        .is_some_and(|n| !n.is_null() && n != 0 && points(n) != Some(0.))
                    {
                        return None;
                    }
                }
                self.size = Some(Self::extent(v)?);
            }
            "size" => {
                only(v, &["width", "height"])?;
                self.size = Some(Self::extent(v)?);
            }
            "center" => {
                self.position = Some(pair(v, points)?);
                self.moved = true;
                self.unknown_axis |= !flipped(f);
            }
            "anchor" => self.anchor = Some(pair(v, scalar)?),
            _ => return None,
        }
        Some(())
    }

    fn writes(mut self, placed: bool) -> Option<Vec<V>> {
        let mut output = vec![];
        // Constraints can use the original frame without emitting it again.
        if placed {
            self.size = None;
            self.position = None;
        }
        if let Some([x, y]) = self.position {
            if self.unknown_axis {
                return None;
            }
            let [w, h] = self.size?;
            let [ax, ay] = self.anchor();
            output.push(write("position", keyword("absolute".into())));
            output.push(write("left", length(dp(tidy(x - ax * w)))));
            output.push(write("top", length(dp(tidy(y - ay * h)))));
        }
        if let Some([w, h]) = self.size {
            output.push(write("width", length(dp(w))));
            output.push(write("height", length(dp(h))));
            output.push(write("boxSizing", keyword("border-box".into())));
        }
        if let Some([x, y]) = self.anchor {
            output.push(write("transformOriginX", length(percent(x))));
            output.push(write("transformOriginY", length(percent(y))));
        }
        (self.moved || placed || !output.is_empty()).then_some(output)
    }
}
