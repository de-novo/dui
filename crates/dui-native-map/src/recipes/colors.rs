//! Appearance selection and conversion into the model's byte sRGB colors.
use super::*;

pub(super) fn variant(input: &F) -> Option<Answer> {
    let variants = input.at("variants");
    let env = input.at("environment");
    let follows = input.at("follows") == &F::Bool(true);
    let ((_, first), rest) = variants.pairs().split_first()?;
    if !follows && rest.iter().all(|(_, v)| v == first) {
        return Some(typed("color", first.clone()));
    }
    let mut needs = vec![];
    let scheme = env.string("colorScheme");
    if !rest.is_empty() && !matches!(scheme, Some("light" | "dark")) {
        needs.push("colorScheme")
    }
    if follows && env.string("accentColor") != Some("multicolor") {
        needs.push("accentColor \"multicolor\"")
    }
    let choice = |name, base, other| match env.field(name) {
        None => Some(false),
        Some(v) if v.text() == Some(base) => Some(false),
        Some(v) if v.text() == Some(other) => Some(true),
        Some(_) => None,
    };
    let high = choice("contrast", "normal", "high");
    let elevated = choice("level", "base", "elevated");
    if high.is_none() || elevated.is_none() {
        needs.push("a known contrast and level")
    }
    if !needs.is_empty() {
        return Some(problem(format!(
            "The color depends on the environment: {}",
            needs.join(" and ")
        )));
    }
    let scheme = scheme.unwrap_or("light");
    // A missing combined entry prefers contrast to level.
    let lookup = |suffix: &str| variants.field(&format!("{scheme}{suffix}"));
    let (high, elevated) = (high?, elevated?);
    let found = if high && elevated {
        lookup("/high/elevated")
    } else {
        None
    }
    .or_else(|| high.then(|| lookup("/high")).flatten())
    .or_else(|| elevated.then(|| lookup("/elevated")).flatten())
    .or_else(|| lookup(""))
    .or_else(|| variants.field("light"))?;
    Some(typed("color", found.clone()))
}

pub(super) fn appearance(c: &Call<'_>) -> Option<Answer> {
    c.args.field("dark")?;
    c.args.field("light")?;
    Some(match c.meta.at("environment").string("colorScheme") {
        Some("light") => Answer::Selected { parameter: "light" },
        Some("dark") => Answer::Selected { parameter: "dark" },
        _ => problem("The color depends on the environment: colorScheme"),
    })
}

fn unit(n: f64) -> bool {
    (0.0..=1.).contains(&n)
}
fn color(rgb: [f64; 3], alpha: f64) -> Option<Answer> {
    let [r, g, b] = rgb;
    let parts = [r, g, b, alpha];
    if !parts.iter().all(|v| v.is_finite()) {
        return None;
    }
    // Retain the SDK reader's allowance for color-space rounding.
    if parts.iter().any(|&n| n <= -0.001 || n >= 1.001) {
        return Some(problem(
            "The color lies outside sRGB, which the model's color cannot hold",
        ));
    }
    Some(typed(
        "color",
        rgba(parts.map(|x| (x * 255.).round() as u8)),
    ))
}
fn encode(n: f64) -> f64 {
    let m = n.abs();
    n.signum()
        * if m <= 0.0031308 {
            12.92 * m
        } else {
            1.055 * m.powf(1. / 2.4) - 0.055
        }
}
fn decode(n: f64) -> f64 {
    let m = n.abs();
    n.signum()
        * if m <= 0.04045 {
            m / 12.92
        } else {
            ((m + 0.055) / 1.055).powf(2.4)
        }
}
type Triple = [f64; 3];
fn times(m: [Triple; 3], v: Triple) -> Triple {
    m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
}
// CSS Color 4 §17, linear Display P3 to linear sRGB with D65 white.
const P3_TO_SRGB: [Triple; 3] = [
    [1.2249401763, -0.2249401763, 0.],
    [-0.0420569547, 1.0420569547, 0.],
    [-0.0196375546, -0.0786360456, 1.0982736001],
];
fn hsb(c: &Call<'_>) -> Option<Triple> {
    let (h, s, v) = (
        c.scalar("hue")?,
        c.scalar("saturation")?,
        c.scalar("brightness")?,
    );
    if ![h, s, v].into_iter().all(unit) {
        return None;
    }
    Some([5., 3., 1.].map(|n| {
        let k = (n + h * 6.) % 6.;
        v - v * s * k.min(4. - k).clamp(0., 1.)
    }))
}

