//! Insets retain the first occurrence of each unit. Only the measured
//! width of the drawable can turn a horizontal percentage into a length.
use super::super::*;
use std::f64::consts::{PI, TAU};

#[derive(Clone)]
struct Distance(Vec<(f64, &'static str)>);

impl Distance {
    fn new(value: f64, unit: &'static str) -> Self {
        Self(vec![(value, unit)])
    }
    fn read(v: &F) -> Option<Self> {
        only(v, &["value", "unit"])?;
        let unit = ["px", "dp", "percent"]
            .into_iter()
            .find(|u| Some(*u) == v.string("unit"))?;
        Some(Self::new(v.at("value").number()?, unit))
    }
    fn sum(values: &[Self]) -> Self {
        let mut terms: Vec<(f64, &str)> = vec![];
        for &(value, unit) in values.iter().flat_map(|v| &v.0) {
            if let Some((amount, _)) = terms.iter_mut().find(|(_, u)| *u == unit) {
                *amount += value
            } else {
                terms.push((value, unit))
            }
        }
        for (x, _) in &mut terms {
            *x = round(*x)
        }
        terms.retain(|(x, _)| *x != 0.);
        if terms.is_empty() {
            Self::new(0., "px")
        } else {
            Self(terms)
        }
    }
    fn times(&self, x: f64) -> Self {
        Self::sum(&[Self(self.0.iter().map(|(n, u)| (n * x, *u)).collect())])
    }
    fn single(&self) -> Option<f64> {
        (self.0.len() == 1).then(|| self.0[0].0)
    }
    fn model(&self) -> F {
        if let [(x, u)] = self.0.as_slice() {
            size(*x, u)
        } else {
            obj([(
                "sum",
                F::List(self.0.iter().map(|(x, u)| size(*x, u)).collect()),
            )])
        }
    }
}

pub(super) struct Insets([Distance; 4]);

pub(super) fn unwrap(mut v: &F) -> Option<(&F, Option<Insets>)> {
    let mut accumulated: Option<Insets> = None;
    let mut depth = 0;
    while v.string("drawable") == Some("inset") {
        if depth > 8 {
            return None;
        }
        depth += 1;
        only(
            v,
            &[
                "drawable",
                "child",
                "inset",
                "insetLeft",
                "insetTop",
                "insetRight",
                "insetBottom",
            ],
        )?;
        let mut sides = vec![];
        for (i, key) in ["insetLeft", "insetTop", "insetRight", "insetBottom"]
            .into_iter()
            .enumerate()
        {
            let arg = v
                .field(key)
                .filter(|a| **a != F::Null)
                .or_else(|| v.field("inset"));
            let side = arg.map_or_else(|| Some(Distance::new(0., "px")), Distance::read)?;
            if let Some(old) = &accumulated {
                if side.0[0].1 == "percent" && side.0[0].0 != 0. {
                    return None;
                }
                sides.push(Distance::sum(&[old.0[i].clone(), side]))
            } else {
                sides.push(Distance::sum(&[side]))
            }
        }
        accumulated = Some(Insets(sides.try_into().ok()?));
        v = v.field("child")?;
    }
    Some((v, accumulated))
}

impl Insets {
    pub(super) fn edges(fields: &F) -> Option<Self> {
        let mut sides = Vec::new();
        for key in ["left", "top", "right", "bottom"] {
            let side = if let Some(value) = fields.field(key) {
                allowed(value.string("unit")?, SCREEN)?;
                Distance::read(value)?
            } else {
                Distance::new(0., "px")
            };
            sides.push(side);
        }
        Some(Self(sides.try_into().ok()?))
    }

    pub(super) fn plus(&self, other: &Self) -> Self {
        Self(std::array::from_fn(|i| {
            Distance::sum(&[self.0[i].clone(), other.0[i].clone()])
        }))
    }

    pub(super) fn relative(&self) -> bool {
        self.0
            .iter()
            .any(|side| side.0.iter().any(|(_, unit)| *unit == "percent"))
    }

    pub(super) fn stroke(width: &F) -> Option<Self> {
        let mut side = Distance::read(width)?;
        side.0[0].0 /= -2.;
        Some(Self(std::array::from_fn(|_| side.clone())))
    }
    fn extent(&self, i: usize, factor: f64) -> F {
        Distance::sum(&[
            Distance::new(factor * 100., "percent"),
            self.0[i].times(-factor),
            self.0[i + 2].times(-factor),
        ])
        .model()
    }
    pub(super) fn layer(&self, mut layer: F) -> F {
        let axis = |i: usize| obj([("alignment", n(0.)), ("offset", self.0[i].model())]);
        layer.put(
            "size",
            obj([
                ("kind", text("explicit")),
                ("width", self.extent(0, 1.)),
                ("height", self.extent(1, 1.)),
            ]),
        );
        layer.put("position", point(axis(0), axis(1)));
        layer.put("repeat", both(text("noRepeat")));
        layer
    }
    pub(super) fn rectangle(&self, corners: Option<&F>) -> F {
        let [l, t, r, b] = &self.0;
        let mut inset = obj([
            ("top", t.model()),
            ("right", r.model()),
            ("bottom", b.model()),
            ("left", l.model()),
        ]);
        if let Some(c) = corners {
            inset.put("round", obj(CORNERS.map(|k| (k, both(c.at(k).clone())))))
        }
        clipped(obj([("inset", inset)]), true)
    }
    pub(super) fn oval(&self) -> F {
        let middle = |i: usize| {
            let offset = Distance::sum(&[self.0[i].times(0.5), self.0[i + 2].times(-0.5)]);
            let mut pos = alignment(0.5);
            if offset.single() != Some(0.) {
                pos.put("offset", offset.model())
            }
            pos
        };
        let ellipse = obj([
            ("radiusX", self.extent(0, 0.5)),
            ("radiusY", self.extent(1, 0.5)),
            ("center", point(middle(0), middle(1))),
        ]);
        clipped(obj([("ellipse", ellipse)]), true)
    }
}

pub(super) fn turn(v: &F) -> Option<f64> {
    for k in ["innerRadius", "thickness"] {
        if let Some(x) = v.field(k) {
            dim(x, SCREEN)?;
        }
    }
    if scalar(v, "innerRadiusRatio", 3.)? <= 0. || scalar(v, "thicknessRatio", 9.)? <= 0. {
        return None;
    }
    let level = scalar(v, "level", 0.)?;
    if !(0.0..=10000.).contains(&level) {
        return None;
    }
    match v.field("useLevel") {
        None | Some(F::Bool(true)) => Some(level / 10000.),
        Some(F::Bool(false)) => Some(1.),
        _ => None,
    }
}

fn room(width: &F, insets: Option<&Insets>, stroke: Option<&Distance>) -> Option<Distance> {
    let width = Distance::read(&size(
        nonnegative(width.at("value"))?,
        allowed(width.string("unit")?, SCREEN)?,
    ))?;
    let mut terms = vec![width.clone()];
    if let Some(sides) = insets {
        for i in [0, 2] {
            for &(x, u) in &sides.0[i].0 {
                let part = if u == "percent" {
                    Distance::new(width.0[0].0 * x / 100., width.0[0].1)
                } else {
                    Distance::new(x, u)
                };
                terms.push(part.times(-1.))
            }
        }
    }
    if let Some(s) = stroke {
        terms.push(s.times(-1.))
    }
    let left = Distance::sum(&terms);
    (left.single()? > 0.).then_some(left)
}

pub(super) fn ring(
    v: &F,
    width: &F,
    insets: Option<&Insets>,
    stroke: Option<&F>,
    turn: f64,
) -> Option<F> {
    let stroke = match stroke {
        Some(s) => Some(Distance::read(s.at("width"))?),
        None => None,
    };
    let resolve = |key: &str, ratio: &str, usual: f64| {
        if let Some(length) = v.field(key) {
            return Distance::read(length);
        }
        Some(room(width, insets, stroke.as_ref())?.times(1. / scalar(v, ratio, usual)?))
    };
    let mut inner = resolve("innerRadius", "innerRadiusRatio", 3.)?;
    let thickness = resolve("thickness", "thicknessRatio", 9.)?;
    let mut outer = Distance::sum(&[inner.clone(), thickness]);
    outer.single()?;
    if let Some(s) = stroke {
        let half = s.times(0.5);
        inner = Distance::sum(&[inner, half.times(-1.)]);
        outer = Distance::sum(&[outer, half]);
        outer.single()?;
        if inner.single()? < 0. {
            return None;
        }
    }
    Some(path(&inner, &outer, insets, turn))
}

fn path(inner: &Distance, outer: &Distance, insets: Option<&Insets>, turn: f64) -> F {
    let center = [0, 1].map(|i| {
        let half = Distance::new(50., "percent");
        if let Some(s) = insets {
            Distance::sum(&[half, s.0[i].times(0.5), s.0[i + 2].times(-0.5)])
        } else {
            half
        }
    });
    let segment = |kind: &str, r: &Distance, angle: f64, sweep: bool| {
        let mut out = obj([("kind", text(kind))]);
        if kind == "arc" {
            out.put("rx", r.model());
            out.put("ry", r.model());
            out.put("rotation", n(0.));
            out.put("largeArc", F::Bool(turn < 1. && turn > 0.5));
            out.put("sweep", F::Bool(sweep))
        }
        out.put(
            "x",
            Distance::sum(&[center[0].clone(), r.times(angle.cos())]).model(),
        );
        out.put(
            "y",
            Distance::sum(&[center[1].clone(), r.times(angle.sin())]).model(),
        );
        out
    };
    let close = obj([("kind", text("close"))]);
    let mut parts = vec![];
    if turn < 1. {
        let end = turn * TAU;
        parts.extend([
            segment("move", inner, 0., false),
            segment("line", outer, 0., false),
            segment("arc", outer, end, true),
            segment("line", inner, end, false),
            segment("arc", inner, 0., false),
            close,
        ])
    } else {
        for r in
            std::iter::once(outer).chain((inner.single().unwrap_or_default() > 0.).then_some(inner))
        {
            parts.extend([
                segment("move", r, 0., false),
                segment("arc", r, PI, true),
                segment("arc", r, 0., true),
                close.clone(),
            ])
        }
    }
    let mut path = obj([("segments", F::List(parts))]);
    if turn >= 1. {
        path.put("fillRule", text("evenodd"))
    }
    clipped(obj([("boxPath", path)]), true)
}
