//! The sliders of the `compose` look, of the 2024 Material 3 design: a thick track with a gap
//! around a narrow handle, and a dot at the end of the inactive track. One description serves
//! a slider that lies, one that stands, one whose track starts at its centre and one with two
//! handles: they differ in the axis and in the pieces of the track.
use super::*;

/// What the slider pictures show (slider-compose-light@2x, rows 3 and 24) and `SliderDefaults`
/// does not answer: the track's height, its outer and inner corners, the handle's size, the
/// gap on each side of it, and the handle's width while focused or pressed.
const TRACK: f64 = 16.;
const OUTER: f64 = 8.;
const INNER: f64 = 2.;
const HANDLE: f64 = 4.;
const ACROSS: f64 = 44.;
const GAP: f64 = 6.;
const NARROW: f64 = 2.;
/// From a handle's middle to the track beside it.
const REACH: f64 = HANDLE / 2. + GAP;

/// How the pieces of a slider lie: `start` and `end` are the sides its value grows between.
struct Axis {
    start: &'static str,
    end: &'static str,
    top: &'static str,
    length: &'static str,
    thickness: &'static str,
    direction: &'static str,
    /// The corners at the start, and at the end.
    corners: [[&'static str; 2]; 2],
}
const LYING: Axis = Axis {
    start: "left",
    end: "right",
    top: "top",
    length: "width",
    thickness: "height",
    direction: "row",
    corners: [
        ["borderTopLeftRadius", "borderBottomLeftRadius"],
        ["borderTopRightRadius", "borderBottomRightRadius"],
    ],
};
const STANDING: Axis = Axis {
    start: "top",
    end: "bottom",
    top: "left",
    length: "height",
    thickness: "width",
    direction: "column",
    corners: [
        ["borderTopLeftRadius", "borderTopRightRadius"],
        ["borderBottomLeftRadius", "borderBottomRightRadius"],
    ],
};
const REVERSED: Axis = Axis {
    start: "bottom",
    end: "top",
    direction: "column-reverse",
    corners: [STANDING.corners[1], STANDING.corners[0]],
    ..STANDING
};

const STEPPED: &str = "!is:steps=0";
const SMOOTH: &str = "is:steps=0";
fn at(times: &str, plus: f64) -> Js {
    js!({ times: times, percent: 100, plus: plus })
}

/// A color, and the one while disabled.
#[derive(Clone, Copy)]
struct Paint {
    color: Js,
    disabled: Js,
}
impl Paint {
    fn when(self) -> Js {
        js!([on!(["disabled"], { background: self.disabled })])
    }
}
/// The colors of a slider in its two states, and the size of a dot.
struct Paints {
    active: Paint,
    inactive: Paint,
    thumb: Paint,
    active_tick: Paint,
    inactive_tick: Paint,
    dot: Js,
}
fn paints(look: Look) -> Result<Paints, Js> {
    let id = "slider-compose";
    let faint = "slider-compose-disabled";
    let pair = |name: &str, disabled: &str| -> Result<Paint, Js> {
        Ok(Paint {
            color: look.color(id, name)?,
            disabled: look.color(faint, disabled)?,
        })
    };
    Ok(Paints {
        active: pair("activeTrack", "disabledActiveTrack")?,
        inactive: pair("inactiveTrack", "disabledInactiveTrack")?,
        thumb: Paint {
            color: look.color(id, "thumb")?,
            disabled: look.paint_as(faint, &["colors", "disabledThumb"], "sliderDisabledHandle")?,
        },
        active_tick: pair("activeTick", "disabledInactiveTrack")?,
        inactive_tick: pair("inactiveTick", "disabledInactiveTick")?,
        dot: look.size(id, &["trackStopIndicatorSize"])?,
    })
}

/// Where a piece of track ends. An end without a place is the end of the track itself, and
/// `UpTo` is an end that follows from the start.
enum End {
    Track,
    At(Js),
    UpTo(&'static str),
}

/// The pieces of a slider along an axis, in a rail whose ends are where the handle's middle
/// stands at the ends of the range, and `inset` from the ends of the track.
struct Pieces<'a> {
    axis: &'a Axis,
    paints: &'a Paints,
    inset: f64,
}
impl Pieces<'_> {
    fn across(&self, size: f64) -> Js {
        js!({ [self.axis.top]: (ACROSS - size) / 2., [self.axis.thickness]: size })
    }
    fn bar(&self, name: &str, paint: Paint, from: Option<Js>, to: End, only: Js) -> Js {
        let Axis {
            start, end, length, ..
        } = *self.axis;
        let edge = 0. - self.inset;
        let [first, last] = self.axis.corners;
        let radius = |outer: bool| if outer { OUTER } else { INNER };
        let near = radius(from.is_none());
        let far = radius(matches!(to, End::Track));
        let style = js!({
            position: "absolute",
            ..self.across(TRACK),
            [start]: from.unwrap_or_else(|| numeric(edge)),
        });
        match to {
            End::Track => put(style, end, numeric(edge)),
            End::At(place) => put(style, end, place),
            End::UpTo(number) => put(style, length, at(number, self.inset - REACH)),
        }
        for (sides, radius) in [(first, near), (last, far)] {
            for side in sides {
                put(style, side, numeric(radius))
            }
        }
        put(style, "background", paint.color);
        let out = js!({ name: name });
        if only != NONE {
            put(out, "only", only)
        }
        js!({ ..out, style: style, when: paint.when() })
    }
    fn thumb(&self, name: &str, value: &str) -> Js {
        let Axis {
            start,
            top,
            length,
            thickness,
            ..
        } = *self.axis;
        let paint = self.paints.thumb;
        let touched = |state: &str| {
            on!([state], {
                [length]: NARROW,
                [start]: at(value, -NARROW / 2.),
                borderRadius: NARROW / 2.,
            })
        };
        js!({
            name: name,
            style: {
                position: "absolute",
                [top]: 0,
                [thickness]: ACROSS,
                [length]: HANDLE,
                [start]: at(value, -HANDLE / 2.),
                borderRadius: HANDLE / 2.,
                background: paint.color,
            },
            when: [..paint.when(), touched("focused"), touched("pressed")],
        })
    }
    /// A dot in the round end of the track.
    fn end(&self, name: &str, side: &str, paint: Paint, only: Js) -> Js {
        let dot = self.paints.dot;
        let size = as_number(dot);
        let out = js!({ name: name });
        if only != NONE {
            put(out, "only", only)
        }
        js!({
            ..out,
            style: {
                position: "absolute",
                [self.axis.top]: (ACROSS - size) / 2.,
                [self.axis.thickness]: dot,
                [side]: OUTER - self.inset - size / 2.,
                [self.axis.length]: dot,
                borderRadius: size / 2.,
                background: paint.color,
            },
            when: paint.when(),
        })
    }
    fn stop(&self) -> Js {
        self.end("stop", self.axis.end, self.paints.inactive_tick, NONE)
    }
    /// A dot at every step, in the color of the piece of track it lies on. The dot under a
    /// handle does not show.
    fn dots(&self, active: &[&str], handles: &[&str]) -> Js {
        let Paints {
            active_tick: on,
            inactive_tick: off,
            dot,
            ..
        } = *self.paints;
        let size = as_number(dot);
        let active = || list(&active.iter().map(|one| text(one)).collect::<Vec<_>>());
        // The ends of the range are not steps: an empty dot stands for each.
        let edge = |name: &str| js!({ name: name, style: { square: dot } });
        let when = js!([
            ..off.when(),
            on!([..active()], { background: on.color }),
            on!([..active(), "disabled"], { background: on.disabled }),
        ]);
        for name in handles {
            append(when, on!([format!("at:{name}")], { visibility: "hidden" }))
        }
        let step = js!({
            name: "step",
            repeat: "steps",
            style: { square: dot, borderRadius: size / 2., background: off.color },
            when: when,
        });
        js!({
            name: "steps",
            only: [STEPPED],
            style: {
                position: "absolute",
                [self.axis.start]: -size / 2.,
                [self.axis.end]: -size / 2.,
                [self.axis.top]: (ACROSS - size) / 2.,
                direction: self.axis.direction,
                justifyContent: "spaceBetween",
            },
            parts: [edge("from"), step, edge("to")],
        })
    }
}

/// A rail for a slider without steps and one for a slider with them, whose first and last
/// step stand where the round ends of the track have their middle.
fn rails(
    out: Js,
    axis: &Axis,
    only: Option<&str>,
    paints: &Paints,
    build: impl Fn(&Pieces, bool) -> Js,
) {
    for (which, inset) in [(SMOOTH, 0.), (STEPPED, OUTER)] {
        let conditions = array();
        if let Some(only) = only {
            append(conditions, text(only))
        }
        append(conditions, text(which));
        let pieces = Pieces {
            axis,
            paints,
            inset,
        };
        append(
            out,
            js!({
                name: "rail",
                only: conditions,
                style: {
                    position: "absolute",
                    [axis.top]: 0,
                    [axis.thickness]: ACROSS,
                    [axis.start]: HANDLE / 2. + inset,
                    [axis.end]: HANDLE / 2. + inset,
                },
                parts: build(&pieces, inset > 0.),
            }),
        )
    }
}

fn plain(out: Js, axis: &Axis, only: &str, paints: &Paints) {
    rails(out, axis, Some(only), paints, |piece, stepped| {
        let rest = End::At(at("rest", REACH));
        let parts = js!([
            piece.bar("active", paints.active, None, rest, NONE),
            piece.bar(
                "inactive",
                paints.inactive,
                Some(at("value", REACH)),
                End::Track,
                NONE
            ),
        ]);
        if stepped {
            let only = js!(["above:0"]);
            append(
                parts,
                piece.end("start", axis.start, paints.active_tick, only),
            );
            append(parts, piece.dots(&["below:value"], &["value"]))
        }
        append(parts, piece.stop());
        append(parts, piece.thumb("handle", "value"));
        parts
    })
}

/// A track that is active from its centre to the handle, on either side.
fn centered(out: Js, axis: &Axis, only: &str, paints: &Paints) {
    let middle = |plus: f64| middle_of(50., plus);
    let (active, inactive) = (paints.active, paints.inactive);
    rails(out, axis, Some(only), paints, |piece, stepped| {
        let above = || js!(["above:0.5"]);
        let below = || js!(["!above:0.5"]);
        let rest = || End::At(at("rest", REACH));
        let value = || Some(at("value", REACH));
        let parts = js!([
            piece.bar("before", inactive, None, End::At(middle(GAP)), above()),
            piece.bar("active", active, Some(middle(0.)), rest(), above()),
            piece.bar("after", inactive, value(), End::Track, above()),
            piece.bar("before", inactive, None, rest(), below()),
            piece.bar("active", active, value(), End::At(middle(0.)), below()),
            piece.bar("after", inactive, Some(middle(GAP)), End::Track, below()),
            piece.end("start", axis.start, paints.inactive_tick, NONE),
        ]);
        if stepped {
            append(parts, piece.dots(&[], &["value"]))
        }
        append(parts, piece.stop());
        append(parts, piece.thumb("handle", "value"));
        parts
    })
}

/// The entry with other parts, for a slider that has no steps unless it names them.
fn entry(base: Js, root: impl FnOnce() -> Js) -> Outcome {
    Ok(js!({
        ..clone_value(base)?,
        source: "measured",
        defaults: { ..base.need("defaults"), steps: 0 },
        root: root(),
    }))
}

pub(super) fn slider(look: Look) -> Outcome {
    let paints = paints(look)?;
    let base = look.entry.need("root").need("style");
    let width = base.need("minWidth");
    let stands = "variant:vertical|vertical-reversed";
    let parts = array();
    plain(parts, &LYING, &format!("!{stands}|centered"), &paints);
    plain(parts, &STANDING, "variant:vertical", &paints);
    plain(parts, &REVERSED, "variant:vertical-reversed", &paints);
    centered(parts, &LYING, "variant:centered", &paints);
    let root = js!({
        name: "target",
        style: {
            ..without(base, &["minWidth", "height"]),
            minWidth: width,
            height: ACROSS,
        },
        when: [on!([stands], {
            width: ACROSS,
            minWidth: 0,
            height: "fill",
            minHeight: width,
        })],
        parts: parts,
    });
    entry(look.entry, || root)
}

/// Two handles with the active track between them.
pub(super) fn range_slider(look: Look) -> Outcome {
    let paints = paints(look)?;
    let (active, inactive) = (paints.active, paints.inactive);
    let parts = array();
    rails(parts, &LYING, None, &paints, |piece, stepped| {
        let rest = End::At(at("rest", REACH));
        let parts = js!([
            piece.bar("before", inactive, None, End::UpTo("start"), NONE),
            piece.bar("active", active, Some(at("start", REACH)), rest, NONE),
            piece.bar(
                "after",
                inactive,
                Some(at("value", REACH)),
                End::Track,
                NONE
            ),
            piece.end("start", LYING.start, paints.inactive_tick, NONE),
        ]);
        if stepped {
            let between = ["below:value", "!below:start"];
            append(parts, piece.dots(&between, &["start", "value"]))
        }
        append(parts, piece.stop());
        append(parts, piece.thumb("start-handle", "start"));
        append(parts, piece.thumb("end-handle", "value"));
        parts
    });
    entry(look.entry, || {
        js!({
            name: "target",
            style: { ..look.entry.need("root").need("style"), height: ACROSS },
            parts: parts,
        })
    })
}
