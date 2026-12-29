//! Sliders and progress, whose shapes are the newer ones that `compose` draws too.
use super::*;
use std::f64::consts::PI;
use steps::{Colors, StepMarks};

/// The middle of the handle stands this far from the ends of the view at 0 and at 100%, and the
/// track goes on for the size of its corner.
const SIDE: f64 = 22.;
const CORNER: f64 = 8.;
/// The room between the middle of a handle and the track on each side of it.
const GAP: f64 = 6.;

/// The rails of `compose`, without steps and with them, on the library's measures; `place` puts
/// the parts of one.
fn rails(
    compose: Js,
    facts: Facts,
    id: &str,
    handles: &[&str],
    place: impl Fn(Js) -> Result<(), Js>,
) -> Outcome {
    let entry = clone_value(compose)?;
    let root = entry.need("root");
    let mut first = NONE;
    // Each run is read, so a broken one behind the start is refused too.
    for run in each(facts.probe(id, "row")?, "filter") {
        if as_number(taken(run, 0)?) >= 14. && first == NONE {
            first = run
        }
    }
    agrees(SIDE - CORNER, at(first, 0), "the start of the track")?;
    let across = kept(root.need("parts"), |one| {
        !each(one.need("only"), "some")
            .any(|condition| string_value(condition).starts_with("variant:"))
    });
    for own in entries(across) {
        restyled(own, js!({ left: SIDE, right: SIDE }));
        for name in handles {
            let handle = named(own, name)?;
            let faint = on!(["disabled"], { background: "$sliderDisabledHandle" });
            put(handle, "when", js!([faint, ..change(handle, "when")]))
        }
        place(own)?;
    }
    Ok(js!({ ..without(entry, &["root"]), root: root }))
}

/// The marks at the ends of the track are in the color of what stands on it.
fn stop(one: Js, side: &str) -> Js {
    js!({
        ..one,
        style: {
            ..one.need("style"),
            [side]: 6. - CORNER,
            background: "$onSecondaryContainer",
        },
        when: [on!(["disabled"], { background: "$onSurface" })],
    })
}

/// The marks of the steps: `ACTIVE` ones stand on the part of the track that is chosen.
const ACTIVE: Colors = ["$onPrimary", "$inverseOnSurface"];
const QUIET: Colors = ["$onSecondaryContainer", "$onSurface"];
const MARKS: StepMarks = StepMarks {
    size: 4.,
    top: 20.,
    cap: CORNER,
    gap: GAP,
};

/// Puts the marks in place of those of `compose`, which draws one for every step.
fn marked(own: Js, marks: &[Js]) {
    let parts = array();
    for one in each(own.need("parts"), "filter") {
        match string_value(one.need("name")).as_str() {
            "start" | "stop" => {}
            "steps" => extend_array(parts, list(marks)),
            _ => append(parts, one),
        }
    }
    put(own, "parts", parts)
}
fn stepped(own: Js) -> bool {
    each(own.need("parts"), "some").any(|one| is_named(one, "steps"))
}
fn stopped(own: Js, sides: &[(&str, &str)]) {
    let parts = array();
    for one in entries(own.need("parts")) {
        let side = sides.iter().find(|(name, _)| is_named(one, name));
        append(parts, side.map_or(one, |(_, side)| stop(one, side)))
    }
    put(own, "parts", parts)
}

pub(super) fn slider(from: Js, facts: Facts) -> Outcome {
    let compose = from.need("compose").need("slider");
    rails(compose, facts, "slider", &["handle"], |own| {
        let active = js!({ left: -CORNER, right: amount("rest", GAP)? });
        assign(style_of(own, "active")?, active);
        let inactive = js!({ left: amount("value", GAP)?, right: -CORNER });
        assign(style_of(own, "inactive")?, inactive);
        if stepped(own) {
            facts.paint("slider-steps", "row.4.2", "$onPrimary")?;
            let marks = [MARKS.before("value", ACTIVE), MARKS.after("rest", QUIET)];
            marked(own, &marks)
        } else {
            stopped(own, &[("stop", "right")])
        }
        Ok(())
    })
}

pub(super) fn range_slider(from: Js, facts: Facts) -> Outcome {
    let compose = from.need("compose").need("range-slider");
    let handles = ["start-handle", "end-handle"];
    let look = rails(compose, facts, "range-slider", &handles, |own| {
        let before = js!({ left: -CORNER, width: amount("start", CORNER - GAP)? });
        assign(style_of(own, "before")?, before);
        let active = js!({ left: amount("start", GAP)?, right: amount("rest", GAP)? });
        assign(style_of(own, "active")?, active);
        let after = js!({ left: amount("value", GAP)?, right: -CORNER });
        assign(style_of(own, "after")?, after);
        if stepped(own) {
            let marks = [
                MARKS.before("start", QUIET),
                MARKS.between(ACTIVE),
                MARKS.after("rest", QUIET),
            ];
            marked(own, &marks)
        } else {
            stopped(own, &[("stop", "right"), ("start", "left")])
        }
        Ok(())
    })?;
    // The library leaves out a mark whose middle lies within the gap beside a handle. A part with
    // a handle at both of its ends cuts such a mark.
    let cut = js!({
        if: ["!is:steps=0"],
        what: "Between the handles, a mark in the gap beside one of them is cut instead of left out",
    });
    put(look, "open", js!([..listed(look.need("open")), cut]));
    Ok(look)
}

