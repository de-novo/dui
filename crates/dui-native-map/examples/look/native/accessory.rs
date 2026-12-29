//! The accessory gauges of SwiftUI (GaugeStyle.accessoryLinear, accessoryCircular and their
//! capacity styles), which iOS and macOS draw with the same shapes. The hosts of both measured them.
use super::fills::{dp, layers, stop};
use super::*;

const LINEAR: &str = "accessory-linear";
const CAPACITY: &str = "accessory-linear-capacity";
const OPEN_RING: &str = "accessory-circular";
const RING: &str = "accessory-circular-capacity";
/// The condition of all these styles.
pub(crate) const ACCESSORY: &str = "variant:accessory-linear|accessory-linear-capacity|accessory-circular|accessory-circular-capacity";
/// The font of the numbers beside the bar: the rounded one that every Apple system has installed.
const ROUNDED: &str = ".SF NS Rounded, ui-rounded, system-ui";
/// What SwiftUI leaves between two views without being told. The bar begins that far from its number.
const SPACE: i32 = 8;
/// The width of the text in the middle of a ring. SwiftUI makes a longer one smaller until it fits
/// 0.7 of the width of the ring, 58 points, as pictures of nine texts with 16 pixels for a point show.
const INSIDE: f64 = 40.6;
/// The place of the name under an open ring: "Speed" with 34.1 pt fits, "Tempe…" does not.
const UNDER: f64 = 35.;

/// What the two systems give these gauges: the color of the texts and of the marks, that of the
/// value under a bar, and the fonts of the value in the two rings, which no size of the system has.
pub(crate) struct Look {
    /// What the host adds to the name of the case with only a name.
    pub bare: &'static str,
    pub color: &'static str,
    pub mark: &'static str,
    pub second: &'static str,
    /// The bar under a name.
    pub bar: F,
    pub open: F,
    pub whole: F,
    /// What a smaller name in a ring has besides.
    pub name: F,
}

fn id(style: &str) -> String {
    format!("gauge.{style}")
}
fn slot(name: &str, style: F) -> F {
    let style = obj! { whiteSpace: "nowrap", _: style };
    obj! { name: name, only: [format!("slot:{name}")], source: "measured", style: style, slot: name }
}
fn type_of(one: &F) -> Read<F> {
    let weight = builders::weight(one.s("weight")?)?;
    Ok(obj! { fontSize: one.n("fontSize")?, lineHeight: one.n("lineHeight")?, fontWeight: weight })
}
/// The texts a style does not draw. Without a place here they would stand after the gauge.
fn silent(style: &str, slots: &[&str]) -> Vec<F> {
    let hidden = |slot: &&str| {
        let only = [format!("variant:{style}"), format!("slot:{slot}")];
        obj! { name: format!("no-{slot}"), only: only, source: "measured", style: obj! { display: "none" }, slot: *slot }
    };
    slots.iter().map(hidden).collect()
}

/// Hides a circle around a point of the box.
fn without(radius: f64, x: F, y: F) -> F {
    let edge = |color, value: f64| stop(color, dp(round(value)));
    let length = dp(2. * radius);
    layers([obj! {
        kind: "radialGradient", shape: "circle", extent: "farthestSide", radius: obj! { x: &length, y: &length }, center: obj! { x: x, y: y },
        stops: [edge("#00000000", radius - 0.25), edge("#000000ff", radius + 0.25)],
    }])
}
fn dot(left: impl Value, top: f64, size: f64, look: &Look) -> F {
    let style = obj! { position: "absolute", left: left, top: top, square: size, borderRadius: size / 2., background: look.mark };
    obj! { name: "dot", source: "measured", style: style }
}

