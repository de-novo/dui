//! UIActivityIndicatorView: eight capsules around the middle, in the color UIKit answers for the
//! view, each at the opacity its picture shows. SwiftUI puts the words of a ring under it.
use super::*;

/// The width of a capsule from its area and height: area = height·width − (1 − π/4)·width².
fn capsule(area: f64, height: f64) -> f64 {
    let corners = 1. - std::f64::consts::FRAC_PI_4;
    round((height - (height * height - 4. * corners * area).sqrt()) / (2. * corners))
}

/// The boxes of a ring as large as in one case and of its top tick. UIKit draws the largest
/// ring smaller than its view, from the view's corner.
struct Size {
    width: f64,
    tick: F,
}
fn size(f: &Facts, id: &str, frame: Rect) -> Read<Size> {
    let tick = f.probe(id, "tick")?;
    let seen = f.seen(id, "tick", "light")?;
    let across = capsule(seen.n("area")?, seen.n("height")?);
    let middle = tick.n("topX")? - frame.x;
    let tick = obj! {
        left: round(middle - across / 2.), top: round(tick.n("y")? - frame.y), width: across, height: tick.n("height")?,
        borderRadius: across / 2., transformOriginY: middle,
    };
    Ok(Size {
        width: frame.width,
        tick,
    })
}

pub(super) fn progress_ring(f: &Facts) -> Read<F> {
    let id = "progress-ring";
    let medium = size(f, id, f.frame(id)?)?;
    let large = size(f, "progress-ring.large", f.frame("progress-ring.large")?)?;
    let picture = f
        .parts("empty-state.loading")?
        .at("pictures")
        .nth(0)?
        .rect()?;
    let loading = size(f, "empty-state.loading", picture)?;
    let others = [("large", &large), ("loading", &loading)];
    let sized =
        |of: &dyn Fn(&Size) -> F| others.map(|(name, one)| rule([format!("size:{name}")], of(one)));
    let color = f.parts(id)?.at("color");
    let window = &f.window()?[0];
    f.add(
        "ringTick",
        obj! { _: color, source: "measured", author: "accentColor" },
    )?;
    let full = hex(over(channels(color.s("light")?), channels(window)));
    let mut ticks = Vec::new();
    for turn in 0..8 {
        let seen = f.seen(id, &format!("tick{turn}"), "light")?;
        let seen = seen
            .text()
            .ok_or_else(|| format!("{id} has no tick{turn} in light"))?;
        let style = obj! {
            position: "absolute", _: medium.tick, background: format!("$ringTick/{}", js_text(opacity(&full, seen, window))),
            transformOriginX: "50%", transform: obj! { rotate: turn * 45 },
        };
        ticks.push(obj! { name: "tick", style: style, when: sized(&|one| one.tick.clone()) });
    }
    let words = [
        f.probe("progress-ring.value", "words.label")?,
        f.probe("progress-ring.value", "words.value")?,
    ];
    let top = |one: &F| Ok::<_, String>(one.n("y")? - one.n("top")?);
    // A text under the ring, `above` points under what stands over it.
    let word = |slot: &str, one: &F, above: f64| {
        let style = obj! {
            fontSize: one.n("fontSize")?, fontWeight: weight_of(one), lineHeight: one.n("lineHeight")?,
            marginTop: round(top(one)? - above), color: "$secondaryLabel",
        };
        Ok::<_, String>(line(slot, style))
    };
    let end = top(&words[0])? + words[0].n("lineHeight")?;
    let square = |one: &Size| obj! { square: one.width };
    let root = obj! {
        name: "progress",
        style: obj! { direction: "column", alignItems: "center" },
        parts: [
            obj! {
                name: "ring",
                source: "measured",
                style: obj! { position: "relative", shrink: 0, _: square(&medium) },
                when: sized(&square),
                parts: ticks,
            },
            obj! {
                name: "words",
                source: "measured",
                only: ["slot:label|value-label"],
                style: obj! { direction: "column", alignItems: "center" },
                parts: [word("label", &words[0], medium.width)?, word("value-label", &words[1], end)?],
            },
        ],
    };
    Ok(obj! {
        source: "ring",
        open: [
            obj! { if: ["has:value"], what: "The value, which a ring of UIKit does not show" },
            unmeasured("The words under a large ring", &["slot:label|value-label", "size:large"]),
            note("The turning of the ticks is motion; the frame UIKit shows at rest is drawn"),
        ],
        root: root,
    })
}
