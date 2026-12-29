//! Screen-space motion of glass pieces. Node handles never enter these calculations.
use super::*;

#[derive(Clone, Copy)]
struct Rect {
    at: [f64; 2],
    size: [f64; 2],
}
impl Rect {
    fn read(v: &F) -> Read<Self> {
        Ok(Self {
            at: [get(v, "x")?, get(v, "y")?],
            size: [get(v, "width")?, get(v, "height")?],
        })
    }
    fn area(self) -> f64 {
        self.size[0] * self.size[1]
    }
    fn overlap(self, other: Self) -> [f64; 2] {
        [0, 1].map(|i| {
            (self.at[i] + self.size[i]).min(other.at[i] + other.size[i])
                - self.at[i].max(other.at[i])
        })
    }
    fn distance(self, other: Self) -> f64 {
        let [x, y] = self.overlap(other).map(|v| (-v).max(0.));
        let a = x.max(y);
        if a == 0. || !a.is_finite() {
            return a;
        }
        a * ((x / a).powi(2) + (y / a).powi(2)).sqrt()
    }
    fn part(self, other: Self) -> Self {
        let size = [0, 1].map(|i| self.size[i].min(other.size[i]));
        let at = [0, 1].map(|i| {
            if other.at[i] > self.at[i] {
                self.at[i] + self.size[i] - size[i]
            } else {
                self.at[i]
            }
        });
        Self { at, size }
    }
}

// In source order, the first still available piece covering half the smaller box wins.
pub(super) fn pairs(v: &F) -> Read<F> {
    let boxes = |key| {
        v.at(key)
            .items()
            .iter()
            .map(Rect::read)
            .collect::<Read<Vec<_>>>()
    };
    let before = boxes("before")?;
    let mut available = vec![true; before.len()];
    let mut found = Vec::new();
    for piece in boxes("after")? {
        let at = before.iter().enumerate().position(|(i, b)| {
            let [w, h] = piece.overlap(*b);
            available[i] && w.max(0.) * h.max(0.) >= piece.area().min(b.area()) / 2.
        });
        found.push(if let Some(i) = at {
            available[i] = false;
            number(i as f64)
        } else {
            F::Null
        });
    }
    Ok(F::List(found))
}

pub(super) fn sample(v: &F) -> Read<F> {
    let rule = v.at("rule");
    let target = Rect::read(v.at("box"))?;
    let radius = v.at("radius").number().unwrap_or(f64::INFINITY);
    let mut near = None;
    if let Some(scale) = rule.at("near").number().filter(|n| *n != 0.) {
        let spacing = v.at("spacing").number().unwrap_or(f64::INFINITY);
        let times = get(rule, "times")?;
        for item in v.at("others").items() {
            let rect = Rect::read(item)?;
            let d = target.distance(rect);
            if d <= spacing
                && target.area() < times * rect.area()
                && near.is_none_or(|(previous, _, _)| d < previous)
            {
                near = Some((d, rect.part(target), [scale; 2]));
            }
        }
    }
    let (source, scale) = if let Some((_, rect, scale)) = near {
        (rect, scale)
    } else {
        let (scale, most) = (get(rule, "scale")?, get(rule, "most")?);
        (target, target.size.map(|s| scale.min(1. + most / s)))
    };
    let frame = |t: f64| {
        let mix = |a: f64, b: f64| a + (b - a) * t;
        let sizes = [0, 1].map(|i| mix(source.size[i], target.size[i]) * mix(scale[i], 1.) / 2.);
        let drawn = radius.min(sizes[0]).min(sizes[1]);
        let shift = [0, 1].map(|i| {
            let mid = |r: Rect| r.at[i] + r.size[i] / 2.;
            mix(mid(source), mid(target))
                - sizes[i]
                - target.at[i]
                - target.size[i] * (1. - mix(scale[i], 1.)) / 2.
        });
        [
            shift[0],
            shift[1],
            drawn / mix(scale[0], 1.),
            drawn / mix(scale[1], 1.),
        ]
    };
    let enter = v.string("phase") == Some("enter");
    let samples: Vec<_> = (0..=128)
        .map(|i| {
            let at = i as f64 / 128.;
            let [x, y, rx, ry] = frame(if enter { at } else { 1. - at });
            [at, x, y, rx, ry]
        })
        .collect();
    let thin = |cols: &[usize]| -> Read<F> {
        if samples
            .iter()
            .any(|row| cols.iter().any(|&i| !row[i].is_finite()))
        {
            return Err(INVALID.into());
        }
        let kept = rows::keep(samples.len(), 0.1, |i, a, b| {
            let t = (samples[i][0] - samples[a][0]) / (samples[b][0] - samples[a][0]);
            cols.iter()
                .map(|&j| {
                    (samples[i][j] - samples[a][j] - t * (samples[b][j] - samples[a][j])).abs()
                })
                .fold(0., f64::max)
        })?;
        Ok(F::List(
            kept.into_iter()
                .map(|i| {
                    numbers(
                        std::iter::once(samples[i][0]).chain(cols.iter().map(|&j| samples[i][j])),
                    )
                })
                .collect(),
        ))
    };
    let mut out = F::object([
        (
            "box",
            F::object([
                ("width", number(source.size[0])),
                ("height", number(source.size[1])),
            ]),
        ),
        (
            "scale",
            F::object([("x", number(scale[0])), ("y", number(scale[1]))]),
        ),
        ("isNear", F::Bool(near.is_some())),
        ("radius", thin(&[3])?),
    ]);
    if scale[0] != scale[1] {
        out.put("vertical", thin(&[4])?);
    }
    if frame(0.)[..2].iter().any(|s| s.abs() > 1e-9) {
        out.put("shift", thin(&[1, 2])?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read(s: &str) -> F {
        serde_json::from_str(s).expect("glass")
    }
    #[test]
    fn each_half_overlap_is_taken_once() {
        let b = r#"{"x":0,"y":0,"width":10,"height":10}"#;
        let a = r#"{"x":5,"y":0,"width":10,"height":10}"#;
        assert_eq!(
            pairs(&read(&format!(
                r#"{{"before":[{b},{b}],"after":[{a},{a},{a}]}}"#
            ))),
            Ok(read("[0,1,null]"))
        );
    }
    #[test]
    fn nearest_box_supplies_only_the_visible_piece() {
        let v = read(
            r#"{"rule":{"near":0.7,"times":5},"box":{"x":25,"y":0,"width":30,"height":10},"others":[{"x":0,"y":0,"width":20,"height":20}],"spacing":5,"phase":"enter"}"#,
        );
        let plan = sample(&v).expect("nearest piece");
        assert_eq!(plan.at("box"), &read(r#"{"width":20,"height":10}"#));
        assert_eq!(plan.at("isNear"), &F::Bool(true));
        assert!(plan.at("shift").items().len() >= 2);
    }
}