fn is_wavy(one: Js) -> bool {
    let only = one.need("only");
    only != NONE && includes(only, text("variant:wavy"))
}
/// A wavy line lies flat near both ends: the library's `waveAmplitudeRampProgressMin` and `Max`.
/// The end of the waves in `compose` to the one here.
fn ramped(root: Js) {
    for one in entries(kept(root.need("parts"), is_wavy)) {
        let only = array();
        for condition in entries(one.need("only")) {
            let condition = string_value(condition);
            append(
                only,
                text(&condition.replacen("above:0.9499", "above:0.9", 1)),
            )
        }
        put(one, "only", only)
    }
}

/// The wave of a bar: half a wavelength from a trough to a crest is one curve, whose control
/// points are level with its ends and 0.48 of its length away from them. A bar of up to
/// 4000dp is full of waves; a wider one ends without them. The waves are longer where whole ones of 40dp leave a rest of the bar (`adjustedWavelength`).
/// https://github.com/material-components/material-components-android/blob/1.14.0/lib/java/com/google/android/material/progressindicator/LinearDrawingDelegate.java
mod wave {
    pub(super) const LENGTH: f64 = 40.;
    pub(super) const SWING: f64 = 3.;
    pub(super) const MIDDLE: f64 = 5.;
    pub(super) const STROKE: f64 = 4.;
    pub(super) const SMOOTH: f64 = 0.48;
    pub(super) const COUNT: u16 = 100;
}
/// The second piece of a curve that is split at a share of it.
fn split(mut points: Vec<f64>, at: f64) -> Vec<f64> {
    let mut later = Vec::new();
    while let Some(&last) = points.last() {
        later.push(last);
        points = points
            .windows(2)
            .map(|pair| pair[0] + (pair[1] - pair[0]) * at)
            .collect();
    }
    later.reverse();
    later
}
pub(super) fn material_wave() -> Js {
    let half = wave::LENGTH / 2.;
    let (near, far) = (half * wave::SMOOTH, half * (1. - wave::SMOOTH));
    let across = vec![0., near, far, half];
    let level = [1., 1., -1., -1.].map(|side| wave::MIDDLE + side * wave::SWING);
    // The line starts after its round end: the first curve without its first piece.
    let (mut low, mut high) = (0., 1.);
    while high - low > 1e-9 {
        let middle = (low + high) / 2.;
        if split(across.clone(), middle)[0] < wave::STROKE / 2. {
            low = middle
        } else {
            high = middle
        }
    }
    let first = split(across, low);
    let level = split(level.to_vec(), low);
    let points: Vec<_> = first
        .iter()
        .zip(&level)
        .map(|(&x, &y)| format!("{} {}", shown(rounded(x, 1000.)), shown(rounded(y, 1000.))))
        .collect();
    let mut path = format!("M{}C{}", points[0], points[1..].join(" "));
    for index in 1..wave::COUNT * 2 {
        let down = if index % 2 == 0 { -1. } else { 1. } * 2. * wave::SWING;
        let [near, far, down, half] = [near, far, down, half].map(shown);
        path.push_str(&format!("c{near} 0 {far} {down} {half} {down}"))
    }
    let width = shown(wave::LENGTH * f64::from(wave::COUNT));
    js!({
        viewBox: format!("0 0 {width} {}", shown(wave::MIDDLE * 2.)),
        d: path,
        stroke: wave::STROKE,
        stretch: true,
        source: "drawn",
    })
}

/// The length of one wave in a bar as long as the box around it, `count` times.
fn waves(count: f64) -> Js {
    let bar = js!({ kind: "dimension", value: 100, unit: "percent" });
    let wave = js!({ kind: "dimension", value: wave::LENGTH, unit: "dp" });
    let waves = js!({ kind: "round", strategy: "down", value: bar, step: wave });
    let longest = js!({ kind: "max", values: [wave, waves] });
    js!({
        kind: "product",
        factors: [{ kind: "number", value: count }, bar, wave, { kind: "invert", value: longest }],
    })
}
/// The line of a wave: as many waves as its picture has. A longer wave still begins after the
/// round end of the line.
fn wave_line() -> Js {
    let calculated = |value: Js| js!({ kind: "lengthExpression", expression: value });
    let cap = wave::STROKE / 2.;
    let begin = js!({ kind: "dimension", value: cap, unit: "dp" });
    js!({
        position: "absolute",
        top: 0,
        left: calculated(js!({ kind: "sum", terms: [begin, waves(-cap / wave::LENGTH)] })),
        width: calculated(waves(f64::from(wave::COUNT))),
        height: 2. * wave::MIDDLE,
    })
}

