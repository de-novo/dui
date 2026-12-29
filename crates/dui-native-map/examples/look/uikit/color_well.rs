//! The color well of an iPhone: a wheel of hues that fades to its middle, and over it the chosen
//! color in a ring of the window's own color. Without a color the wheel is all there is.
use super::*;
use fills::{layers, middle, percent, stop, wheel};

const ID: &str = "color-button";
const EMPTY: &str = "color-button.empty";
const HUES: u8 = 24;
/// How far from the middle the host reads the hues.
const READ: f64 = 12.5;

/// A hue at the edge of the wheel, from the color a little inside, where some of the middle shows.
fn hue_of(f: &Facts, at: u8, middle: &str, radius: f64) -> Read<String> {
    let inside = 1. - READ / radius;
    let name = format!("hue{at}");
    let seen = f.probe(EMPTY, &name)?;
    let read = channels(
        seen.text()
            .ok_or_else(|| format!("{EMPTY} has no color of {name}"))?,
    );
    let under = channels(middle);
    let edge = (0..3)
        .map(|i| marks::byte((f64::from(read[i]) - inside * f64::from(under[i])) / (1. - inside)));
    Ok(format!("#{}", edge.collect::<String>()))
}
fn hues(f: &Facts, center: &str, radius: f64) -> Read<F> {
    let mut around = Vec::new();
    for at in 0..HUES {
        let token = format!("colorWellHue{}", char::from(b'A' + at));
        let hue = hue_of(f, at, center, radius)?;
        f.add_pair(&token, &[hue.clone(), hue], "measured")?;
        around.push(format!("${token}"));
    }
    let stops = [
        stop(center, percent(0.)),
        stop(&format!("{center}00"), percent(100.)),
    ];
    let fade = obj! { kind: "radialGradient", shape: "circle", extent: "closestSide", center: middle(), stops: stops };
    Ok(layers([wheel(&around), fade]))
}

pub(super) fn color_button(f: &Facts) -> Read<F> {
    let width = f.frame(ID)?.width;
    // The host leaves out the first pixel, in which the edge mixes both colors.
    let (ring, color) = (
        f.place(ID, "ring")?.x.floor(),
        f.place(ID, "color")?.x.floor(),
    );
    let word = f.probe(&format!("{ID}.label"), "words.label")?;
    let circle = |inset: f64, background: F| {
        let side = round(width - 2. * inset);
        let radius = round(width / 2. - inset);
        obj! { position: "absolute", left: inset, top: inset, width: side, height: side, borderRadius: radius, background: background }
    };
    let center = f.probe(EMPTY, "color")?.s("color")?.to_owned();
    let wheel = obj! {
        position: "relative", width: width, height: width, shrink: 0, borderRadius: width / 2.,
        fillLayers: hues(f, &center, width / 2.)?,
    };
    let own = text(&f.color_of("colorWellRing", ID, "ring")?);
    let root = obj! {
        name: "row",
        source: "measured",
        style: obj! { alignItems: "center", color: "$label" },
        when: [rule(["slot:label"], obj! { width: "fill" })],
        parts: [
            line("label", obj! { fontSize: word.n("fontSize")?, grow: 1, shrink: 1, minWidth: 0 }),
            obj! {
                name: "well",
                style: wheel,
                parts: [
                    obj! { name: "ring", only: ["accent:any"], style: circle(ring, own) },
                    obj! { name: "color", only: ["accent:any"], style: circle(color, chosen("accentColor", "#ffffff")) },
                ],
            },
        ],
    };
    Ok(obj! {
        source: "colorWell",
        open: [note("The color of a well that is off, which UIKit draws like one that is on"), unmeasured("A color that is partly clear", &[])],
        root: root,
    })
}
