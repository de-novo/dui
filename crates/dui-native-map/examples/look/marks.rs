//! Control marks from measured bounds, painted area and probe extrema.
//! All points are relative to the mark. Preserve JS number spelling, including
//! the unsigned spelling of zero, separately from the numeric stroke.
use super::round;
use dui_native_map::foundation::number::js_text;
use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn look_hypot(x: f64, y: f64) -> f64;
    safe fn look_atan2(y: f64, x: f64) -> f64;
    safe fn look_sin(a: f64) -> f64;
    safe fn look_cos(a: f64) -> f64;
}
#[cfg(not(target_arch = "wasm32"))]
fn look_atan2(y: f64, x: f64) -> f64 {
    y.atan2(x)
}
#[cfg(not(target_arch = "wasm32"))]
fn look_hypot(x: f64, y: f64) -> f64 {
    x.hypot(y)
}
#[cfg(not(target_arch = "wasm32"))]
fn look_cos(a: f64) -> f64 {
    a.cos()
}
#[cfg(not(target_arch = "wasm32"))]
fn look_sin(a: f64) -> f64 {
    a.sin()
}

type Point = [f64; 2];
fn d([x, y]: Point, [u, v]: Point) -> f64 {
    look_hypot(u - x, v - y)
}
fn r(x: f64) -> String {
    js_text(round(x))
}
fn point([x, y]: Point) -> String {
    format!("{} {}", r(x), r(y))
}
fn path(points: &[Point]) -> String {
    let points = points.iter().copied().map(point).collect::<Vec<_>>();
    format!("M{}", points.join("L"))
}
#[derive(Debug)]
pub(super) struct Glyph {
    pub view: String,
    pub path: String,
    pub stroke: Option<f64>,
}
fn filled(w: f64, h: f64, path: String) -> Glyph {
    Glyph {
        view: format!("0 0 {} {}", js_text(w), js_text(h)),
        path,
        stroke: None,
    }
}
pub(super) struct Mark {
    pub width: f64,
    pub height: f64,
    pub area: f64,
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}
impl Mark {
    fn line(&self, path: String, stroke: f64) -> Glyph {
        Glyph {
            stroke: Some(round(stroke)),
            ..filled(self.width, self.height, path)
        }
    }
    /// Area of a round-capped line is length × stroke + π stroke² / 4.
    fn stroke(&self, length: impl Fn(f64) -> f64) -> Result<f64, String> {
        let mut s = 1.;
        for _ in 0..32 {
            s = (self.area - PI * s * s / 4.) / length(s);
        }
        if s > 0. {
            Ok(s)
        } else {
            Err(format!("no stroke covers {}", js_text(self.area)))
        }
    }
    fn poly<const N: usize>(&self, vertices: impl Fn(f64) -> [Point; N]) -> Result<Glyph, String> {
        let s = self.stroke(|s| {
            vertices(s / 2.)
                .windows(2)
                .fold(0., |sum, p| sum + d(p[0], p[1]))
        })?;
        Ok(self.line(path(&vertices(s / 2.)), s))
    }
    pub(super) fn side(&self, right: bool) -> Result<Glyph, String> {
        self.poly(|half| {
            let (base, tip, y) = if right {
                (half, self.width - half, self.right)
            } else {
                (self.width - half, half, self.left)
            };
            [[base, half], [tip, y], [base, self.height - half]]
        })
    }
    pub(super) fn draw(
        &self,
        name: &str,
        side: &str,
        arg: f64,
        runs: [Point; 2],
    ) -> Result<Glyph, String> {
        let (w, h) = (self.width, self.height);
        let (cx, cy) = (w / 2., h / 2.);
        match name {
            "sideChevron" => self.side(side == "right"),
            "chevron" if matches!(side, "left" | "right") => self.side(side == "right"),
            "chevron" => self.poly(|half| {
                let (base, tip, x) = if side == "down" {
                    (half, h - half, self.bottom)
                } else {
                    (h - half, half, self.top)
                };
                [[half, base], [x, tip], [w - half, base]]
            }),
            "check" => self.poly(|a| [[a, self.left], [self.bottom, h - a], [w - a, self.right]]),
            "minus" => self.poly(|a| [[a, cy], [w - a, cy]]),
            "plus" | "cross" => {
                let plus = name == "plus";
                let s = self.stroke(|s| {
                    let len = if plus {
                        w + h - 2. * s
                    } else {
                        2. * look_hypot(w - s, h - s)
                    };
                    len + PI * s / 4. - s
                })?;
                let a = s / 2.;
                let [one, two] = if plus {
                    [[[a, cy], [w - a, cy]], [[cx, a], [cx, h - a]]]
                } else {
                    [[[a, a], [w - a, h - a]], [[w - a, a], [a, h - a]]]
                };
                Ok(self.line(path(&one) + &path(&two), s))
            }
            "magnifier" => self.lens(arg),
            "question" => self.question(runs),
            "apartArrows" => {
                let edge = arg / 2.;
                let arrow = |corner: f64, way: f64| {
                    let at = |step: f64| r(corner + way * step);
                    let (a, b, c) = (at(w * 0.337), at(0.), at(w * 0.415 - edge));
                    format!("M{a} {b}H{b}V{a}M{b} {b}L{c} {c}")
                };
                Ok(self.line(arrow(edge, 1.) + &arrow(w - edge, -1.), arg))
            }
            "triangle" => {
                let (w, h) = (round(w), round(h));
                let (tip, base) = if side == "left" { (0., w) } else { (w, 0.) };
                Ok(filled(
                    w,
                    h,
                    path(&[[tip, h / 2.], [base, 0.], [base, h]]) + "Z",
                ))
            }
            "disc" => {
                let (a, b) = (r(cx), r(w));
                Ok(filled(
                    round(w),
                    round(w),
                    format!("M0 {a}A{a} {a} 0 1 1 {b} {a}A{a} {a} 0 1 1 0 {a}Z"),
                ))
            }
            "ring" => {
                let s = (w - (w * w - 4. * self.area / PI).sqrt()) / 2.;
                let radius = round((w - s) / 2.);
                let arc = format!("a{0} {0} 0 1 1", js_text(radius));
                Ok(self.line(
                    format!(
                        "M{}{arc} {} 0{arc} {} 0",
                        point([s / 2., cy]),
                        r(2. * radius),
                        r(-2. * radius)
                    ),
                    s,
                ))
            }
            "star" => {
                let outer = (self.area / 1.1226).sqrt();
                let inner = outer * (look_sin(PI / 10.) / look_sin(7. * PI / 10.));
                let middle = arg - outer * look_cos(PI / 5.);
                let points: [Point; 10] = std::array::from_fn(|i| {
                    let turn = i as f64 * PI / 5.;
                    let radius = if i % 2 == 1 { inner } else { outer };
                    [
                        arg / 2. + radius * look_sin(turn),
                        middle - radius * look_cos(turn),
                    ]
                });
                Ok(filled(arg, arg, path(&points) + "Z"))
            }
            "bubbleArrow" => self.bubble(side),
            _ => Err(format!("unknown mark {name}")),
        }
    }
    fn lens(&self, thicker: f64) -> Result<Glyph, String> {
        let (x, y) = (self.top, self.left);
        let shape = |s: f64| {
            let radius = x - s / 2.;
            let inset = (1. + thicker) * s / 2.;
            let b = [self.width - inset, self.height - inset];
            let angle = look_atan2(b[1] - y, b[0] - x);
            let a = [x + radius * look_cos(angle), y + radius * look_sin(angle)];
            (radius, a, b)
        };
        let s = self.stroke(|s| {
            let (radius, a, b) = shape(s);
            2. * PI * radius + (1. + thicker) * d(a, b)
        })?;
        let (radius, a, b) = shape(s);
        let (top, bottom, rad) = (point([x, y - radius]), point([x, y + radius]), r(radius));
        let len = d(a, b);
        let handle = |side: f64| {
            path(&[a, b].map(|[u, v]| {
                [
                    u - side * (b[1] - a[1]) / len,
                    v + side * (b[0] - a[0]) / len,
                ]
            }))
        };
        let apart = thicker * s / 2.;
        let stem = if apart == 0. {
            handle(0.)
        } else {
            handle(-apart) + &handle(apart)
        };
        Ok(self.line(
            format!("M{top}A{rad} {rad} 0 1 1 {bottom}A{rad} {rad} 0 1 1 {top}Z{stem}"),
            s,
        ))
    }
    fn question(&self, [[start, end], [a, b]]: [Point; 2]) -> Result<Glyph, String> {
        let (x, y, stem) = (self.top, self.left, self.bottom);
        let (wide, dot) = (b - a, r((a + b) / 2.));
        let bend = [stem, y.max((start + end) / 2.)];
        let shape = |s: f64| {
            let (rx, ry) = (x - s / 2., (y - s / 2.).max(0.));
            (rx, ry, [x + rx, y], [stem, end - s / 2.])
        };
        let s = self.stroke(|s| {
            let (rx, ry, right, end) = shape(s);
            PI * ((rx * rx + ry * ry) / 2.).sqrt()
                + d(right, bend) * 1.1
                + d(bend, end)
                + PI * wide * wide / 4. / s
        })?;
        let (rx, ry, right, end) = shape(s);
        let middle = (right[1] + bend[1]) / 2.;
        let radius = round((wide - s) / 2.);
        let left = round(stem - (wide - s) / 2.);
        let (l, rad) = (js_text(left), js_text(radius));
        let head = format!(
            "M{}A{} 0 0 1 {}C{} {} {}L{}",
            point([x - rx, y]),
            point([rx, ry]),
            point(right),
            point([right[0], middle]),
            point([stem, middle]),
            point(bend),
            point(end)
        );
        Ok(self.line(
            format!(
                "{head}M{l} {dot}A{rad} {rad} 0 1 1 {} {dot}A{rad} {rad} 0 1 1 {l} {dot}",
                r(left + 2. * radius)
            ),
            s,
        ))
    }
    fn bubble(&self, side: &str) -> Result<Glyph, String> {
        let (half, height) = match side {
            "top" | "bottom" => (self.width / 2., self.height),
            "left" | "right" => (self.height / 2., self.width),
            _ => return Err("Cannot read properties of undefined (reading 'map')".into()),
        };
        let (run, rise) = (FRAC_1_SQRT_2, 1. - FRAC_1_SQRT_2);
        let both = (half - height) / (run - rise);
        let slope = half - run * both;
        let covered = |tip: f64| {
            (height + (SQRT_2 - 1.) * tip).powi(2) - tip.powi(2) * (1. - PI / 4.)
                + 2. * (both - tip).powi(2) * (SQRT_2 - 1. - PI / 8.)
        };
        let (mut low, mut high) = (0., both);
        for _ in 0..40 {
            let m = (low + high) / 2.;
            if covered(m) < self.area {
                low = m
            } else {
                high = m
            }
        }
        let (tip, foot) = (low, both - low);
        let [a, b, c, d, e, f] = [
            [0., 0.],
            [run * foot, rise * foot],
            [run * foot + slope, rise * foot + slope],
            [half + run * tip, height - rise * tip],
            [2. * half - run * foot, rise * foot],
            [2. * half, 0.],
        ]
        .map(|[along, away]| {
            point(match side {
                "bottom" => [along, away],
                "top" => [along, height - away],
                "right" => [away, along],
                _ => [height - away, along],
            })
        });
        let turn = u8::from(matches!(side, "bottom" | "left"));
        let arc = |radius: f64, way: u8| format!("A{0} {0} 0 0 {way}", r(radius));
        Ok(filled(
            round(self.width),
            round(self.height),
            format!(
                "M{a}{} {b}L{c}{} {d}L{e}{} {f}Z",
                arc(foot, turn),
                arc(tip, 1 - turn),
                arc(foot, turn)
            ),
        ))
    }
}

