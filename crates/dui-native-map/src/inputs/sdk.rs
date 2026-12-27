//! Values resolved by an SDK constructor. The tag travels separately because
//! two constructors can return objects with exactly the same members.
use super::{
    ElementInputs,
    shapes::{bytes, keyword, only},
};
use crate::foundation::{color::hex, number::six_decimals as tidy};
use serde_json::{Value as V, json};
mod apple_context;
pub(super) mod apple_members;
mod effects;
mod fill;
mod font_metrics;
mod geometry;
mod grid;
mod layers;
mod lighting;
mod outline;
mod properties;
mod text;

pub(super) use layers::group;
pub use layers::shadow_conflict;
pub use outline::gap as outline_gap;
pub(super) use properties::cells;
pub use properties::gap as font_gap;

fn dp(n: f64) -> V {
    json!({"value":n,"unit":"dp"})
}

fn percent(n: f64) -> V {
    json!({"value":tidy(n*100.),"unit":"percent"})
}

fn length(mut value: V) -> V {
    value["kind"] = json!("length");
    value
}

fn amount(v: &V, unit: &V) -> Option<f64> {
    let n = v.as_f64()?;
    (unit == "dp" || unit.is_null() && n == 0.).then_some(n)
}

fn points(v: &V) -> Option<f64> {
    amount(&v["value"], &v["unit"])
}

fn scalar(v: &V) -> Option<f64> {
    if v.get("unit").is_some() {
        return None;
    }
    v["value"].as_f64()
}

fn filters(operations: &[V]) -> V {
    json!({"kind":"filters","operations":operations})
}

// SwiftUI adds brightness, whereas the model multiplies. A contrast about
// middle grey and a multiplication together add b when the multiplier
// is 1 + 2b. Order them so only the final clamp can affect the result.
fn brightness(b: f64) -> Option<V> {
    if b.abs() > 1. {
        return None;
    }
    let m = 1. + 2. * b.abs();
    let operation = |kind: &str, amount: f64| json!({"kind":kind,"amount":tidy(amount)});
    Some(if b == 0. {
        filters(&[operation("brightness", 1.)])
    } else if b > 0. {
        filters(&[operation("contrast", 1. / m), operation("brightness", m)])
    } else {
        filters(&[operation("brightness", 1. / m), operation("contrast", m)])
    })
}

struct Shadow {
    x: f64,
    y: f64,
    sigma: f64,
    color: [u8; 4],
    opacity: f64,
}

impl Shadow {
    fn read(v: &V) -> Option<Self> {
        let offset = |key: &str| v.get(key).map_or(Some(0.), points);
        if v["color"].get("unit").is_some() {
            return None;
        }
        Some(Self {
            x: offset("x")?,
            y: offset("y")?,
            sigma: points(&v["radius"])?,
            opacity: v.get("opacity").map_or(Some(1.), scalar)?,
            color: bytes(&v["color"]["value"])?,
        })
    }

    fn model(mut self) -> Option<V> {
        if self.sigma < 0. || !(0.0..=1.).contains(&self.opacity) {
            return None;
        }
        self.color[3] = (f64::from(self.color[3]) * self.opacity).round() as u8;
        // The SDK radius is a standard deviation. Model blur is twice that.
        Some(
            json!({"kind":"dropShadow","x":dp(self.x),"y":dp(self.y),"blur":dp(self.sigma*2.),"color":hex(self.color)}),
        )
    }
}

pub(super) fn read(kind: &str, v: &V, u: &V, o: &V, element: &ElementInputs) -> Option<V> {
    let free = || v.as_f64().filter(|_| u.is_null());
    let tag = element.sdk_type.as_deref();
    Some(match kind {
        "contextFilter" => apple_context::read(v, tag?)?,
        "filterAmount" => {
            let n = free()?;
            if n < o["min"].as_f64().unwrap_or(0.) || n > o["max"].as_f64().unwrap_or(f64::INFINITY)
            {
                return None;
            }
            filters(&[json!({"kind":o["filter"],"amount":n})])
        }
        "filterHue" => filters(&[json!({"kind":"hueRotate","degrees":free()?})]),
        "filterBlur" => {
            filters(&[json!({"kind":"blur","radius":dp(amount(v,u).filter(|n|*n>=0.)?)})])
        }
        "filterAdd" => brightness(free()?)?,
        "filterShadow" => filters(&[Shadow::read(v)?.model()?]),
        "matrixTransform" => geometry::matrix(v)?,
        "turn" if u.is_null() || u == "deg" => {
            let n = v.as_f64()?;
            let angle = tidy(if o["yAxis"] == "down" { n } else { -n });
            json!({"kind":"transforms","operations":[{"rotate":{"degrees":angle}}]})
        }
        "frameOriginY" if v.is_number() => {
            length(percent(if o["yAxis"] == "down" { 0. } else { 1. }))
        }
        "share" => length(percent(free()?)),
        "negativeDp" => length(dp(-amount(v, u).filter(|n| *n <= 0.)? + 0.)),
        "gradientFill" => fill::gradient(v, tag?)?,
        "gridItems" | "gridItemGap" => grid::read(kind, v.as_array()?)?,
        "shapeRadius" | "shapeCorner" | "shapeOverflow" | "shapeSquare" | "shapeClip"
        | "concentricMinimum" => geometry::shape(kind, v, o, tag?)?,
        "maskedRadius" => geometry::masked(v, o, element)?,
        "safeAreaIgnore" | "safeAreaRegions" | "extendedEdges" => {
            geometry::safe(kind, v, &o["direction"])?
        }
        "underlineStyle" | "underlineLine" | "appleLineHeight" | "lineHeightFactor"
        | "exponent" | "scriptSteps" | "strokeOnly" | "strokePercent" => {
            text::read(kind, v, o, tag)?
        }
        "lightBlend" | "surfaceLights" | "surfaceReflection" | "surfaceRelief" => {
            lighting::read(kind, v)?
        }
        "shapePath" | "outlineBox" | "outlineClip" => outline::read(kind, v, o)?,
        "autoresizing" | "layerConstraints" => super::constraints::read(kind, v, o, element)?,
        _ => properties::read(kind, v, u, o)?,
    })
}