pub(super) fn components(recipe: Recipe, c: &Call<'_>) -> Option<Answer> {
    let alpha = c.args.field("alpha").map_or(Some(1.), scalar)?;
    if matches!(recipe, Recipe::Hsb) {
        return color(hsb(c)?, alpha);
    }
    let rgb = if matches!(recipe, Recipe::Gray) {
        [c.scalar("white")?; 3]
    } else {
        [c.scalar("red")?, c.scalar("green")?, c.scalar("blue")?]
    };
    let space = c.value("space");
    let rgb = if *space == F::Null {
        rgb
    } else {
        match space.text()? {
            "sRGB" => rgb,
            "sRGBLinear" => rgb.map(encode),
            "displayP3" => times(P3_TO_SRGB, rgb.map(decode)).map(encode),
            _ => return None,
        }
    };
    color(rgb, alpha)
}

pub(super) fn opacity(recipe: Recipe, c: &Call<'_>) -> Option<Answer> {
    let mut base = bytes(c.value("self"))?;
    let alpha = if matches!(recipe, Recipe::Prominence) {
        let name = c.value("prominence").text()?;
        let labels = c.meta.at("labels").items();
        let shares = c.meta.at("shares");
        let share = shares.at(name).number()?;
        if labels.contains(c.meta.at("receiver")) {
            let i = shares.pairs().iter().position(|(k, _)| k == name)?;
            return Some(Answer::Named {
                api: labels.get(i)?.text()?.to_owned(),
            });
        }
        f64::from(base[3]) * share
    } else {
        let replace = matches!(recipe, Recipe::WithAlpha);
        let n = c
            .scalar(if replace { "alpha" } else { "opacity" })
            .filter(|x| unit(*x))?;
        f64::from(if replace { 255 } else { base[3] }) * n
    };
    base[3] = alpha.round() as u8;
    Some(typed("color", rgba(base)))
}

// CSS Color 4 §9.2. SwiftUI calls the Oklab path perceptual.
fn lab(rgb: Triple) -> Triple {
    let lms = times(
        [
            [0.4122214708, 0.5363325363, 0.0514459929],
            [0.2119034982, 0.6806995451, 0.1073969566],
            [0.0883024619, 0.2817188376, 0.6299787005],
        ],
        rgb.map(decode),
    );
    times(
        [
            [0.2104542553, 0.793617785, -0.0040720468],
            [1.9779984951, -2.428592205, 0.4505937099],
            [0.0259040371, 0.7827717662, -0.808675766],
        ],
        lms.map(f64::cbrt),
    )
}
fn from_lab(lab: Triple) -> Triple {
    let lms = times(
        [
            [1., 0.3963377774, 0.2158037573],
            [1., -0.1055613458, -0.0638541728],
            [1., -0.0894841775, -1.291485548],
        ],
        lab,
    );
    times(
        [
            [4.0767416621, -3.3077115913, 0.2309699292],
            [-1.2684380046, 2.6097574011, -0.3413193965],
            [-0.0041960863, -0.7034186147, 1.707614701],
        ],
        lms.map(|v| v.powi(3)),
    )
    .map(encode)
}
pub(super) fn mix(c: &Call<'_>) -> Option<Answer> {
    let channel = |name| {
        let [r, g, b, 255] = bytes(c.value(name))? else {
            return None;
        };
        Some([r, g, b].map(|n| f64::from(n) / 255.))
    };
    let (x, y) = (channel("self")?, channel("with")?);
    let share = c.scalar("by").filter(|v| unit(*v))?;
    let between = |a: Triple, b: Triple| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * share);
    let space = c.value("in");
    let rgb = if space.text() == Some("device") {
        between(x, y)
    } else if *space == F::Null || space.text() == Some("perceptual") {
        from_lab(between(lab(x), lab(y)))
    } else {
        return None;
    };
    color(rgb, 1.)
}
