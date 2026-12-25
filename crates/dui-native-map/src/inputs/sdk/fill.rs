use super::{bytes, dp, hex, percent, tidy};
use crate::{FactValue, drawing};
use serde_json::{Value as V, json};

enum Sweep {
    Circle(f64, f64),
    Ellipse(f64, f64),
    FullTurn(f64),
}

impl Sweep {
    fn position(&self, t: f64) -> V {
        match *self {
            Self::Circle(a, b) => dp(tidy(a + t * (b - a))),
            Self::Ellipse(a, b) => percent((a + t * (b - a)) / b),
            Self::FullTurn(_) => percent(t),
        }
    }

    fn paint(&self, center: &V, stops: Vec<V>) -> V {
        // Angles start on the right in SwiftUI and at the top in the model.
        let (shape, r) = match *self {
            Self::Circle(_, b) => ("circle", dp(b)),
            Self::Ellipse(_, b) => ("ellipse", percent(b)),
            Self::FullTurn(a) => {
                return json!({"kind":"conicGradient","fromAngle":tidy(a+90.),"center":center,"stops":stops});
            }
        };
        json!({"kind":"radialGradient","shape":shape,"extent":"farthestSide","radius":{"x":r,"y":r},"center":center,"stops":stops})
    }

    fn stops(&self, v: &V) -> Option<Vec<V>> {
        let colors = v["colors"].as_array()?;
        let count = colors.len();
        let places = v.get("stops")?;
        if count < 2 || !places.is_null() && places.as_array()?.len() != count {
            return None;
        }
        let mut last = 0.;
        let mut result = vec![];
        for (i, color) in colors.iter().enumerate() {
            let rgba = bytes(color)?;
            let t = if places.is_null() {
                i as f64 / (count - 1) as f64
            } else {
                places[i].as_f64()?
            };
            if rgba[3] != 255 || !(last..=1.).contains(&t) {
                return None;
            }
            result.push(json!({"color":hex(rgba),"start":self.position(t)}));
            last = t;
        }
        Some(result)
    }
}

pub(super) fn gradient(v: &V, tag: &str) -> Option<V> {
    let range = |key: &str| {
        let a = v[format!("start{key}")].as_f64()?;
        let b = v[format!("end{key}")].as_f64()?;
        (a >= 0. && b > a).then_some((a, b))
    };
    let sweep = match tag {
        "imagePaint" => {
            let fact: FactValue = serde_json::from_value(v.clone()).ok()?;
            return serde_json::to_value(drawing::image_paint(&fact)?).ok();
        }
        "meshGradient" => {
            return Some(
                drawing::swift_mesh::mesh(v, false).unwrap_or_else(|reason| json!(reason)),
            );
        }
        "radialGradient" => {
            let (a, b) = range("Radius")?;
            Sweep::Circle(a, b)
        }
        "ellipticalGradient" => {
            let (a, b) = range("Fraction")?;
            Sweep::Ellipse(a, b)
        }
        "angularGradient" => {
            let a = v["startAngle"].as_f64()?;
            if (v["endAngle"].as_f64()? - a - 360.).abs() > 1e-6 {
                return None;
            }
            Sweep::FullTurn(a)
        }
        _ => return None,
    };
    let c = &v["center"];
    let center = json!({"x":{"alignment":c["x"]},"y":{"alignment":c["y"]}});
    let paint = sweep.paint(&center, sweep.stops(v)?);
    Some(json!({"kind":"fillLayers","layers":[{"paint":paint}]}))
}
