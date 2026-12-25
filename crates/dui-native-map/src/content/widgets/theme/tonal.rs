//! CAM16 hue and chroma under the reference viewing conditions (Li et al.,
//! 2017). Match the requested CIELAB lightness first, then reduce chroma
//! only as far as needed to put every channel in the sRGB gamut.
use super::F;
use std::{f64::consts::PI, sync::LazyLock};

type Triple = [f64; 3];
struct Matrix([Triple; 3]);

const XYZ: Matrix = Matrix([
    [0.41233895, 0.35762064, 0.18051042],
    [0.2126, 0.7152, 0.0722],
    [0.01932141, 0.11916382, 0.95034478],
]);
const CONES: Matrix = Matrix([
    [0.401288, 0.650173, -0.051461],
    [-0.250268, 1.204414, 0.045854],
    [-0.002079, 0.048952, 0.953127],
]);

impl Matrix {
    fn apply(&self, [x, y, z]: Triple) -> Triple {
        self.0.map(|[a, b, c]| a * x + b * y + c * z)
    }

    fn inverse(&self) -> Self {
        let [[a, b, c], [d, e, f], [g, h, i]] = self.0;
        let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
        let rows = [
            [e * i - f * h, c * h - b * i, b * f - c * e],
            [f * g - d * i, a * i - c * g, c * d - a * f],
            [d * h - e * g, b * g - a * h, a * e - b * d],
        ];
        Self(rows.map(|row| row.map(|x| x / det)))
    }
}

fn luminance(tone: f64) -> f64 {
    100. * if tone > 8. {
        ((tone + 16.) / 116.).powi(3)
    } else {
        tone * 27. / 24389.
    }
}

fn byte(linear: f64) -> u8 {
    let c = linear / 100.;
    let value = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1. / 2.4) - 0.055
    };
    (value * 255.).round() as u8
}

