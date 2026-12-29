//! App tint precedence and measured look palettes.
use super::*;
use crate::foundation::color::color;
use std::sync::LazyLock;
static RULES: LazyLock<serde_json::Result<F>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../../rules/input/app-tint.v1.json"))
});

fn dot(weights: [f64; 3], rgb: [f64; 3]) -> f64 {
    weights.into_iter().zip(rgb).map(|(w, c)| w * c).sum()
}
// D50 profile connection space and the sRGB transfer function.
pub(super) fn gray(rgb: [f64; 3]) -> f64 {
    let light = dot(
        [0.2225, 0.7169, 0.0606],
        rgb.map(|c| {
            let v = c / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        }),
    );
    255. * if light <= 0.0031308 {
        light * 12.92
    } else {
        1.055 * light.powf(1. / 2.4) - 0.055
    }
}
// AppKit rotates the hue before restoring saturation around the mean.
fn painted(rgb: [f64; 3], turn: f64) -> [f64; 3] {
    let most = rgb.into_iter().fold(0., f64::max);
    let least = rgb.into_iter().fold(255., f64::min);
    let i = rgb.iter().position(|v| *v == most).unwrap_or(0);
    let hue = turn
        + if most == least {
            0.
        } else {
            60. * (2. * i as f64 + (rgb[(i + 1) % 3] - rgb[(i + 2) % 3]) / (most - least))
        };
    let pure = [0., 120., 240.].map(|middle| {
        let away = (((hue - middle) % 360. + 540.) % 360. - 180.).abs();
        (2. - away / 60.).clamp(0., 1.)
    });
    let mean = pure.iter().sum::<f64>() / 3.;
    pure.map(|c| most * mean + (most - least) * (c - mean))
}
pub(super) fn shade(s: &F, tint: &str) -> Option<F> {
    if s.text().is_some() {
        return Some(s.clone());
    }
    let channel = |i: usize| {
        u8::from_str_radix(tint.get(i..i + 2)?, 16)
            .ok()
            .map(f64::from)
    };
    let mut rgb = [channel(1)?, channel(3)?, channel(5)?];
    if let Some(turn) = s.at("turned").number() {
        rgb = painted(rgb, turn)
    }
    let luma = dot([0.2126, 0.7152, 0.0722], rgb);
    let light = gray(rgb);
    let bright = luma > measure(s, "above") || light > measure(s, "aboveGray");
    let get = |k: &str| {
        if bright {
            s.at("bright").field(k).unwrap_or_else(|| s.at(k))
        } else {
            s.at(k)
        }
    };
    let weight = |k: &str| get(k).number().unwrap_or(0.);
    let byte = |v: f64| format!("{:02x}", v.round().clamp(0., 255.) as u8);
    let mut out = String::from("#");
    for c in rgb {
        let mut all =
            weight("base") + weight("own") * c + weight("luma") * luma + weight("gray") * light;
        if let [base, share] = get("most").items() {
            all = all.min(base.number()? + share.number()? * c)
        }
        let seen = all.clamp(0., 255.);
        out.push_str(&byte(seen + weight("veil") * (255. - seen)));
    }
    if let Some(opacity) = get("opacity").number() {
        out.push_str(&byte(255. * opacity))
    }
    Some(F::Text(out))
}
fn palette(rules: &F, by: &F, tint: &str) -> Option<F> {
    let mut groups = vec![rules];
    groups.extend(names(by.at("with")).map(|k| rules.at("groups").at(k)));
    groups.push(by);
    let mut out = F::object([]);
    for group in &groups {
        for k in names(group.at("tokens")) {
            out.put(k, F::object([("light", text(tint)), ("dark", text(tint))]))
        }
    }
    for group in groups {
        for row in group.at("shades").items() {
            let scheme = |k| shade(given(row, k).unwrap_or_else(|| row.at("both")), tint);
            let pair = F::object([("light", scheme("light")?), ("dark", scheme("dark")?)]);
            for k in names(row.at("tokens")) {
                out.put(k, pair.clone())
            }
        }
    }
    Some(out)
}
pub(super) fn resolve(v: &F) -> Option<F> {
    let rules = RULES
        .as_ref()
        .ok()?
        .at("platforms")
        .field(v.string("platform")?)?;
    for by in rules.at("says").items().iter().rev() {
        let fact = v
            .at("facts")
            .items()
            .iter()
            .rev()
            .find(|f| f.has("value") && by.at("facts").items().contains(f.at("path")));
        let arg = || {
            by.at("arguments")
                .items()
                .iter()
                .rev()
                .find_map(|k| v.at("args").field(k.text()?))
        };
        let Some(value) = fact.and_then(|f| f.field("value")).or_else(arg) else {
            continue;
        };
        let yields = by.at("yields").items().contains(v.at("said"));
        if *value == F::Null {
            return (!yields).then(|| F::object([("reset", F::Bool(true))]));
        }
        let ink = color(value)?;
        let colors = palette(rules, by, ink.strip_suffix("ff").unwrap_or(&ink))?;
        return Some(F::object([
            ("yields", F::Bool(yields)),
            ("said", by.at("arguments").items().first()?.clone()),
            ("colors", colors),
        ]));
    }
    None
}

#[cfg(test)]
mod measured;
