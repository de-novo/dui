//! Material palettes use CAM16 hue and chroma (Li et al., 2017) and
//! CIELAB lightness. The platform rule table supplies the palette turns,
//! chroma and tone for each role. Work in linear light until quantization.
use super::*;
use std::{f64::consts::PI, sync::LazyLock};
type Triple = [f64; 3];
type Matrix = [Triple; 3];
const XYZ: Matrix = [
    [0.41233895, 0.35762064, 0.18051042],
    [0.2126, 0.7152, 0.0722],
    [0.01932141, 0.11916382, 0.95034478],
];
const CONES: Matrix = [
    [0.401288, 0.650173, -0.051461],
    [-0.250268, 1.204414, 0.045854],
    [-0.002079, 0.048952, 0.953127],
];
fn times(matrix: Matrix, [x, y, z]: Triple) -> Triple {
    matrix.map(|[a, b, c]| a * x + b * y + c * z)
}
fn inverse([[a, b, c], [d, e, f], [g, h, i]]: Matrix) -> Matrix {
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    [
        [e * i - f * h, c * h - b * i, b * f - c * e],
        [f * g - d * i, a * i - c * g, c * d - a * f],
        [d * h - e * g, b * g - a * h, a * e - b * d],
    ]
    .map(|row| row.map(|x| x / det))
}
fn luminance(tone: f64) -> f64 {
    100. * if tone > 8. {
        ((tone + 16.) / 116.).powi(3)
    } else {
        tone * 27. / 24389.
    }
}
fn linear(byte: f64) -> f64 {
    let x = byte / 255.;
    100. * if x <= 0.040449936 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}
fn byte(linear: f64) -> f64 {
    let x = linear / 100.;
    let coded = if x <= 0.0031308 {
        x * 12.92
    } else {
        1.055 * x.powf(1. / 2.4) - 0.055
    };
    (coded * 255.).round().clamp(0., 255.)
}
struct Viewing {
    gains: Triple,
    level: f64,
    induction: f64,
    exponent: f64,
    purity: f64,
    white: f64,
}
static VIEW: LazyLock<Viewing> = LazyLock::new(|| {
    let ratio = luminance(50.) / 100.;
    let light = (200. / PI) * ratio;
    let degree = (1. - ((-light - 42.) / 92.).exp() / 3.6).clamp(0., 1.);
    let cones = times(CONES, [95.047, 100., 108.883]);
    let k4 = (1. / (5. * light + 1.)).powi(4);
    let mut view = Viewing {
        gains: cones.map(|c| degree * 100. / c + 1. - degree),
        level: 0.2 * k4 * 5. * light + 0.1 * (1. - k4).powi(2) * (5. * light).cbrt(),
        induction: 0.725 / ratio.powf(0.2),
        exponent: 0.69 * (1.48 + ratio.sqrt()),
        purity: (1.64 - 0.29_f64.powf(ratio)).powf(0.73),
        white: 0.,
    };
    let [r, g, b] = view.responses(cones);
    view.white = (2. * r + g + b / 20.) * view.induction;
    view
});

impl Viewing {
    fn responses(&self, cones: Triple) -> Triple {
        std::array::from_fn(|i| {
            let part = (self.level * (cones[i] * self.gains[i]).abs() / 100.).powf(0.42);
            cones[i].signum() * 400. * part / (part + 27.13)
        })
    }
    fn share(&self, hue: f64) -> f64 {
        (50000. / 13.) * self.induction * (((hue.to_radians() + 2.).cos() + 3.8) / 4.)
    }
    fn hue_chroma(&self, rgb: Triple) -> (f64, f64) {
        let [r, g, b] = self.responses(times(CONES, times(XYZ, rgb.map(linear))));
        let x = (11. * r - 12. * g + b) / 11.;
        let y = (r + g - 2. * b) / 9.;
        let hue = y.atan2(x).to_degrees().rem_euclid(360.);
        let saturation = self.share(hue) * x.hypot(y) / (r + g + 21. * b / 20. + 0.305);
        let lightness = (((2. * r + g + b / 20.) * self.induction) / self.white)
            .max(0.)
            .powf(self.exponent);
        (hue, saturation.powf(0.9) * self.purity * lightness.sqrt())
    }

