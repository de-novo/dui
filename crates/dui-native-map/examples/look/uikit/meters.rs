//! The gauge. SwiftUI has no labels to ask, so the places come from the pictures.
use super::*;
use accessory::{ACCESSORY, Look, gauges, thin_bar};

/// The accessory gauges, with the fonts of the value in their rings.
fn accessories(f: &Facts) -> Read<Vec<F>> {
    let at = "gauge.accessory-linear-capacity";
    // The tint of an app draws what is black or white without one.
    f.add(
        "gaugeMark",
        obj! { light: "$label", dark: "$label", source: "measured", author: "accentColor" },
    )?;
    let fill = tinted_of(f, "gaugeThinFill", at, "filled")?;
    let rest = f.color_of("gaugeThinTrack", at, "track")?;
    // A name is always made smaller, to sizes that UIKit sets with wider letters.
    let spacing = f.spacing.at("15").number().unwrap_or(0.);
    gauges(
        f,
        &Look {
            bare: ".bare",
            color: "$label",
            mark: "$gaugeMark",
            second: "$secondaryLabel",
            bar: thin_bar(f.place(at, "filled")?.height, &fill, &rest),
            open: obj! { fontSize: 24, marginBottom: 2, fontWeight: 500 },
            whole: obj! { fontSize: 25.2, fontWeight: 500 },
            name: obj! { letterSpacing: spacing },
        },
    )
}

/// A gauge: in its default style the label is over the bar, its ends beside it, the value under it.
pub(super) fn gauge(f: &Facts) -> Read<F> {
    let id = "gauge";
    let (bare, full) = (f.place("gauge.bare", "track")?, f.place(id, "track")?);
    let (word, filled) = (f.place(id, "words.minimum")?, f.place(id, "fill")?);
    // One digit does not tell its font: the name, which is a word, does.
    let size = f.probe(id, "words.label")?.n("fontSize")?;
    // The line of a text set in the size the host matched, as SwiftUI lays it out: half points.
    let height = f
        .parts("button.filled-medium")?
        .at("titleFrame")
        .n("height")?;
    let above = round(bare.y - height);
    // The digit's own space at its right is as wide as at its left.
    let beside = nearest(filled.x - word.right() - word.x);
    let small = |slot: &str| line(slot, obj! { fontSize: size });
    let plainly = |part: F| obj! { _: part, only: [format!("!{ACCESSORY}")] };
    let accessories = accessories(f)?;
    let track = obj! {
        position: "relative", grow: 1, height: full.height, borderRadius: full.height / 2., overflow: "hidden",
        background: f.color_of("gaugeTrack", id, "track")?,
    };
    let done = obj! { height: full.height, borderRadius: full.height / 2., width: share("value"), background: tinted_of(f, "gaugeFill", id, "fill")? };
    let row = obj! {
        name: "row",
        only: [format!("!{ACCESSORY}")],
        style: obj! { alignItems: "center", width: "fill", gap: beside },
        when: [rule(["slot:minimum-label|maximum-label"], obj! { height: height })],
        parts: [
            small("minimum-label"),
            obj! { name: "track", style: track, parts: [obj! { name: "fill", only: ["has:value"], style: done }] },
            small("maximum-label"),
        ],
    };
    let under = round(f.frame(id)?.height - 3. * height - above);
    let root = obj! {
        name: "gauge",
        source: "measured",
        style: obj! { direction: "column", alignItems: "center", width: "fill", color: "$label" },
        when: [rule(["variant:accessory-circular|accessory-circular-capacity"], obj! { width: "auto" })],
        parts: arr![
            Each(accessories),
            plainly(line("label", obj! { fontSize: size, lineHeight: height, marginBottom: above })),
            row,
            plainly(line("value-label", obj! { fontSize: size, lineHeight: height, marginTop: under })),
        ],
    };
    Ok(obj! {
        source: "gauge",
        open: arr![
            obj! { if: ["!has:value"], what: "The value is not known" },
            Each(accessory::open()),
            obj! { if: ["slot:marked-value-labels"], what: "The labels of marked values, which this style does not draw" },
        ],
        root: root,
    })
}
