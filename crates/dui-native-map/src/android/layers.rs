//! Graphics layers scale first, rotate about the pivot, then translate.
//! Multiple writes to the same component use the last value.
use super::*;

struct Layer {
    x: F,
    y: F,
    rx: f64,
    ry: f64,
    rz: f64,
    sx: f64,
    sy: f64,
    camera: f64,
}

fn rotate(degrees: f64) -> F {
    obj([("rotate", obj([("degrees", n(degrees))]))])
}
fn translate(x: F, y: F) -> F {
    obj([("translate", point(x, y))])
}
fn axis(v: &F) -> Option<(f64, &str)> {
    Some((v.at("value").number()?, allowed(v.string("unit")?, SCREEN)?))
}

impl Layer {
    fn read(v: &F) -> Option<Self> {
        let plain = |k: &str, d: f64| match v.field(k) {
            Some(r) if !r.has("unit") => r.at("value").number(),
            Some(_) => None,
            None => Some(d),
        };
        let offset = |k: &str| {
            let p = v.at(k);
            if *p == F::Null {
                return Some(size(0., "px"));
            }
            axis(p)?;
            Some(p.clone())
        };
        Some(Self {
            x: offset("translationX")?,
            y: offset("translationY")?,
            rx: plain("rotationX", 0.)?,
            ry: plain("rotationY", 0.)?,
            rz: plain("rotationZ", 0.)?,
            sx: plain("scaleX", 1.)?,
            sy: plain("scaleY", 1.)?,
            camera: plain("cameraDistance", 8.)?,
        })
    }

    fn operations(self) -> Option<Vec<F>> {
        if self.camera <= 0. {
            return None;
        }
        let mut ops = vec![];
        if self.sx != 1. || self.sy != 1. {
            ops.push(obj([("scale", point(n(self.sx), n(self.sy)))]))
        }
        if self.rz != 0. {
            ops.push(rotate(self.rz))
        }
        if self.rx != 0. || self.ry != 0. {
            for (x, y, r) in [(0., 1., self.ry), (1., 0., self.rx)] {
                if r != 0. {
                    ops.push(obj([(
                        "rotate3d",
                        obj([("x", n(x)), ("y", n(y)), ("z", n(0.)), ("degrees", n(r))]),
                    )]))
                }
            }
            ops.push(obj([(
                "perspective",
                obj([("distance", size(self.camera * 72., "px"))]),
            )]))
        }
        if axis(&self.x)?.0 != 0. || axis(&self.y)?.0 != 0. {
            ops.push(translate(self.x, self.y))
        }
        Some(ops)
    }

    fn set(&mut self, entry: &F) -> Option<()> {
        let fact = entry.at("fact");
        let rule = entry.at("rule");
        let part = rule.string("part")?;
        let v = fact.at("value");
        if matches!(part, "translateX" | "translateY") {
            let u = fact.field("unit").unwrap_or(rule.at("unit")).text()?;
            let value = size(v.number()?, allowed(u, SCREEN)?);
            if part == "translateX" {
                self.x = value
            } else {
                self.y = value
            }
            return Some(());
        }
        if fact.has("unit") {
            return None;
        }
        if part == "offset" {
            only(v, &["x", "y"])?;
            let px = |k| Some(size(v.at(k).number().filter(|x| x.fract() == 0.)?, "px"));
            self.x = px("x")?;
            self.y = px("y")?;
            return Some(());
        }
        let amount = v.number()?;
        match part {
            "rotateX" => self.rx = amount,
            "rotateY" => self.ry = amount,
            "rotate" => self.rz = amount,
            "scaleX" => self.sx = amount,
            "scaleY" => self.sy = amount,
            "scale" => {
                self.sx = amount;
                self.sy = amount
            }
            "cameraDistance" => self.camera = amount,
            _ => return None,
        }
        Some(())
    }
}

pub(super) fn group(entries: &F) -> Option<F> {
    let mut layer = Layer::read(&F::Null)?;
    for item in entries.items() {
        layer.set(item)?
    }
    let mut ops = layer.operations()?;
    if ops.is_empty() {
        ops.push(rotate(0.))
    }
    Some(one(obj([
        ("property", text("transform")),
        ("value", operations("transforms", ops)),
    ])))
}
pub(super) fn layer(v: &F) -> Option<F> {
    let ops = Layer::read(v)?.operations()?;
    if ops.is_empty() {
        skip()
    } else {
        Some(operations("transforms", ops))
    }
}
pub(super) fn offset(v: &F, o: &F) -> Option<F> {
    let (mut x, ux) = axis(v.at("x"))?;
    let (y, uy) = axis(v.at("y"))?;
    if x != 0. {
        match o.string("direction")? {
            "rtl" => x = -x,
            "ltr" => (),
            _ => return None,
        }
    }
    Some(operations(
        "transforms",
        vec![translate(size(x, ux), size(y, uy))],
    ))
}
