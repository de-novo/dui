//! The progress indicators of the `compose` look: the straight and the round one, their wavy
//! forms, and the loading indicator, whose shape turns into another one as the value grows.
use super::shapes::outline;
use super::*;
use std::f64::consts::PI;

fn known() -> Js {
    js!(["has:value", "!indeterminate"])
}
const WAVY: &str = "variant:wavy";
const MORPHING: &str = "variant:morphing|morphing-contained";
const CONTAINED: &str = "variant:morphing-contained";
/// The wave stands still near both ends: `WavyProgressIndicatorDefaults.indicatorAmplitude`
/// answers 0 up to 0.1 and from 0.95 on, and an app can keep it still everywhere (`flat`).
fn waves() -> Js {
    js!(["above:0.1", "!above:0.9499", "!has:flat"])
}
/// A part that shows under more conditions than another.
fn also(one: Js, more: Js) -> Js {
    js!({ ..one, only: [..one.need("only"), ..more] })
}
fn calm(one: Js) -> Js {
    js!([
        also(one, js!([WAVY, "!above:0.1"])),
        also(one, js!([WAVY, "above:0.9499"])),
        also(one, js!([WAVY, "above:0.1", "!above:0.9499", "has:flat"])),
    ])
}
fn share(plus: f64) -> Js {
    js!({ times: "value", percent: 100, plus: plus })
}

/// The colors and sizes of a progress indicator from `ProgressIndicatorDefaults`.
struct Paints {
    indicator: Js,
    track: Js,
    gap: f64,
}
fn paints(look: Look, id: &str) -> Result<Paints, Js> {
    Ok(Paints {
        indicator: look.color(id, "indicator")?,
        track: look.color(id, "track")?,
        gap: as_number(look.size(id, &["gap"])?),
    })
}

const BAR: &str = "progress-bar-compose";
const BAR_WAVE: &str = "progress-bar.wavy-compose";
/// The swings of the drawn wave: enough for a bar of 2400 dp.
const SWINGS: u16 = 60;

/// The wave of a linear indicator (progress-bar.wavy-compose-light@2x): parabolas half a
/// wavelength wide, whose middle line reaches from one stroke's half to the other's. It starts
/// after the round end of the stroke, like the straight indicator.
fn wave(look: Look) -> Outcome {
    let said = look.size(BAR_WAVE, &[])?;
    let (length, stroke) = (number(said, "wavelength"), said.need("strokeWidth"));
    let thick = as_number(stroke);
    let tall = look.whole(BAR_WAVE).need("height");
    let height = as_number(tall);
    let (half, middle, swing) = (length / 2., height / 2., (height - thick) / 2.);
    // The control point of a parabola lies twice as far out as its top.
    let (start, top) = (thick / 2., middle + swing * 2.);
    let at = start / half;
    let mix = |from: f64, to: f64| rounded(from + (to - from) * at, 1000.);
    let first = mix(middle, top);
    let (x, y) = (mix(half / 2., half), mix(top, middle));
    let [begin, from, x, y, half, middle] = [start, mix(first, y), x, y, half, middle].map(shown);
    let swings = format!("t{half} 0").repeat(usize::from(SWINGS) * 2 - 1);
    Ok(js!({
        viewBox: format!("0 0 {} {}", shown(length * f64::from(SWINGS)), string_value(tall)),
        d: format!("M{begin} {from}Q{x} {y} {half} {middle}{swings}"),
        stroke: stroke,
        source: "measured",
    }))
}

