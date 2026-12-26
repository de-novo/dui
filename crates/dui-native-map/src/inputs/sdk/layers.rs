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
        "layerShadow" => shadow(
            source(
                entries
                    .iter()
                    .map(|e| e.at("fact").string("path").unwrap_or_default()),
            )?,
            &parts,
            element,
        ),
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

// UIKit/UIShadowProperties.h and QuartzCore/CALayer.h share the color and
// opacity defaults. Offset, radius and silhouette belong to the source API.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ShadowSource {
    Layer,
    View,
}

// Validate all assignments before last-wins resolution can hide a different owner.
fn source<'a>(paths: impl Iterator<Item = &'a str>) -> Option<ShadowSource> {
    let mut sources = paths.map(ShadowSource::of);
    let first = sources.next()?;
    sources.all(|owner| owner == first).then_some(first)
}

/// The outline is a separate write, including for a path-only declaration.
pub fn shadow_conflict(paths: &[F]) -> Option<&'static str> {
    (paths.len() > 1 && source(paths.iter().filter_map(F::text)).is_none())
        .then_some("UIKit and CALayer shadows need separate targets")
}

impl ShadowSource {
    fn of(path: &str) -> Self {
        if path.starts_with("UIKit.UIShadowProperties.") {
            Self::View
        } else {
            Self::Layer
        }
    }

    fn uses_alpha(self, element: &ElementInputs) -> Option<bool> {
        if let Some(path) = element.siblings.get("path") {
            if path.get("problem").is_some()
                || path.get("unit").is_some()
                || path["path"].as_str().is_some_and(|p| Self::of(p) != self)
            {
                return None;
            }
            let value = path.get("value")?;
            if !value.is_null() {
                // The outline is written separately. Never cast from the box
                // when that write cannot produce a valid path.
                drawing::outlines::path(value, true, true)?;
                return Some(false);
            }
        }
        Some(self == Self::Layer)
    }
}

fn shadow(source: ShadowSource, parts: &Parts, element: &ElementInputs) -> Option<Vec<V>> {
    if parts.values().any(|f| f.get("problem").is_some()) {
        return None;
    }
    let alpha = source.uses_alpha(element)?;
    let (default_y, default_radius) = match source {
        ShadowSource::Layer => (-3., 3.),
        ShadowSource::View => (0., 0.),
    };
    let opacity = parts.get("opacity").map_or(Some(0.), scalar)?;
    let sigma = parts.get("radius").map_or(Some(default_radius), points)?;
    let color = parts.get("color").map_or(Some([0, 0, 0, 255]), |f| {
        if f.get("unit").is_some() {
            return None;
        }
        bytes(&f["value"])
    })?;
    let clips = parts
        .get("clips")
        .map_or(Some(false), |f| f["value"].as_bool())?;
    let (x, y) = if let Some(f) = parts.get("offset") {
        if f.get("unit").is_some() {
            return None;
        }
        only(&f["value"], &["width", "height"])?;
        (
            points(&f["value"]["width"])?,
            points(&f["value"]["height"])?,
        )
    } else {
        (0., default_y)
    };
    if !parts.values().all(flipped) && y != 0. {
        return None;
    }
    let model = Shadow {
        x,
        y,
        sigma,
        color,
        opacity,
    }
    .model()?;
    if clips || opacity == 0. {
        return Some(match source {
            ShadowSource::Layer => vec![write("filter", filters(&[]))],
            ShadowSource::View => vec![],
        });
    }
    if alpha {
        return Some(vec![write("filter", filters(&[model]))]);
    }
    // The box supplies the bounds. Only a supplied path may set an outline.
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
