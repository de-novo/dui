//! System tint precedence and the light and dark shades a look derives
//! from it. A null tint resets inheritance unless the outer rule wins.
use super::{F, bytes, has, merge, text, written};
use std::sync::LazyLock;

static RULES: LazyLock<serde_json::Result<F>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../../rules/input/app-tint.v1.json"
    ))
});

pub(crate) fn inputs(platform: &str) -> [Vec<String>; 2] {
    let rules = RULES
        .as_ref()
        .map_or(&F::Null, |v| v.at("platforms").at(platform));
    ["arguments", "facts"].map(|key| {
        rules
            .at("says")
            .items()
            .iter()
            .flat_map(|r| r.at(key).items())
            .filter_map(F::text)
            .map(String::from)
            .collect()
    })
}

fn rotated(channels: [f64; 3], turn: f64) -> [f64; 3] {
    let least = channels.into_iter().fold(255., f64::min);
    let most = channels.into_iter().fold(0., f64::max);
    let i = channels.iter().position(|x| *x == most).unwrap_or_default();
    let hue = if least == most {
        0.
    } else {
        60. * (2. * i as f64 + (channels[(i + 1) % 3] - channels[(i + 2) % 3]) / (most - least))
    } + turn;
    let pure = [0., 120., 240.].map(|middle| {
        let distance = (((hue - middle) % 360. + 540.) % 360. - 180.).abs();
        (2. - distance / 60.).clamp(0., 1.)
    });
    let gray = pure.iter().sum::<f64>() / 3.;
    pure.map(|value| most * gray + (most - least) * (value - gray))
}

fn gray([r, g, b]: [f64; 3]) -> f64 {
    let linear = |value: f64| {
        let x = value / 255.;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    let y = 0.2225 * linear(r) + 0.7169 * linear(g) + 0.0606 * linear(b);
    255. * if y <= 0.0031308 {
        12.92 * y
    } else {
        1.055 * y.powf(1. / 2.4) - 0.055
    }
}

pub fn shade(rule: &F, tint: &str) -> Option<String> {
    if let Some(value) = rule.text() {
        return Some(value.into());
    }
    let rgb = bytes(tint)?;
    let [r, g, b] = rule
        .at("turned")
        .number()
        .map_or(rgb, |by| rotated(rgb, by));
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let gray = gray([r, g, b]);
    let bright = rule.at("above").number().is_some_and(|v| luma > v)
        || rule.at("aboveGray").number().is_some_and(|v| gray > v);
    let params = if bright {
        merge(rule, rule.at("bright"))
    } else {
        rule.clone()
    };
    let n = |key: &str| params.at(key).number().unwrap_or_default();
    let [r, g, b] = [r, g, b].map(|v| {
        let all = n("base") + n("own") * v + n("luma") * luma + n("gray") * gray;
        let seen = match params.at("most").items() {
            [start, scale] => {
                all.min(start.number().unwrap_or_default() + scale.number().unwrap_or_default() * v)
            }
            _ => all,
        }
        .clamp(0., 255.);
        (seen + n("veil") * (255. - seen)).round() as u8
    });
    let mut value = format!("#{r:02x}{g:02x}{b:02x}");
    if let Some(opacity) = params.at("opacity").number() {
        value.push_str(&format!("{:02x}", (opacity * 255.).round() as u8))
    }
    Some(value)
}

fn colors(rules: &F, by: &F, tint: &str) -> F {
    let mut groups = vec![rules];
    groups.extend(
        by.at("with")
            .items()
            .iter()
            .filter_map(F::text)
            .map(|name| rules.at("groups").at(name)),
    );
    groups.push(by);
    let mut out = F::object([]);
    for name in groups
        .iter()
        .flat_map(|group| group.at("tokens").items())
        .filter_map(F::text)
    {
        out.put(
            name,
            F::object([("light", text(tint)), ("dark", text(tint))]),
        )
    }
    for rule in groups.iter().flat_map(|group| group.at("shades").items()) {
        let mut pair = F::object([]);
        for key in ["light", "dark"] {
            if let Some(color) = shade(rule.field(key).unwrap_or(rule.at("both")), tint) {
                pair.put(key, text(&color))
            }
        }
        for name in rule.at("tokens").items().iter().filter_map(F::text) {
            out.put(name, pair.clone())
        }
    }
    out
}

fn statement<'a>(rules: &'a F, view: &'a F) -> Option<(&'a F, &'a F)> {
    for by in rules.at("says").items().iter().rev() {
        let fact =
            view.at("facts").items().iter().rev().find(|f| {
                f.has("value") && f.string("path").is_some_and(|p| has(by.at("facts"), p))
            });
        if let Some(v) = fact {
            return Some((by, v.at("value")));
        }
        for name in by.at("arguments").items().iter().rev().filter_map(F::text) {
            if let Some(value) = view.at("arguments").field(name) {
                return Some((by, value));
            }
        }
    }
    None
}

pub fn at(platform: &str, view: &F, around: &F) -> Option<F> {
    let rules = RULES.as_ref().ok()?.at("platforms").at(platform);
    let inherit = || around.is_object().then(|| around.clone());
    let Some((by, said)) = statement(rules, view) else {
        return inherit();
    };
    let yields = around
        .string("said")
        .is_some_and(|s| has(by.at("yields"), s));
    if said == &F::Null {
        return if yields { inherit() } else { None };
    }
    let Some(value) = written(said) else {
        return inherit();
    };
    let here = colors(rules, by, &value);
    let outer = around.at("colors");
    if yields {
        let mut out = around.clone();
        out.put("colors", merge(&here, outer));
        Some(out)
    } else {
        Some(F::object([
            ("said", by.at("arguments").items().first()?.clone()),
            ("colors", merge(outer, &here)),
        ]))
    }
}
