//! The buttons of a Touch Bar that open the colors: a wheel of them, a ring for the color of a line,
//! and a letter for that of a text.
use super::colors::{hues, radial};
use super::*;
use fills::{layers, percent, stop};
use std::f64::consts::PI;

const COLOR: &str = "touch-bar-item.color";
/// Where AppKit draws the wheel of colors, and how thick its ring is.
const LEFT: f64 = 12.25;
const TOP: f64 = 5.;
const SIDE: f64 = 14.;
const RING: f64 = 1.25;
/// How much of the pale middle of the wheel is left on the way out, in percents of its radius.
const PALE: [(f64, f64); 6] = [
    (1., 0.),
    (0.55, 14.),
    (0.24, 28.),
    (0.08, 43.),
    (0.03, 57.),
    (0., 75.),
];
/// The part of that middle at a distance from it, in points.
fn pale_at(distance: f64) -> f64 {
    let at = 100. * distance / (SIDE / 2.);
    let between = PALE.windows(2).find(|pair| pair[1].1 > at);
    between.map_or(0., |pair| {
        let ((part, from), (after, to)) = (pair[0], pair[1]);
        part + (after - part) * (at - from) / (to - from)
    })
}
fn part_of(color: &str, part: f64) -> String {
    format!("{color}/{}", js_text(part))
}

pub(super) fn colors(f: &Facts) -> Read<F> {
    let around = hues(f, "touchHue", COLOR, 12)?;
    let pale = f.color("touchHueMiddle", COLOR, "middle")?;
    let conic = fills::wheel(&around);
    let glow = PALE.map(|(part, at)| {
        let color = if part == 1. {
            pale.clone()
        } else {
            part_of(&pale, part)
        };
        stop(&color, percent(at))
    });
    let fill = f.color("touchButton", COLOR, "fill")?;
    let idle = f.color("touchButtonDisabled", &format!("{COLOR}-disabled"), "fill")?;
    let fades = || [rule(["disabled"], obj! { opacity: 0.5 })];
    let circle = |fill: F| {
        obj! {
            position: "absolute", pixelSnapping: "half-down", left: LEFT, top: TOP, width: SIDE, height: SIDE,
            borderRadius: SIDE / 2., fillLayers: fill,
        }
    };
    let square = |outset: f64, more: F| {
        let side = SIDE + 2. * outset;
        obj! { position: "absolute", left: LEFT - outset, top: TOP - outset, width: side, height: side, _: more }
    };
    let part = |name: &str, only: &[&str], style: F| {
        obj! { name: name, source: "measured", only: only.to_vec(), style: style }
    };
    let ring = "variant:color-stroke";
    let frame = f.frame(COLOR)?;
    let parts = arr![
        part(
            "wheel",
            &["variant:color"],
            circle(layers([conic.clone(), radial(glow.into())]))
        ),
        // Half of the button over the whole wheel: two layers of paint that each fade are not the same.
        part(
            "faded",
            &["variant:color", "disabled"],
            square(1., obj! { background: part_of(&idle, 0.5) })
        ),
        obj! { name: "ring", source: "measured", only: [ring], when: fades(), style: circle(layers([conic])) },
        part(
            "inside",
            &[ring],
            square(
                -RING,
                obj! { borderRadius: SIDE / 2. - RING, background: &fill }
            )
        ),
        Each(letter(f, &around, &pale, &fades)?),
    ];
    Ok(obj! {
        name: "colors",
        source: "measured",
        only: ["variant:color|color-stroke|color-text"],
        style: obj! { position: "relative", width: frame.width, height: frame.height, borderRadius: CORNER, background: &fill },
        when: [
            rule(["variant:color-text"], obj! { width: f.frame("touch-bar-item.color-text")?.width }),
            rule(["disabled"], obj! { background: &idle }),
        ],
        parts: parts,
    })
}
const CORNER: f64 = 6.;

/// The strokes of a letter A in short pieces, each in the color that the wheel has in its
/// direction from the middle of the letter, and over it the part of the pale middle there.
fn letter(f: &Facts, around: &[String], pale: &str, fades: &dyn Fn() -> [F; 1]) -> Read<Vec<F>> {
    const MIDDLE: [f64; 2] = [5., 5.9];
    const PIECES: u32 = 8;
    const STROKES: [[f64; 4]; 3] = [
        [0.9, 11., 4.5, 0.9],
        [4.5, 0.9, 8.1, 11.],
        [2., 7.7, 7., 7.7],
    ];
    // The hues come before the pale pieces. Hues in the order of the wheel, parts as they are met.
    let mut hues: Vec<(usize, String)> = Vec::new();
    let mut pales: Vec<(f64, String)> = Vec::new();
    fn add<K: PartialEq>(paths: &mut Vec<(K, String)>, key: K, d: &str) {
        match paths.iter_mut().find(|(own, _)| *own == key) {
            Some((_, path)) => path.push_str(d),
            None => paths.push((key, d.to_owned())),
        }
    }
    for [x, y, end_x, end_y] in STROKES {
        let at = |share: f64| {
            [
                round(x + (end_x - x) * share),
                round(y + (end_y - y) * share),
            ]
        };
        let point = |share: f64| at(share).map(js_text).join(" ");
        for piece in 0..PIECES {
            let share = |part: f64| (f64::from(piece) + part) / f64::from(PIECES);
            let [at_x, at_y] = at(share(0.5));
            let turn = (at_x - MIDDLE[0]).atan2(MIDDLE[1] - at_y) / (2. * PI);
            let step = nearest((turn + 1.) * 12.) as usize % 12;
            let d = format!("M{}L{}", point(share(0.)), point(share(1.)));
            add(&mut hues, step, &d);
            let distance = (at_x - MIDDLE[0]).hypot(at_y - MIDDLE[1]);
            let part = rounded_to(pale_at(distance), 10.);
            if part != 0. {
                add(&mut pales, part, &d);
            }
        }
    }
    let hues = hues
        .into_iter()
        .map(|(step, d)| (step.to_string(), d, around[step].clone()));
    let pales = pales.into_iter().map(|(part, d)| {
        (
            format!("pale-{}", js_text(10. * part)),
            d,
            part_of(pale, part),
        )
    });
    let (left, top, width, height) = (13., 6., 9., 12.);
    let view = format!("0 0 {} {}", js_text(width), js_text(height));
    let draw = |(name, d, color): (String, String, String)| {
        let glyph = format!("touch-letter-{name}");
        f.draw(
            &glyph,
            obj! { viewBox: &view, d: d, source: "drawn", stroke: 1.25 },
        )?;
        Ok(obj! {
            name: "letter",
            source: "measured",
            only: ["variant:color-text"],
            glyph: &glyph,
            style: obj! { position: "absolute", left: left, top: top, width: width, height: height, color: color },
            when: fades(),
        })
    };
    hues.chain(pales).map(draw).collect()
}
