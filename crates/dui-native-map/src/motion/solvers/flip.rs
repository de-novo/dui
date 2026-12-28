//! Two quarter turns share an edge in the plane of the screen. The host
//! supplies the sine used for its other sampled motion paths.
use super::*;
use crate::motion::prepare::effects::{covering, fade};

fn px(x: f64) -> F {
    F::object([("value", number(x)), ("unit", text("px"))])
}
fn value(kind: &str, v: F) -> F {
    F::object([("kind", text(kind)), ("value", v)])
}
fn at(offset: f64, v: F) -> F {
    F::object([("offset", number(offset)), ("value", v)])
}
struct Turn {
    horizontal: bool,
    half: f64,
    sign: f64,
    distance: f64,
    trig: SinCos,
}
impl Turn {
    // Ship the operation objects once. Each sampled row changes only the
    // offset, angle and depth, in that order.
    fn frame(&self, offset: f64, share: f64) -> F {
        let depth = -self.half * (self.trig)(share * std::f64::consts::PI / 2.).0;
        numbers([offset, self.sign * share * 90., depth])
    }
    fn template(&self) -> F {
        let (x, y) = if self.horizontal { (0., 1.) } else { (1., 0.) };
        let rotation = F::object([
            ("x", number(x)),
            ("y", number(y)),
            ("z", number(0.)),
            ("degrees", number(0.)),
        ]);
        let shift = F::object([("x", px(0.)), ("y", px(0.)), ("z", px(0.))]);
        let perspective = F::object([("distance", px(self.distance))]);
        let operations = F::List(vec![
            F::object([("rotate3d", rotation)]),
            F::object([("translate", shift)]),
            F::object([("perspective", perspective)]),
        ]);
        let mut row = at(
            0.,
            F::object([("kind", text("transforms")), ("operations", operations)]),
        );
        row.put("composition", text("add"));
        row
    }
    fn frames(&self, enter: bool, late: f64) -> F {
        let mut frames = Vec::with_capacity(15);
        if enter || late != 0. {
            frames.push(self.frame(0., if enter { 1. } else { 0. }));
        }
        // Twelve samples per quarter match the original edge interpolation.
        for step in 0..=12 {
            let t = f64::from(step) / 12.;
            let (offset, share) = if enter {
                (0.5 + t / 2., 1. - t)
            } else {
                (t / 2., t)
            };
            frames.push(self.frame((offset + late).min(1.), share));
        }
        if !enter {
            frames.push(self.frame(1., 1.));
        }
        F::List(frames)
    }
}
fn opacity(enter: bool, late: f64) -> F {
    let (first, last) = if enter { (0., 1.) } else { (1., 0.) };
    let mut start = at(0., value("number", number(first)));
    start.put(
        "easing",
        F::object([
            ("kind", text("steps")),
            ("count", number(1.)),
            ("position", text("jumpEnd")),
        ]),
    );
    let end = value("number", number(last));
    F::object([
        ("property", text("opacity")),
        (
            "keyframes",
            F::List(vec![start, at(0.5 + late, end.clone()), at(1., end)]),
        ),
    ])
}
pub(super) fn run(v: &F, trig: SinCos) -> Read<F> {
    let side = v.string("flip").unwrap_or_default();
    let (horizontal, way) = match side {
        "left" => (true, 1.),
        "right" => (true, -1.),
        "top" => (false, 1.),
        "bottom" => (false, -1.),
        _ => return Err(gap("The side is not known", side)),
    };
    let (Some(width), Some(height)) = (v.at("width").number(), v.at("height").number()) else {
        return Err(gap("The size of the element is not known", ""));
    };
    let enter = yes(v, "enter");
    let distance = match v.at("distance").at("perSize").number() {
        Some(scale) => scale * (width + height),
        None => get(v, "distance")?,
    };
    let turn = Turn {
        horizontal,
        half: if horizontal { width } else { height } / 2.,
        sign: if enter { -way } else { way },
        distance,
        trig,
    };
    let late = default(v, "late", 0.)?;
    let track = F::object([
        ("property", text("transform")),
        ("part", text("functions")),
        ("keyframes", turn.frames(enter, late)),
    ]);
    let mut out = vec![F::object([(
        "tracks",
        F::List(vec![track, opacity(enter, late)]),
    )])];
    if let Some(shade) = v.at("shade").number().filter(|s| *s != 0.) {
        let mut frames = Vec::with_capacity(3);
        for index in 0..3 {
            let share = if index == if enter { 2 } else { 0 } {
                0.
            } else {
                shade
            };
            let color = fade(&F::object([
                ("color", text("#000000")),
                ("share", number(share)),
            ]))?;
            frames.push(at(f64::from(index) / 2., value("color", color)));
        }
        let veil = F::object([
            ("property", text("background")),
            ("keyframes", F::List(frames)),
        ]);
        let part = F::object([
            ("id", text("veil-inside")),
            ("place", text("inside")),
            ("style", covering()),
        ]);
        out.push(F::object([("part", part), ("tracks", F::List(vec![veil]))]));
    }
    Ok(F::object([
        ("template", turn.template()),
        ("effects", F::List(out)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_side_precedes_missing_size() {
        let v = F::object([("flip", text("near"))]);
        assert_eq!(
            run(&v, f64::sin_cos),
            Err(gap("The side is not known", "near"))
        );
    }

    #[test]
    fn entering_turn_preserves_the_edge_and_delays_the_halfway_swap() {
        let v = F::object([
            ("flip", text("left")),
            ("width", number(120.)),
            ("height", number(40.)),
            ("distance", F::object([("perSize", number(1.5))])),
            ("enter", F::Bool(true)),
            ("late", number(0.125)),
            ("shade", number(0.75)),
        ]);
        let result = run(&v, f64::sin_cos).expect("quarter turn");
        let effects = result.at("effects").items();
        assert_eq!(effects.len(), 2);
        let tracks = effects[0].at("tracks").items();
        let rows = tracks[0].at("keyframes").items();
        assert_eq!(rows.len(), 14);
        assert_eq!(rows[0], numbers([0., -90., -60.]));
        assert_eq!(rows[1], numbers([0.625, -90., -60.]));
        assert_eq!(rows[13].items()[0].number(), Some(1.));
        assert_eq!(
            tracks[1].at("keyframes").items()[1].at("offset").number(),
            Some(0.625)
        );
        let ops = result.at("template").at("value").at("operations").items();
        assert_eq!(
            ops[2].at("perspective").at("distance").at("value").number(),
            Some(240.)
        );
    }
}
