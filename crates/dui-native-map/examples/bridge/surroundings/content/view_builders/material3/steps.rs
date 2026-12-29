//! The marks of a slider's steps in both designs of the library. It draws no more of them than
//! the track has room for: `BaseSlider.maybeCalculateTicksCoordinates` divides the track into the
//! steps, or into as many parts of at least `mtrl_slider_tick_min_spacing` as fit when those are
//! fewer. The marks stand on that division then, not on the steps.
use super::*;

/// The least room between two marks.
const SPACING: i32 = 8;

/// The color of a mark, and that of one in a disabled slider.
pub(in super::super) type Colors = [&'static str; 2];
fn inked([background, disabled]: Colors) -> (Js, Js) {
    (
        js!({ background: background }),
        js!([on!(["disabled"], { background: disabled })]),
    )
}

/// The marks of a part of the track, `top` below the edge of the rail. The part goes on for `cap`
/// past the end of the track and stops `gap` before the middle of a handle.
#[derive(Clone, Copy)]
pub(in super::super) struct StepMarks {
    pub(in super::super) size: f64,
    pub(in super::super) top: f64,
    pub(in super::super) cap: f64,
    pub(in super::super) gap: f64,
}

/// A part that holds no placed ones, so that these are placed in what is around it.
fn flat() -> Js {
    js!({ position: "static", shrink: 0 })
}

/// The side of the track that a part of it begins at.
#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
}
impl Side {
    fn name(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
        }
    }
}

impl StepMarks {
    fn divided(self) -> Js {
        js!({
            width: "100%",
            height: self.size,
            display: "grid",
            gridColumnMinimum: SPACING,
            overflow: "hidden",
        })
    }

    /// The marks over the whole track: one at the start of each part, and one at the end.
    fn marks(self, colors: Colors) -> Js {
        let size = self.size;
        let (ink, when) = inked(colors);
        let style = js!({ square: size, borderRadius: size / 2., ..ink });
        js!([
            {
                name: "marks",
                style: { position: "absolute", left: -size / 2., ..self.divided() },
                parts: [
                    { name: "from", style: style, when: when },
                    { name: "step", repeat: "steps", style: style, when: when },
                ],
            },
            {
                name: "to",
                style: { position: "absolute", right: -size / 2., ..style },
                when: when,
            },
        ])
    }

    /// The same marks, each drawn whole or not at all. The middle of its place in the division is
    /// the anchor of a mark, which is not drawn when something cuts that point off.
    fn whole_marks(self, colors: Colors) -> Js {
        let size = self.size;
        let (ink, when) = inked(colors);
        let place = |name: &str, more: Js| {
            js!({
                name: name,
                ..more,
                style: {
                    ..flat(),
                    width: size,
                    height: size,
                    alignItems: "center",
                    justifyContent: "center",
                    anchorScope: "all",
                },
                parts: [
                    { name: "middle", style: { square: 0, anchorName: "--mark" } },
                    {
                        name: "mark",
                        style: {
                            position: "absolute",
                            placementAnchor: "--mark",
                            placementArea: "span-all",
                            square: size,
                            borderRadius: size / 2.,
                            ..ink,
                        },
                        when: when,
                    },
                ],
            })
        };
        js!([
            {
                name: "marks",
                style: { ..flat(), marginStart: -size / 2., ..self.divided() },
                parts: [place("from", NONE), place("step", js!({ repeat: "steps" }))],
            },
            place("to", NONE),
        ])
    }

    fn line(number: &str, plus: f64) -> Js {
        js!({ times: number, percent: 100, plus: plus })
    }
    /// The whole track, as wide as the part says that has this share of it.
    fn track(self, share: &str, style: Js, parts: Js) -> Js {
        let width = js!({
            times: format!("whole-{share}"),
            percent: 100,
            dp: self.gap - self.cap,
        });
        js!({
            name: "track",
            style: { height: self.size, width: width, ..style },
            parts: parts,
        })
    }

    /// The marks of a part from one end. The part cuts off the middles of the marks outside it. A
    /// mark near its edge goes on for half its size, so what they are placed in is wider by that.
    fn whole(self, side: Side, share: &str, colors: Colors, only: Js) -> Js {
        let Self {
            size,
            top,
            cap,
            gap,
        } = self;
        let half = size / 2.;
        let (justify, end, free) = match side {
            Side::Left => ("start", "marginStart", "marginEnd"),
            Side::Right => ("end", "marginEnd", "marginStart"),
        };
        js!({
            name: "steps",
            only: ["!is:steps=0", ..only],
            style: {
                position: "absolute",
                height: size,
                top: top,
                [side.name()]: -cap,
                width: Self::line(share, cap - gap + half),
                direction: "column",
            },
            parts: [
                {
                    name: "room",
                    style: {
                        ..flat(),
                        [free]: half,
                        height: size,
                        overflow: "hidden",
                        justifyContent: justify,
                    },
                    parts: [self.track(
                        share,
                        js!({ ..flat(), [end]: cap }),
                        self.whole_marks(colors),
                    )],
                },
            ],
        })
    }

    /// A part cut out of the track, and so out of the marks at its edges.
    fn cut(self, side: Side, share: &str, top: f64, parts: Js) -> Js {
        let Self { size, cap, gap, .. } = self;
        let place = js!({ position: "absolute", height: size, top: 0, [side.name()]: cap });
        js!({
            name: "steps",
            only: ["!is:steps=0"],
            style: {
                position: "absolute",
                height: size,
                overflow: "hidden",
                [side.name()]: -cap,
                width: Self::line(share, cap - gap),
                top: top,
            },
            parts: [self.track(share, place, parts)],
        })
    }

    pub(in super::super) fn before(self, number: &str, colors: Colors) -> Js {
        self.whole(Side::Left, number, colors, js!([format!("has:{number}")]))
    }
    pub(in super::super) fn after(self, rest: &str, colors: Colors) -> Js {
        self.whole(Side::Right, rest, colors, array())
    }
    /// Between the start of the choice and its end: what of it lies after the one and before the other.
    pub(in super::super) fn between(self, colors: Colors) -> Js {
        let inner = self.cut(Side::Left, "value", 0., self.marks(colors));
        self.cut(Side::Right, "start-rest", self.top, js!([inner]))
    }
}