/// A linear indicator with round caps (`LinearStrokeCap`): the indicator runs from the start
/// to the value, its cap past it; a gap (`LinearIndicatorTrackGapSize`); the track to the end;
/// and a stop dot (`LinearTrackStopIndicatorSize`) at the end of the track. A wavy one is
/// higher, with the same track in its middle.
pub(super) fn bar(look: Look) -> Outcome {
    let Paints {
        indicator,
        track,
        gap,
    } = paints(look, BAR)?;
    let base = look.entry;
    let given = look.whole(BAR).need("height");
    let given_tall = look.whole(BAR_WAVE).need("height");
    let (height, tall) = (as_number(given), as_number(given_tall));
    let round = equal(look.size(BAR, &["strokeCap"])?, text("round"));
    let cap = if round { height / 2. } else { 0. };
    let dot = look.size(BAR, &["stopIndicatorSize"])?;
    let stop = as_number(dot);
    let piece = |name: &str, style: Js, top: f64| {
        js!({
            name: name,
            only: known(),
            style: { position: "absolute", top: top, ..style },
            when: [on!([WAVY], { top: top + (tall - height) / 2. })],
        })
    };
    let active = piece(
        "indicator",
        js!({
            height: given,
            borderRadius: cap,
            left: 0,
            width: share(cap),
            background: indicator,
        }),
        0.,
    );
    let length = number(look.size(BAR_WAVE, &[])?, "wavelength");
    let waving = js!({
        name: "wave",
        only: [..known(), WAVY, ..waves()],
        // The wave runs on under the cut: a cut in the middle of the cap has the cap's area.
        style: {
            position: "absolute",
            top: 0,
            left: 0,
            height: given_tall,
            width: share((cap * PI) / 4.),
            overflow: "hidden",
            color: indicator,
        },
        parts: [{
            name: "line",
            style: { width: length * f64::from(SWINGS), height: given_tall },
            glyph: "progressWave",
        }],
    });
    let rest = js!({
        height: given,
        borderRadius: cap,
        left: share(cap + gap),
        right: 0,
        background: track,
    });
    let side = (height - stop) / 2.;
    let end = js!({
        right: side,
        square: dot,
        borderRadius: stop / 2.,
        background: indicator,
    });
    Ok(js!({
        ..clone_value(base)?,
        source: "measured",
        open: [
            ..base.need("open"),
            {
                if: [WAVY, ..waves()],
                what: "The round end of the wave, which follows the width of the bar",
            },
        ],
        root: {
            name: "bar",
            style: {
                height: given,
                minWidth: base.need("root").need("style").need("minWidth"),
                width: "fill",
            },
            when: [on!([WAVY], { height: given_tall })],
            parts: [
                also(active, js!([format!("!{WAVY}")])),
                ..calm(active),
                waving,
                piece("track", rest, 0.),
                piece("stop", end, side),
            ],
        },
    }))
}

/// The arcs of a circular indicator with round caps: from the top to the value, then the track
/// (`circularDeterminateTrackColor`) around the rest, a gap (`CircularIndicatorTrackGapSize`)
/// between their caps at both ends.
struct Arcs {
    size: Js,
    length: f64,
    stroke: Js,
    indicator: Js,
    track: Js,
}
impl Arcs {
    fn new(look: Look, id: &str) -> Result<Self, Js> {
        let Paints {
            indicator,
            track,
            gap,
        } = paints(look, id)?;
        let size = look.whole(id).need("width");
        let stroke = look.size(id, &["strokeWidth"])?;
        let length = PI * (as_number(size) - as_number(stroke));
        // The caps stand half a stroke past each end, so the ends are a gap and a stroke apart.
        let apart = rounded((gap + as_number(stroke)) / length, 10000.);
        let mut out = Self {
            size,
            length,
            stroke,
            indicator,
            track: NONE,
        };
        let from = js!({ times: "value", plus: apart });
        out.track = out.arc("track", track, from, numeric(1. - apart), NONE);
        Ok(out)
    }
    fn arc(&self, name: &str, color: Js, from: Js, to: Js, wave: Js) -> Js {
        let arc = js!({ size: self.size, stroke: self.stroke, from: from, to: to, round: true });
        if wave != NONE {
            put(arc, "wave", wave)
        }
        js!({ name: name, only: known(), style: { inset: 0, color: color }, arc: arc })
    }
    fn active(&self, wave: Js) -> Js {
        let to = js!({ times: "value" });
        self.arc("indicator", self.indicator, numeric(0.), to, wave)
    }
}

/// The first shape of a loading indicator without a value, as the first frame shows it
/// (progress-ring.morphing-compose-indeterminate-light@2x): smaller, so that no shape leaves
/// the box while it turns, and a quarter turn round.
const FIRST: f64 = 33.;
fn first_style() -> Js {
    js!({ inset: 0, transform: { rotate: 90 } })
}
const LOADING: &str = "progress-ring.morphing-compose-known";

/// The shape of a loading indicator. With a value it goes from the first shape to the second
/// and turns half a circle back (progress-ring.morphing-compose-known and -full).
fn loading(look: Look) -> Outcome {
    let color = |name: &str| look.color(LOADING, name);
    let ground = color("containedContainer")?;
    let (plain, contained) = (color("indicator")?, color("containedIndicator")?);
    let when = || js!([on!([CONTAINED], { color: contained })]);
    Ok(js!([
        {
            name: "disc",
            only: [CONTAINED],
            style: { inset: 0, borderRadius: ROUND, background: ground },
        },
        {
            name: "shape",
            only: [MORPHING, ..known()],
            style: {
                inset: 0,
                color: plain,
                transform: { rotate: { times: "value", by: -180 } },
            },
            morph: { from: "loadingStart", to: "loadingEnd", at: { times: "value" } },
            when: when(),
        },
        {
            name: "shape",
            only: [MORPHING, "indeterminate"],
            style: { inset: 0, color: plain, ..first_style() },
            glyph: "loadingFirst",
            when: when(),
        },
    ]))
}

