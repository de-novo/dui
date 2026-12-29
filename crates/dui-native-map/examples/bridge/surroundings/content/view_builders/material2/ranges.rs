//! Sliders and progress.
use super::*;

/// The knob is 20dp wide on a track of 4dp, whose round ends lie outside the way of the knob.
const KNOB: f64 = 20.;
const TRACK: f64 = 4.;
const CAP: f64 = TRACK / 2.;
/// The middle of the knob stands this far from the ends of the view at 0 and at 100%.
const SIDE: f64 = 16.;
const MARK: f64 = 2.;

fn amount(of: &str, plus: f64) -> Outcome {
    helper("amount", text(of), numeric(plus), NONE, NONE)
}
fn line(name: &str, edges: Js, background: &str, disabled: &str) -> Js {
    let place = js!({ position: "absolute", top: ((KNOB - TRACK) / 2.), height: TRACK });
    js!({
        name: name,
        style: (spread(spread(place, edges), js!({ background: background }))),
        when: [(on!(["disabled"], { background: disabled }))],
    })
}
fn active(name: &str, edges: Js) -> Js {
    line(name, edges, "$primary", "$onSurface/0.32")
}
fn inactive(name: &str, edges: Js) -> Js {
    line(name, edges, "$primary/0.24", "$onSurface/0.12")
}

/// The track ends at a knob that lets the page through, which is drawn here in the color that it
/// has on the page.
fn knob(name: &str, of: &str) -> Outcome {
    Ok(js!({
        name: name,
        style: {
            position: "absolute",
            top: 0,
            left: (amount(of, -KNOB / 2.)?),
            square: KNOB,
            borderRadius: ROUND,
            background: "$primary",
            // The library paints this shadow itself, not the light of the screen: a dark rim of
            // the knob, a pixel lower than it, that fades within two pixels.
            boxShadow: "0px 0.5px 1px 0.5px #00000044",
        },
        when: [(on!(["disabled"], { background: "$markDisabled" }))],
    }))
}

/// The highlight around the knob; a finger grows it to the same circle.
fn highlight(state: &str) -> Outcome {
    Ok(js!({
        name: "halo",
        only: [state, "!disabled"],
        style: {
            position: "absolute",
            top: (KNOB / 2. - 24.),
            left: (amount("value", -24.)?),
            square: 48,
            borderRadius: ROUND,
            background: "$primary/0.145",
        },
    }))
}

/// A round mark at each step and at both ends of the way of the knob, on what is chosen of the
/// track and on the rest. The knob covers the marks at its own place.
struct Marks {
    steps: Js,
    active: Js,
    quiet: Js,
}
impl Marks {
    fn new() -> Result<Self, Js> {
        let size = js!({ size: MARK, top: ((KNOB - MARK) / 2.), cap: CAP, gap: 0 });
        Ok(Self {
            steps: shared("steps", "stepMarks", &[size])?,
            active: js!(["$onPrimary/0.54", "$onPrimary/0.12"]),
            quiet: js!(["$primary/0.54", "$onSurface/0.12"]),
        })
    }
    fn before(&self, of: &str, colors: Js) -> Outcome {
        pair(self.steps.need("before"), text(of), colors)
    }
    fn between(&self) -> Outcome {
        single(self.steps.need("between"), self.active)
    }
    fn after(&self) -> Outcome {
        pair(self.steps.need("after"), text("rest"), self.quiet)
    }
}

fn rail(facts: Facts, id: &str, parts: Js, defaults: Js) -> Outcome {
    let height = need(facts.size(id)?, "height");
    let row = facts.probe(id, "row")?;
    row.need("filter");
    let mut start = NONE;
    // Each run is read, so a broken one behind the start is refused too.
    for run in entries(row) {
        let paint = taken(run, 2)?;
        if start == NONE && !equal(paint, text("#00000000")) {
            start = run
        }
    }
    agrees(SIDE - CAP, at(start, 0), "the start of the track")?;
    let root = js!({
        name: "target",
        style: {
            width: "fill",
            minWidth: 96,
            height: height,
            justifyContent: "center",
            direction: "column",
        },
        parts: [{ name: "rail", style: { height: KNOB, marginX: SIDE }, parts: parts }],
    });
    Ok(js!({ root: root, defaults: defaults }))
}
/// The round ends of the track.
fn start(edges: Js) -> Js {
    spread(
        edges,
        js!({ borderTopLeftRadius: CAP, borderBottomLeftRadius: CAP }),
    )
}
fn end(edges: Js) -> Js {
    spread(
        edges,
        js!({ borderTopRightRadius: CAP, borderBottomRightRadius: CAP }),
    )
}