/// A bar with a dot at the value and a space around the dot.
fn linear(f: &Facts, look: &Look) -> Read<F> {
    let id = &id(LINEAR);
    let bar = f.probe(&format!("{id}{}", look.bare), "bar")?;
    let run = |at: usize| {
        Ok::<_, String>([0, 1].map(|i| {
            bar.items()[at]
                .items()
                .get(i)
                .and_then(F::number)
                .unwrap_or(f64::NAN)
        }))
    };
    if bar.items().len() < 3 {
        return Err(format!("{id}{} has no bar around a dot", look.bare));
    }
    let (before, middle, after) = (run(0)?, run(1)?, run(2)?);
    let number = f.probe(id, "words.minimum")?;
    let height = f.frame(id)?.height;
    let size = middle[1];
    // From the middle of the dot to where the bar goes on.
    let apart = round((after[0] - before[0] - before[1]) / 2.);
    let gap = round(f.place(id, "filled")?.x - number.rect()?.right() - number.n("bearing")?);
    let end = |name| {
        Ok::<_, String>(slot(
            name,
            obj! { _: type_of(&number)?, fontFamily: ROUNDED },
        ))
    };
    // The dot goes from its own middle to as far from the other end.
    let middle =
        |plus: f64| obj! { times: "value", percent: 100, dp: -size, plus: round(size / 2. + plus) };
    let side = |name: &str, place: F, corners: [&str; 2], alignment: i32| {
        let mask = without(
            apart,
            obj! { alignment: alignment },
            obj! { alignment: 0.5 },
        );
        let style = obj! {
            position: "absolute", top: 0, bottom: 0, _: place, [corners[0]]: size / 2., [corners[1]]: size / 2.,
            background: look.mark, maskLayers: mask,
        };
        obj! { name: name, source: "measured", style: style }
    };
    let parts = [
        side(
            "before",
            obj! { left: 0, width: middle(0.) },
            ["borderTopLeftRadius", "borderBottomLeftRadius"],
            1,
        ),
        side(
            "after",
            obj! { right: 0, left: middle(0.) },
            ["borderTopRightRadius", "borderBottomRightRadius"],
            0,
        ),
        dot(middle(-size / 2.), round((height - size) / 2.), size, look),
    ];
    let bar = obj! { name: "bar", style: obj! { position: "relative", grow: 1, height: height }, parts: parts };
    Ok(obj! {
        name: "linear",
        only: [format!("variant:{LINEAR}")],
        style: obj! { alignItems: "center", width: "fill", height: height, gap: gap },
        parts: arr![end("minimum-label")?, bar, end("maximum-label")?, Each(silent(LINEAR, &["label", "value-label"]))],
    })
}

/// The thin bar of iOS, as high as its filled part.
pub(crate) fn thin_bar(height: f64, fill: &str, rest: &str) -> F {
    let bar = |extra: F| obj! { height: height, borderRadius: height / 2., _: extra };
    let filled = bar(obj! { width: obj! { times: "value", percent: 100 }, background: fill });
    obj! {
        name: "track",
        source: "measured",
        style: bar(obj! { position: "relative", overflow: "hidden", background: rest }),
        parts: [obj! { name: "filled", source: "measured", style: filled }],
    }
}

/// A bar under the name and over the value, between its ends.
fn capacity(f: &Facts, look: &Look) -> Read<F> {
    let at = &id(CAPACITY);
    let [name, value, number] =
        ["words.label", "words.value", "words.minimum"].map(|probe| f.probe(at, probe));
    let (name, value, number, filled) = (name?, value?, number?, f.place(at, "filled")?);
    // What the bar reaches over and under what it draws.
    let beyond = (look.bar.at("style").n("height")? - filled.height) / 2.;
    let top = |one: &F| Ok::<_, String>(round(one.n("y")? - one.n("top")?));
    let above = round(filled.y - beyond - top(&name)? - name.n("lineHeight")?);
    let below = round(top(&value)? - filled.y - filled.height - beyond);
    let middle = obj! {
        name: "middle",
        style: obj! { direction: "column", grow: 1 },
        parts: [
            slot("label", obj! { _: type_of(&name)?, marginBottom: above }),
            look.bar.clone(),
            slot("value-label", obj! { _: type_of(&value)?, color: look.second, marginTop: below }),
        ],
    };
    Ok(obj! {
        name: "capacity",
        only: [format!("variant:{CAPACITY}")],
        style: obj! { alignItems: "center", width: "fill", gap: SPACE, color: look.color },
        parts: [slot("minimum-label", type_of(&number)?), middle, slot("maximum-label", type_of(&number)?)],
    })
}

fn whole() -> F {
    obj! { position: "absolute", left: 0, top: 0, square: "100%" }
}
fn turned(rotate: impl Value) -> F {
    obj! { _: whole(), transformOriginX: "50%", transformOriginY: "50%", transform: obj! { rotate: rotate } }
}
/// The text in the middle of a ring.
fn inside(name: &str, only: &[&str], digits: &F) -> F {
    let fit = obj! { display: "block", width: INSIDE, textAlign: "center", textFit: "grow-shrink", textFitMaximumSize: "100%", lineHeight: "normal", _: digits };
    obj! {
        name: "inside",
        only: only.to_vec(),
        style: obj! { _: whole(), alignItems: "center", justifyContent: "center" },
        parts: [slot(name, fit)],
    }
}
fn stroke_of(f: &Facts, at: &str) -> Read<f64> {
    let across = f.probe(at, "across")?;
    across
        .nth(0)?
        .nth(1)?
        .number()
        .ok_or_else(|| format!("{at} has no stroke"))
}