/// The bar ends at its value, ends included.
pub(super) fn progress_bar(from: Js, facts: Facts) -> Outcome {
    let id = "progress-bar";
    let entry = clone_value(from.need("compose").need(id))?;
    let root = entry.need("root");
    let long = array();
    for run in each(facts.probe(id, "row")?, "filter") {
        if as_number(taken(run, 1)?) > 2. {
            append(long, run)
        }
    }
    let (filled, rest) = (at(long, 0), at(long, 2));
    let done = 0.4 * number(facts.size(id)?, "width");
    let end = as_number(at(filled, 0)) + as_number(at(filled, 1));
    agrees(done, end, "the end of the bar")?;
    for one in entries(kept(root.need("parts"), |one| is_named(one, "indicator"))) {
        put(one.need("style"), "width", amount("value", 0.)?)
    }
    let track = style_of(root, "track")?;
    let gap = agrees(4, as_number(at(rest, 0)) - done, "the gap after the bar")?;
    put(track, "left", amount("value", gap)?);
    ramped(root);
    let height = facts.size("progress-bar.wavy")?.need("height");
    agrees(2. * wave::MIDDLE, height, "the height of a wave")?;
    let wave = named(root, "wave")?;
    // A cut in the middle of the round end has its area.
    let cap = wave::STROKE / 2.;
    let past = (cap * PI) / 4. - cap;
    put(wave.need("style"), "width", amount("value", past)?);
    // The box of the line is as long as the whole bar, though the value cuts it.
    let line = js!({ ..named(wave, "line")?, style: wave_line(), glyph: "materialWave" });
    let whole = js!({ times: "whole", percent: 100, dp: -past });
    let bar = js!({
        name: "bar",
        style: { position: "absolute", top: 0, left: 0, height: "100%", width: whole },
        parts: [line],
    });
    put(wave, "parts", js!([bar]));
    let open = js!([
        ..kept(entry.need("open"), |one| !when_has(one, "variant:wavy")),
        {
            if: ["variant:wavy", "above:0.1", "!above:0.9"],
            what: "The round end of the wave",
        },
    ]);
    put(entry, "open", open);
    Ok(entry)
}

/// The runs of a sampled line that something is drawn in.
fn drawn(row: Js) -> Outcome {
    let out = array();
    for run in each(row, "filter") {
        if !equal(taken(run, 2)?, text("#00000000")) {
            append(out, run)
        }
    }
    Ok(out)
}

/// The first shape of a loading indicator is 33dp wide in Compose and a little wider here.
const COMPOSE_SHAPE: f64 = 33.;
fn larger(root: Js, facts: Facts) -> Result<(), Js> {
    let id = "progress-ring.morphing-indeterminate";
    let size = number(facts.size(id)?, "width");
    let marks = drawn(facts.probe(id, "row")?)?;
    let start = as_number(at(at(marks, 0), 0));
    let last = at(marks, length(marks) - 1);
    let end = as_number(at(last, 0)) + as_number(at(last, 1));
    let share = (end - start) / COMPOSE_SHAPE;
    let shape = found(root.need("parts"), |one| {
        equal(one.need("glyph"), text("loadingFirst"))
    });
    let inset = facts::whole(-50. * size * (share - 1.)) / 100.;
    put(shape.need("style"), "inset", numeric(inset));
    Ok(())
}

/// The ring stands in a box that leaves 4dp free on each side.
pub(super) fn progress_ring(from: Js, facts: Facts) -> Outcome {
    let id = "progress-ring";
    let entry = clone_value(from.need("compose").need(id))?;
    let root = entry.need("root");
    let width = facts.size(id)?.need("width");
    let first = at(drawn(facts.probe(id, "column")?)?, 0);
    let room = agrees(4, at(first, 0), "the room around the ring")?;
    // The round ends of an arc count to its length, so its middle line starts and ends earlier.
    let stroke = number(named(root, "indicator")?.need("arc"), "stroke");
    let plain = |one: Js| {
        (is_named(one, "track") || is_named(one, "indicator"))
            && includes(
                one.need("only"),
                text("!variant:wavy|morphing|morphing-contained"),
            )
    };
    put(root.need("style"), "square", width);
    ramped(root);
    for one in entries(kept(root.need("parts"), |one| plain(one) || is_wavy(one))) {
        if plain(one) {
            restyled(one, js!({ inset: room }))
        }
        let arc = one.need("arc");
        if truth(arc.need("wave")) {
            // The line of a wavy ring swings from the middle of the track inwards, by twice 1.6dp.
            // As many whole waves of at least 15dp as fit stand on the ring.
            put(arc, "wave", js!({ count: 9, inner: 18.8, outer: 22 }))
        }
        let around = PI * (number(arc, "size") - stroke);
        let share = |length: f64| rounded(length / around, 1e4);
        let (end, gap) = (share(stroke / 2.), share(stroke / 2. + 4.));
        let ends = if is_named(one, "track") {
            js!({ from: { times: "value", plus: gap }, to: 1. - gap })
        } else {
            js!({ from: end, to: { times: "value", plus: -end } })
        };
        assign(arc, ends)
    }
    larger(root, facts)?;
    Ok(entry)
}