pub(super) fn slider(from: Js, facts: Facts) -> Outcome {
    facts.paint("slider-focused", "halo", "$primary/0.145")?;
    let marks = Marks::new()?;
    let parts = js!([
        (active(
            "active",
            start(js!({ left: (-CAP), right: (amount("rest", 0.)?) }))
        )),
        (inactive(
            "inactive",
            end(js!({ left: (amount("value", 0.)?), right: (-CAP) }))
        )),
        (marks.before("value", marks.active)?),
        (marks.after()?),
        (highlight("focused")?),
        (highlight("pressed")?),
        (knob("handle", "value")?),
    ]);
    let known = from.need("base").need("slider").need("defaults");
    rail(facts, "slider", parts, spread(known, js!({ steps: 0 })))
}

pub(super) fn range_slider(from: Js, facts: Facts) -> Outcome {
    let marks = Marks::new()?;
    let chosen = js!({ left: (amount("start", 0.)?), right: (amount("rest", 0.)?) });
    let parts = js!([
        (inactive(
            "before",
            start(js!({ left: (-CAP), width: (amount("start", CAP)?) }))
        )),
        (active("active", chosen)),
        (inactive(
            "after",
            end(js!({ left: (amount("value", 0.)?), right: (-CAP) }))
        )),
        (marks.before("start", marks.quiet)?),
        (marks.between()?),
        (marks.after()?),
        (knob("start-handle", "start")?),
        (knob("end-handle", "value")?),
    ]);
    let known = from.need("compose").need("range-slider");
    rail(facts, "range-slider", parts, known.need("defaults"))
}

fn known() -> Js {
    js!(["has:value", "!indeterminate"])
}

/// The bar has straight ends and no room between what is done and the rest.
pub(super) fn progress_bar(from: Js, facts: Facts) -> Outcome {
    let id = "progress-bar";
    let size = facts.size(id)?;
    let (width, height) = (number(size, "width"), need(size, "height"));
    let row = facts.probe(id, "row")?;
    let (done, rest) = (taken(row, 0)?, at(row, 1));
    agrees(0.4 * width, at(done, 1), "the end of the bar")?;
    agrees(0.4 * width, at(rest, 0), "the start of the rest")?;
    let indicator = js!({
        name: "indicator",
        only: (known()),
        style: {
            position: "absolute",
            top: 0,
            height: height,
            left: 0,
            width: (amount("value", 0.)?),
            background: "$primary",
        },
    });
    Ok(js!({
        root: {
            name: "bar",
            style: { height: height, minWidth: 80, width: "fill", background: "$progressTrack" },
            parts: [indicator],
        },
        open: (from.need("base").need(id).need("open")),
    }))
}

/// The ring has no track, and its ends are straight.
pub(super) fn progress_ring(from: Js, facts: Facts) -> Outcome {
    let id = "progress-ring";
    let width = need(facts.size(id)?, "width");
    let first = taken(facts.probe(id, "column")?, 1)?;
    let room = agrees(4., at(first, 0), "the room around the ring")?;
    let across = as_number(width) - 2. * as_number(room);
    let indicator = js!({
        name: "indicator",
        only: (known()),
        style: { inset: room, color: "$primary" },
        arc: { size: across, stroke: 4, from: 0, to: { times: "value" } },
    });
    Ok(js!({
        root: { name: "ring", style: { square: width }, parts: [indicator] },
        open: (from.need("base").need(id).need("open")),
    }))
}
