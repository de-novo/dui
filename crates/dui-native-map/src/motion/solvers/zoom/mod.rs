//! A measured screen zoom has two independently transformed contents
//! inside one moving, rounded box. Sample and simplify them together.
use super::*;
mod paint;
mod tracks;

type Pair = [f64; 2];
#[derive(Clone, Copy)]
struct Content {
    at: Pair,
    scale: f64,
}
#[derive(Clone, Copy)]
struct End {
    center: Pair,
    size: Pair,
    outer: f64,
    inside: [Content; 2],
    radius: f64,
}
struct Moment {
    offset: f64,
    share: f64,
    shown: f64,
    at: Pair,
    size: Pair,
    radius: f64,
    inside: [Content; 2],
}
struct Scene {
    sizes: [Pair; 2],
    ends: [End; 2],
    enter: bool,
    over: f64,
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn obj<const N: usize>(pairs: [(&str, F); N]) -> F {
    F::object(pairs)
}
fn pair(v: &F, x: &str, y: &str) -> Option<Pair> {
    Some([v.at(x).number()?, v.at(y).number()?])
}
fn size(v: &F) -> Option<Pair> {
    pair(v, "width", "height")
}
fn point(v: &F) -> Option<Pair> {
    pair(v, "x", "y")
}

impl Scene {
    fn read(v: &F) -> Read<Self> {
        let screen = v.at("size");
        let src = v.at("source");
        let [w, h] = size(screen).ok_or("The size of the element is not known")?;
        let why = "The element that the screen grows from is not known";
        let [x, y] = point(src).ok_or(why)?;
        let [sw, sh] = size(src).filter(|_| yes(v, "node")).ok_or(why)?;
        let aligned = v.field("aligned").filter(|a| **a != F::Null);
        let why = "The rectangle that the element is aligned with is not known";
        let [ax, ay] = if let Some(area) = aligned {
            point(area).ok_or(why)?
        } else {
            [default(screen, "x", 0.)?, default(screen, "y", 0.)?]
        };
        let [aw, ah] = size(aligned.unwrap_or(screen)).ok_or(why)?;
        // f64::min and max discard a single NaN, whereas a zero divided
        // by zero prevents the original rectangle from defining a scale.
        let enter = v.string("phase") == Some("enter");
        if (aw / sw).is_nan()
            || (ah / sh).is_nan()
            || (enter && ((sw / w).is_nan() || (sh / h).is_nan()))
        {
            return Err(INVALID.into());
        }
        let fits = (aw / sw).min(ah / sh);
        let unit = if enter { 1. / (sw / w).max(sh / h) } else { 1. };
        let small = End {
            center: [x + sw / 2., y + sh / 2.],
            size: [sw * unit, sh * unit],
            outer: 1. / unit,
            inside: [
                Content {
                    at: [-ax * unit / fits, -ay * unit / fits],
                    scale: unit / fits,
                },
                Content {
                    at: [0.; 2],
                    scale: unit,
                },
            ],
            radius: src.at("cornerRadius").number().unwrap_or(0.) * unit,
        };
        let full = End {
            center: [w / 2., h / 2.],
            size: [w, h],
            outer: 1.,
            inside: [
                Content {
                    at: [0.; 2],
                    scale: 1.,
                },
                Content {
                    at: [ax, ay],
                    scale: fits,
                },
            ],
            radius: v.at("cornerRadius").number().unwrap_or(0.),
        };
        Ok(Self {
            sizes: [[w, h], [sw, sh]],
            ends: if enter { [small, full] } else { [full, small] },
            enter,
            over: get(v.at("rule"), "over")?,
        })
    }
    fn moment(&self, offset: f64, share: f64, shrink: f64) -> Moment {
        let [a, b] = self.ends;
        let outer = mix(a.outer, b.outer, share) * (1. - shrink);
        let size = std::array::from_fn(|i| mix(a.size[i], b.size[i], share) * outer);
        let at =
            std::array::from_fn(|i| mix(a.center[i], b.center[i], share - shrink) - size[i] / 2.);
        let inside = std::array::from_fn(|i| {
            let (left, right) = (a.inside[i], b.inside[i]);
            Content {
                at: std::array::from_fn(|j| at[j] + mix(left.at[j], right.at[j], share) * outer),
                scale: mix(left.scale, right.scale, share) * outer,
            }
        });
        Moment {
            offset,
            share,
            shown: (share / self.over).min(1.),
            at,
            size,
            radius: mix(a.radius, b.radius, share) * outer,
            inside,
        }
    }
    // On exit the box follows the remaining displacement one frame late.
    // Evaluate eight substeps without advancing the spring until the frame ends.
    fn shrinking(&self, spring: &F, most: f64, seconds: f64, sin_cos: SinCos) -> Read<Vec<Moment>> {
        const FRAME: f64 = 1. / 60.;
        let count = (seconds / FRAME).ceil() as usize;
        if count == 0 {
            return Err(INVALID.into());
        }
        if count > MAX_FRAMES / 8 {
            return Err(LIMIT.into());
        }
        let solver = spring::Spring::read(spring, sin_cos)?;
        let left = |t: f64| {
            if t > 0. {
                Ok(-solver.state(-1., 0., t)?[0])
            } else {
                Ok::<_, String>(1.)
            }
        };
        let mut samples = Vec::with_capacity(count * 8 + 1);
        let (mut value, mut speed, mut goal) = (0., 0., 1.);
        for i in 0..count {
            let frame = i as f64;
            let within = |part| solver.state(value - goal, speed, part * FRAME);
            for j in 0..8 {
                let part = f64::from(j) / 8.;
                let t = frame + part;
                samples.push(self.moment(
                    t / count as f64,
                    1. - left(t * FRAME)?,
                    (goal + within(part)?[0]) * most,
                ));
            }
            let next = within(1.)?;
            (value, speed, goal) = (goal + next[0], next[1], left(frame * FRAME)?);
        }
        samples.push(self.moment(1., 1., 0.));
        Ok(samples)
    }
}
impl Moment {
    fn seen(&self, index: usize) -> [f64; 5] {
        let Content { at: [x, y], scale } = self.inside[index];
        [
            (self.at[0] - x) / scale,
            (self.at[1] - y) / scale,
            self.size[0] / scale,
            self.size[1] / scale,
            self.radius / scale,
        ]
    }
    // Account for each clip in local coordinates at the largest drawn scale.
    // A unit of opacity or color counts as twelve points.
    fn edges(&self, scene: &Scene, largest: Pair) -> Read<[f64; 25]> {
        let mut row = [0.; 25];
        let [x, y] = self.at;
        row[..5].copy_from_slice(&[x, y, x + self.size[0], y + self.size[1], self.radius]);
        for (i, content) in self.inside.iter().enumerate() {
            let [x, y] = content.at;
            let [w, h] = scene.sizes[i];
            let span = content.scale * w.max(h);
            let k = 5 + 4 * i;
            row[k..k + 4].copy_from_slice(&[x, y, x + span, y + span]);
            let k = 13 + 5 * i;
            row[k..k + 5].copy_from_slice(&self.seen(i).map(|n| n * largest[i]));
        }
        row[23] = self.share * 12.;
        row[24] = self.shown * 12.;
        if row.iter().all(|n| n.is_finite()) {
            Ok(row)
        } else {
            Err(INVALID.into())
        }
    }
}
fn kept(scene: &Scene, samples: &[Moment]) -> Read<Vec<usize>> {
    let largest = std::array::from_fn(|i| {
        samples
            .iter()
            .map(|m| m.inside[i].scale)
            .fold(f64::NEG_INFINITY, f64::max)
    });
    let edges = samples
        .iter()
        .map(|m| m.edges(scene, largest))
        .collect::<Read<Vec<_>>>()?;
    rows::keep(samples.len(), 0.1, |i, a, b| {
        let t = (samples[i].offset - samples[a].offset) / (samples[b].offset - samples[a].offset);
        (0..25)
            .map(|j| (edges[i][j] - edges[a][j] - t * (edges[b][j] - edges[a][j])).abs())
            .fold(0., f64::max)
    })
}
pub(super) fn run(v: &F, sin_cos: SinCos) -> Read<F> {
    let scene = Scene::read(v)?;
    let rule = v.at("rule");
    let spring = crate::motion::overlay(
        &obj([("mass", number(1.))]),
        rule.at("springs").at(v.string("phase").unwrap_or_default()),
    );
    let shrink = rule
        .at("shrinks")
        .number()
        .filter(|n| !scene.enter && *n != 0.);
    let (samples, timing) = if let Some(by) = shrink {
        let seconds = get(rule, "seconds")?;
        let args = obj([
            ("duration", number(seconds)),
            ("fillMode", text("both")),
            ("timingFunction", text("CAMediaTimingFunctionName.linear")),
        ]);
        (
            scene.shrinking(&spring, by / scene.sizes[0][0], seconds, sin_cos)?,
            obj([("type", text("CAMediaTiming")), ("arguments", args)]),
        )
    } else {
        let fixed = (0..=128)
            .map(|i| {
                let t = f64::from(i) / 128.;
                scene.moment(t, t, 0.)
            })
            .collect();
        (
            fixed,
            obj([
                ("type", text("UISpringTimingParameters")),
                ("arguments", spring),
            ]),
        )
    };
    let moments = kept(&scene, &samples)?
        .into_iter()
        .map(|i| &samples[i])
        .collect::<Vec<_>>();
    let effects = tracks::effects(v, &scene, &moments)?;
    Ok(obj([("timing", timing), ("effects", F::List(effects))]))
}