    fn light(&self, j: f64, chroma: f64, hue: f64) -> Triple {
        let root = (j / 100.).sqrt();
        let strength = if root == 0. {
            0.
        } else {
            (chroma / (root * self.purity)).powf(1. / 0.9)
        };
        let (sin, cos) = hue.to_radians().sin_cos();
        let achromatic = self.white * (j / 100.).powf(1. / self.exponent) / self.induction;
        let saturation = 23. * (achromatic + 0.305) * strength
            / (23. * self.share(hue) + 11. * strength * cos + 108. * strength * sin);
        let (a, b) = (saturation * cos, saturation * sin);
        let responses = [
            (460. * achromatic + 451. * a + 288. * b) / 1403.,
            (460. * achromatic - 891. * a - 261. * b) / 1403.,
            (460. * achromatic - 220. * a - 6300. * b) / 1403.,
        ];
        let cones = std::array::from_fn(|i| {
            let answer = responses[i];
            let part = (27.13 * answer.abs() / (400. - answer.abs())).max(0.);
            answer.signum() * 100. / self.level * part.powf(1. / 0.42) / self.gains[i]
        });
        times(inverse(CONES), cones)
    }
}

fn edge(mut high: f64, below: impl Fn(f64) -> bool) -> f64 {
    let mut low = 0.;
    for _ in 0..32 {
        let middle = (low + high) / 2.;
        if below(middle) {
            low = middle
        } else {
            high = middle
        }
    }
    low
}

fn rgb(hue: f64, chroma: f64, tone: f64) -> Triple {
    let target = luminance(tone);
    if chroma < 1e-4 || !(1e-4..=99.9999).contains(&tone) {
        return [byte(target); 3];
    }
    let solve = |c| {
        let j = edge(100., |j| VIEW.light(j, c, hue)[1] < target);
        times(inverse(XYZ), VIEW.light(j, c, hue))
    };
    let visible = |v: Triple| v.iter().all(|&x| x > -1e-6 && x < 100. + 1e-6);
    let full = solve(chroma);
    let color = if visible(full) {
        full
    } else {
        solve(edge(chroma, |c| visible(solve(c))))
    };
    color.map(byte)
}

fn channels(v: &F) -> Option<Triple> {
    let [r, g, b, ..] = v.items() else {
        return None;
    };
    Some([r.number()?, g.number()?, b.number()?])
}

pub(super) fn lightness(input: &F) -> Option<F> {
    let color = input.at("color");
    let (h, c) = VIEW.hue_chroma(channels(color)?);
    let tone = input.at("tone").number()?.clamp(0., 100.);
    let mut result = rgb(h, c, tone).map(n).to_vec();
    result.push(color.items().get(3).cloned().unwrap_or(F::Null));
    Some(F::List(result))
}

fn hue(base: f64, palette: &F) -> Option<f64> {
    if let Some(own) = palette.field("hue") {
        return own.number();
    }
    let turn = if let Some(turns) = palette.field("turns") {
        turns
            .items()
            .iter()
            .find(|v| {
                v.at("after").number().is_some_and(|a| base > a)
                    && v.at("before").number().is_some_and(|b| base < b)
            })
            .and_then(|v| v.at("turn").number())
            .unwrap_or(0.)
    } else {
        scalar(palette, "turn", 0.)?
    };
    Some((base + turn).rem_euclid(360.))
}

pub(super) fn scheme(input: &F) -> Option<F> {
    let facts = input.at("facts");
    let style = facts
        .at("styles")
        .field(word(input, "style", "tonalSpot")?)?;
    let tone = if input.string("scheme") == Some("dark") {
        "dark"
    } else {
        "light"
    };
    let (base, _) = VIEW.hue_chroma(channels(input.at("seed"))?);
    let mut out = obj([]);
    for (name, role) in facts.at("roles").pairs() {
        let key = role.string("of")?;
        let palette = style.field(key).unwrap_or(facts.at("usual").at(key));
        let value = rgb(
            hue(base, palette)?,
            palette.at("chroma").number()?,
            role.at(tone).number()?,
        );
        out.put(name, F::List(value.map(n).to_vec()))
    }
    Some(out)
}

pub(super) fn surface(input: &F) -> Option<F> {
    let surface = input.field("surface")?;
    let height = input.at("height").number()?;
    if height == 0. {
        return Some(surface.clone());
    }
    let share = (4.5 * (height + 1.).ln() + 2.) / 100.;
    let Some(tint) = channels(input.at("tint")) else {
        return Some(obj([
            ("api", input.at("api").clone()),
            ("alpha", n(share)),
            ("over", surface.clone()),
        ]));
    };
    let mut result = surface.items().to_vec();
    let base = channels(surface)?;
    for i in 0..3 {
        result[i] = n((tint[i] * share + base[i] * (1. - share)).round())
    }
    Some(F::List(result))
}