/// A ring that is open at the bottom, with a dot at the value and a space around the dot. `end` is
/// how far each end stands from the top, in turns, measured from the pictures.
fn open_ring(f: &Facts, look: &Look, ring: &str, end: f64, numbered: bool) -> Read<F> {
    let at = &id(OPEN_RING);
    let width = f.frame(at)?.width;
    let stroke = stroke_of(f, at)?;
    let turn = obj! { times: "value", by: 720. * end, plus: -360. * end };
    // Turned back to where the ring begins.
    let start = obj! { times: "value", by: -720. * end };
    let name = f.probe(&format!("{at}{}", look.bare), "words.label")?;
    let number = f.probe(at, "words.maximum")?;
    let low = |slot_name: &str, side: F, one: &F| {
        let top = round(one.n("y")? - one.n("top")?);
        Ok::<_, String>(slot(
            slot_name,
            obj! { _: type_of(one)?, position: "absolute", top: top, _: side },
        ))
    };
    let edge = round(width - number.rect()?.right() - number.n("bearing")?);
    let hole = without(
        round(0.86 * stroke),
        obj! { alignment: 0.5 },
        obj! { alignment: 0, offset: dp(stroke / 2.) },
    );
    let arc = obj! { size: width, stroke: stroke, from: 0, to: 2. * end, round: true };
    let track = obj! { name: "ring", source: "measured", style: obj! { _: turned(start), color: look.mark }, arc: arc };
    let last = if numbered {
        silent(OPEN_RING, &["label"])
    } else {
        let place = obj! {
            left: (width - UNDER) / 2., width: UNDER, display: "block", textAlign: "center", overflow: "hidden",
            inlineTruncation: "ellipsis", truncationPosition: "end-filled",
        };
        vec![low("label", place, &name)?]
    };
    let numbers = if numbered {
        "slot:minimum-label|maximum-label"
    } else {
        "!slot:minimum-label|maximum-label"
    };
    Ok(obj! {
        name: ring,
        only: arr![format!("variant:{OPEN_RING}"), numbers],
        style: obj! { position: "relative", square: width, color: look.color },
        parts: arr![
            obj! { name: "around-dot", style: obj! { _: turned(&turn), maskLayers: hole }, parts: [track] },
            obj! { name: "at-dot", style: turned(&turn), parts: [dot(round((width - stroke) / 2.), 0., stroke, look)] },
            inside("value-label", &[], &look.open),
            low("minimum-label", obj! { left: edge }, &number)?,
            low("maximum-label", obj! { right: edge }, &number)?,
            Each(last),
        ],
    })
}

/// A whole ring, filled from its top. Its ends are drawn over it once more, as SwiftUI does.
fn whole_ring(f: &Facts, look: &Look) -> Read<F> {
    let at = &id(RING);
    let width = f.frame(at)?.width;
    let stroke = stroke_of(f, at)?;
    let arc = |part: &str, to: F, color: &str| {
        let arc = obj! { size: width, stroke: stroke, from: 0, to: to };
        obj! { name: part, source: "measured", style: obj! { _: whole(), color: color }, arc: arc }
    };
    let end = |rotate: F| obj! { name: "end", style: turned(rotate), parts: [dot(round((width - stroke) / 2.), 0., stroke, look)] };
    Ok(obj! {
        name: "whole-ring",
        only: [format!("variant:{RING}")],
        style: obj! { position: "relative", square: width, color: look.color },
        parts: arr![
            arc("rest", F::numeric(1.), &format!("{}/0.35", look.mark)),
            arc("filled", obj! { times: "value" }, look.mark),
            end(F::numeric(0.)),
            end(obj! { times: "value", by: 360 }),
            inside("value-label", &[], &look.whole),
            inside("label", &["!slot:value-label"], &obj! { _: look.whole, _: look.name }),
            Each(silent(RING, &["label", "minimum-label", "maximum-label"])),
        ],
    })
}

/// The part of each style.
pub(crate) fn gauges(f: &Facts, look: &Look) -> Read<Vec<F>> {
    Ok(vec![
        linear(f, look)?,
        capacity(f, look)?,
        // With numbers at its ends, and with only the name between them.
        open_ring(f, look, "open-ring", 1. / 3., true)?,
        open_ring(f, look, "wider-ring", 0.378, false)?,
        whole_ring(f, look)?,
    ])
}
pub(crate) fn open() -> [F; 2] {
    [
        obj! { if: [format!("variant:{OPEN_RING}|{RING}")], what: "The digits of a number that is made smaller, which stand up to a quarter of a point from those of SwiftUI" },
        obj! { if: [format!("variant:{RING}")], what: "The faint shadow at the end of the filled part of a ring, and where its two ends lie over the ring" },
    ]
}