pub(super) fn ring(look: Look) -> Outcome {
    let base = look.entry;
    let plain = Arcs::new(look, "progress-ring-compose")?;
    let wavy = Arcs::new(look, "progress-ring.wavy-compose")?;
    let square = look.whole(LOADING).need("width");
    let morphing = loading(look)?;
    let length = number(look.size("progress-ring.wavy-compose", &[])?, "wavelength");
    // The wave of a circular indicator, traced in progress-ring.wavy-compose-most-light@2x: the
    // middle of the stroke swings between these radii, as often as whole waves fit on the ring.
    let wave = js!({ count: rounded(wavy.length / length, 1.), inner: 18.95, outer: 21.5 });
    let other = || js!(["!variant:wavy|morphing|morphing-contained"]);
    let entry = clone_value(base)?;
    let open = array();
    for one in each(base.need("open"), "map") {
        append(
            open,
            if when_has(one, "indeterminate") {
                js!({ ..one, if: [..one.need("if"), format!("!{MORPHING}")] })
            } else {
                one
            },
        )
    }
    append(
        open,
        js!({
            if: ["indeterminate", MORPHING],
            what: "The change of the shape into the next ones is motion",
        }),
    );
    Ok(js!({
        ..entry,
        source: "measured",
        open: open,
        root: {
            name: "ring",
            style: { square: plain.size },
            when: [on!([WAVY], { square: wavy.size }), on!([MORPHING], { square: square })],
            parts: [
                also(plain.track, other()),
                also(plain.active(NONE), other()),
                also(wavy.track, js!([WAVY])),
                ..calm(wavy.active(NONE)),
                also(wavy.active(wave), js!([WAVY, ..waves()])),
                ..morphing,
            ],
        },
    }))
}

/// The disc over a page that refreshes: with an arc, or with the loading indicator's shape.
pub(super) fn refresh(look: Look) -> Outcome {
    let id = "refresh-indicator.morphing-compose-indeterminate";
    let square = look.frame(id, "disc")?.need("width");
    let entry = clone_value(look.entry)?;
    let root = entry.need("root");
    let disc = found(root.need("parts"), |one| is_named(one, "disc"));
    let style = disc.need("style");
    // The disc keeps its lower edge where the other one has it (row 80 of the picture at 1x).
    let top = number(style, "top") + number(style, "square") - as_number(square);
    let morphing = js!({
        name: "loading",
        only: ["indeterminate", "variant:morphing"],
        style: {
            position: "absolute",
            top: top,
            left: middle_of(50., -as_number(square) / 2.),
            square: square,
            borderRadius: ROUND,
            background: look.color(id, "container")?,
            color: look.color(id, "indicator")?,
        },
        parts: [{ name: "shape", style: first_style(), glyph: "loadingFirst" }],
    });
    push(disc, "only", &[text("!variant:morphing")]);
    push(root, "parts", &[morphing]);
    let first = strict_get(entry.need("open"), numeric(0.));
    push(first, "if", &[text("!variant:morphing")]);
    push(
        entry,
        "open",
        &[js!({
            if: ["indeterminate", "variant:morphing"],
            what: "The change of the shape into the next ones is motion",
        })],
    );
    put(entry, "source", text("measured"));
    Ok(entry)
}

/// The shapes as glyphs: Material's own curves, at the size Compose draws them.
pub(super) fn glyphs(look: Look, out: Js) -> Result<(), Js> {
    let said = look.size(LOADING, &[])?;
    let area = said.need("size");
    let drawn = number(said, "indicatorSize");
    let (known, unknown) = (said.need("determinate"), said.need("indeterminate"));
    let glyph = |curves: Js, size: f64| {
        let side = string_value(area);
        js!({
            viewBox: format!("0 0 {side} {side}"),
            d: outline(curves, size, as_number(area)),
            source: "measured",
        })
    };
    put(out, "progressWave", wave(look)?);
    put(out, "loadingStart", glyph(known.need("from"), drawn));
    put(out, "loadingEnd", glyph(known.need("to"), drawn));
    put(out, "loadingFirst", glyph(unknown.need("from"), FIRST));
    Ok(())
}