/// The first pixel center on a side is 0.25 points into a 1.1 point bevel.
/// It faces 45 degrees away from the brighter of the two diagonal lights.
pub(super) const BEVEL: f64 = 1.1;
pub(super) fn byte(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    format!("{:02x}", super::nearest(value.clamp(0., 255.)) as u8)
}
type Rgb = [f64; 3];
pub(super) fn brightest(edge: Rgb, fill: Rgb) -> String {
    let share = FRAC_1_SQRT_2 * look_cos((0.25 / BEVEL) * (PI / 2.));
    let mut out = String::from("#");
    for (seen, base) in edge.into_iter().zip(fill) {
        out += &byte(base + (seen - base) / share)
    }
    out
}
pub(super) fn between([ground, other]: [Rgb; 2], [color, second]: [Rgb; 2]) -> String {
    let total = |v: Rgb| v.into_iter().sum::<f64>();
    let through = (total(second) - total(color)) / (total(other) - total(ground));
    let mut out = String::from("#");
    for (v, g) in color.into_iter().zip(ground) {
        out += &byte((v - through * g) / (1. - through))
    }
    out + &byte(255. * (1. - through))
}
pub(super) fn opacity(from: Rgb, to: Rgb, base: Rgb) -> f64 {
    let delta = |i: usize| from[i] - base[i];
    let at = (1..3).fold(0, |best, i| {
        if delta(i).abs() > delta(best).abs() {
            i
        } else {
            best
        }
    });
    round((to[at] - base[at]) / delta(at))
}
pub(super) fn whole(start: f64, size: f64) -> [f64; 4] {
    let from = round(start).floor();
    let to = round(start + size).ceil();
    [from, to - from, start - from, to - start - size]
}
pub(super) fn size_name(size: &str) -> String {
    let mut out = String::new();
    for ch in size.chars() {
        if ch.is_ascii_uppercase() {
            out.push('-')
        }
        out.push(ch.to_ascii_lowercase())
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Mark {
        Mark {
            width: 12.,
            height: 10.,
            area: 18.,
            top: 4.,
            bottom: 5.,
            left: 4.,
            right: 5.,
        }
    }
    #[test]
    fn paths_match_the_measured_table_generator() {
        for (kind, side, arg, view, expected, stroke) in [
            (
                "apartArrows",
                "",
                1.,
                "0 0 12 10",
                "M4.54 0.5H0.5V4.54M0.5 0.5L4.98 4.98M7.46 11.5H11.5V7.46M11.5 11.5L7.02 7.02",
                Some(1.00),
            ),
            (
                "bubbleArrow",
                "bottom",
                0.,
                "0 0 12 4",
                "M0 0A4.48 4.48 0 0 1 3.17 1.31L5.76 3.9A0.34 0.34 0 0 0 6.24 3.9L8.83 1.31A4.48 4.48 0 0 1 12 0Z",
                None,
            ),
            (
                "check",
                "",
                0.,
                "0 0 12 10",
                "M0.57 4L5 9.43L11.43 5",
                Some(1.15),
            ),
            (
                "chevron",
                "down",
                0.,
                "0 0 12 10",
                "M0.4 0.4L5 9.6L11.6 0.4",
                Some(0.81),
            ),
            (
                "cross",
                "",
                0.,
                "0 0 12 10",
                "M0.3 0.3L11.7 9.7M11.7 0.3L0.3 9.7",
                Some(0.60),
            ),
            (
                "disc",
                "",
                0.,
                "0 0 12 12",
                "M0 6A6 6 0 1 1 12 6A6 6 0 1 1 0 6Z",
                None,
            ),
            (
                "magnifier",
                "",
                0.,
                "0 0 12 10",
                "M4 0.3A3.7 3.7 0 1 1 4 7.7A3.7 3.7 0 1 1 4 0.3ZM6.97 6.2L11.7 9.7",
                Some(0.61),
            ),
            ("minus", "", 0., "0 0 12 10", "M0.77 5L11.23 5", Some(1.54)),
            (
                "plus",
                "",
                0.,
                "0 0 12 10",
                "M0.43 5L11.57 5M6 0.43L6 9.57",
                Some(0.87),
            ),
            (
                "question",
                "",
                0.,
                "0 0 12 10",
                "M0.46 4A3.54 3.54 0 0 1 7.54 4C7.54 4.75 5 4.75 5 5.5L5 6.54M4.46 9A0.54 0.54 0 1 1 5.54 9A0.54 0.54 0 1 1 4.46 9",
                Some(0.92),
            ),
            (
                "ring",
                "",
                0.,
                "0 0 12 10",
                "M0.25 5a5.75 5.75 0 1 1 11.5 0a5.75 5.75 0 1 1 -11.5 0",
                Some(0.50),
            ),
            (
                "sideChevron",
                "right",
                0.,
                "0 0 12 10",
                "M0.36 0.36L11.64 5L0.36 9.64",
                Some(0.72),
            ),
            (
                "star",
                "",
                15.,
                "0 0 15 15",
                "M7.5 7.76L8.4 10.52L11.31 10.52L8.95 12.23L9.85 15L7.5 13.29L5.15 15L6.05 12.23L3.69 10.52L6.6 10.52Z",
                None,
            ),
            (
                "triangle",
                "left",
                0.,
                "0 0 12 10",
                "M0 5L12 0L12 10Z",
                None,
            ),
        ] {
            let mut m = sample();
            if kind == "bubbleArrow" {
                m.height = 4.
            }
            let g = m
                .draw(kind, side, arg, [[4., 7.], [8., 10.]])
                .expect("drawable");
            assert_eq!(g.view, view, "{kind}");
            assert_eq!(g.path, expected, "{kind}");
            assert_eq!(g.stroke, stroke, "{kind}");
        }
    }
    #[test]
    fn impossible_stroke_is_an_error() {
        let mut m = sample();
        m.area = -1.;
        assert_eq!(
            m.side(true).expect_err("negative area"),
            "no stroke covers -1"
        );
    }
    #[test]
    fn translucent_colors_and_degenerate_channels() {
        assert_eq!(brightest([255., 0., 128.], [100., 100., 128.]), "#ff0080");
        assert_eq!(
            between([[0.; 3], [200.; 3]], [[50.; 3], [150.; 3]]),
            "#64646480"
        );
        assert_eq!(
            opacity([100., 0., 0.], [40., 100., 0.], [0., 100., 0.]),
            0.4
        );
        assert!(opacity([0.; 3], [0.; 3], [0.; 3]).is_nan());
        assert_eq!(byte(f64::NAN), "NaN");
    }
    #[test]
    fn placement_preserves_fractional_padding() {
        assert_eq!(whole(-1.25, 3.5), [-2., 5., 0.75, 0.75]);
        assert_eq!(size_name("extraLarge"), "extra-large");
    }
}