fn linear(value: f64) -> f64 {
    let c = value / 255.;
    100. * if c <= 0.040449936 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

struct View {
    gains: Triple,
    level: f64,
    induction: f64,
    exponent: f64,
    purity: f64,
    white: f64,
}

static VIEW: LazyLock<View> = LazyLock::new(|| {
    let ratio = luminance(50.) / 100.;
    let light = 200. / PI * ratio;
    let degree = (1. - ((-light - 42.) / 92.).exp() / 3.6).clamp(0., 1.);
    let cones = CONES.apply([95.047, 100., 108.883]);
    let k4 = (5. * light + 1.).powi(-4);
    let mut view = View {
        gains: cones.map(|x| degree * 100. / x + 1. - degree),
        level: 0.2 * k4 * 5. * light + 0.1 * (1. - k4).powi(2) * (5. * light).cbrt(),
        induction: 0.725 / ratio.powf(0.2),
        exponent: 0.69 * (1.48 + ratio.sqrt()),
        purity: (1.64 - 0.29_f64.powf(ratio)).powf(0.73),
        white: 0.,
    };
    let [r, g, b] = view.respond(cones);
    view.white = (2. * r + g + b / 20.) * view.induction;
    view
});

impl View {
    fn respond(&self, cones: Triple) -> Triple {
        std::array::from_fn(|i| {
            let part = (self.level * (cones[i] * self.gains[i]).abs() / 100.).powf(0.42);
            cones[i].signum() * 400. * part / (part + 27.13)
        })
    }

    fn share(&self, hue: f64) -> f64 {
        (50000. / 13.) * self.induction * ((hue.to_radians() + 2.).cos() + 3.8) / 4.
    }
}

fn turn(degrees: f64) -> f64 {
    (degrees % 360. + 360.) % 360.
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub hue: f64,
    pub chroma: f64,
}

impl Palette {
    pub fn from_rgb(rgb: Triple) -> Self {
        let [r, g, b] = VIEW.respond(CONES.apply(XYZ.apply(rgb.map(linear))));
        let x = (11. * r - 12. * g + b) / 11.;
        let y = (r + g - 2. * b) / 9.;
        let hue = turn(y.atan2(x) * 180. / PI);
        let sat = VIEW.share(hue) * x.hypot(y) / (r + g + 21. * b / 20. + 0.305);
        let light = (((2. * r + g + b / 20.) * VIEW.induction) / VIEW.white)
            .max(0.)
            .powf(VIEW.exponent);
        Self {
            hue,
            chroma: sat.powf(0.9) * VIEW.purity * light.sqrt(),
        }
    }

    fn xyz(self, j: f64) -> Triple {
        let light = j / 100.;
        let strength = if light == 0. {
            0.
        } else {
            (self.chroma / (light.sqrt() * VIEW.purity)).powf(1. / 0.9)
        };
        let (sin, cos) = self.hue.to_radians().sin_cos();
        let neutral = VIEW.white * light.powf(1. / VIEW.exponent) / VIEW.induction;
        let sat = 23. * (neutral + 0.305) * strength
            / (23. * VIEW.share(self.hue) + 11. * strength * cos + 108. * strength * sin);
        let a = sat * cos;
        let b = sat * sin;
        let responses = [
            (460. * neutral + 451. * a + 288. * b) / 1403.,
            (460. * neutral - 891. * a - 261. * b) / 1403.,
            (460. * neutral - 220. * a - 6300. * b) / 1403.,
        ];
        let cones = std::array::from_fn(|i| {
            let x = responses[i];
            let part = (27.13 * x.abs() / (400. - x.abs())).max(0.);
            x.signum() * 100. / VIEW.level * part.powf(1. / 0.42) / VIEW.gains[i]
        });
        CONES.inverse().apply(cones)
    }

    fn at(self, y: f64) -> Triple {
        let j = edge(100., |j| self.xyz(j)[1] < y);
        XYZ.inverse().apply(self.xyz(j))
    }

    pub fn rgb(self, tone: f64) -> [u8; 3] {
        let y = luminance(tone);
        if self.chroma < 1e-4 || !(1e-4..=99.9999).contains(&tone) {
            return [byte(y); 3];
        }
        let visible = |rgb: Triple| rgb.into_iter().all(|v| v > -1e-6 && v < 100. + 1e-6);
        let whole = self.at(y);
        if visible(whole) {
            return whole.map(byte);
        }
        let adjusted = |chroma| Self { chroma, ..self }.at(y);
        let most = edge(self.chroma, |c| visible(adjusted(c)));
        adjusted(most).map(byte)
    }

    fn rotate(hue: f64, rule: &F) -> Option<Self> {
        let by = if rule.has("turns") {
            rule.at("turns")
                .items()
                .iter()
                .find(|r| {
                    r.at("after").number().is_some_and(|x| hue > x)
                        && r.at("before").number().is_some_and(|x| hue < x)
                })
                .map(|r| r.at("turn"))
        } else {
            rule.field("turn")
        };
        Some(Self {
            hue: rule
                .at("hue")
                .number()
                .unwrap_or_else(|| turn(hue + by.and_then(F::number).unwrap_or_default())),
            chroma: rule.at("chroma").number()?,
        })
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

pub fn scheme(
    seed: Triple,
    style: &str,
    mode: &str,
    facts: &F,
    encode: impl Fn([u8; 3]) -> F,
) -> Option<F> {
    let custom = facts.at("styles").field(style)?;
    let hue = Palette::from_rgb(seed).hue;
    let mut out = F::object([]);
    for (role, r) in facts.at("roles").pairs() {
        let key = r.string("of")?;
        let rule = custom
            .field(key)
            .unwrap_or_else(|| facts.at("usual").at(key));
        let palette = Palette::rotate(hue, rule)?;
        let tone = r
            .at(if mode == "dark" { "dark" } else { "light" })
            .number()?;
        out.put(role, encode(palette.rgb(tone)))
    }
    Some(out)
}
