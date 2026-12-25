//! Express an outer clip or blur in the local coordinates of a transformed layer.
use crate::foundation::number::six_decimals as round;
use serde_json::{Value as V, json};

struct Axis {
    factor: f64,
    moves: Vec<(String, f64)>,
}

impl Axis {
    fn read(ops: &[V], key: &str, ignore_turn: bool) -> Option<Self> {
        let mut factor = 1.;
        let mut moves = Vec::<(String, f64)>::new();
        for op in ops {
            if ignore_turn && op.get("rotate").is_some() {
                continue;
            }
            if !super::only(op, &["translate", "scale"]) {
                return None;
            }
            if let Some(s) = op.get("scale") {
                let scale = s[key].as_f64()?;
                factor *= scale;
                for (_, v) in &mut moves {
                    *v *= scale
                }
            }
            if let Some(t) = op.get("translate") {
                moves.push(term(&t[key])?)
            }
        }
        (factor > 0.).then_some(Self { factor, moves })
    }

    fn edge(&self, length: &V, origin: &V, far: bool) -> Option<V> {
        let mut sum = self.scaled(length)?;
        let kept = 1. - 1. / self.factor;
        let (unit, base) = term(origin)?;
        let sign = if far { 1. } else { -1. };
        if far {
            sum.add("percent", 100. * kept)
        }
        sum.add(&unit, -sign * base * kept);
        for (u, n) in &self.moves {
            sum.add(u, n * (sign / self.factor))
        }
        Some(sum.value())
    }

    fn scaled(&self, length: &V) -> Option<Sum> {
        let terms = length["sum"]
            .as_array()
            .map_or(std::slice::from_ref(length), Vec::as_slice);
        let mut sum = Sum(vec![]);
        for t in terms {
            let (u, n) = term(t)?;
            sum.add(&u, n * (1. / self.factor))
        }
        Some(sum)
    }
}

fn term(v: &V) -> Option<(String, f64)> {
    Some((v["unit"].as_str()?.to_owned(), v["value"].as_f64()?))
}

struct Sum(Vec<(String, f64)>);

impl Sum {
    fn add(&mut self, unit: &str, value: f64) {
        if let Some((_, n)) = self.0.iter_mut().find(|(u, _)| u == unit) {
            *n += value
        } else {
            self.0.push((unit.to_owned(), value))
        }
    }

    fn value(self) -> V {
        let terms = self
            .0
            .iter()
            .filter_map(|(u, n)| {
                let v = round(*n);
                (v != 0.).then(|| json!({"value":v,"unit":u}))
            })
            .collect::<Vec<_>>();
        match terms.as_slice() {
            [] => json!({"value":0,"unit":self.0.first().map(|p|&p.0)}),
            [one] => one.clone(),
            _ => json!({"sum":terms}),
        }
    }
}

pub fn clip(input: &V, ops: &V, origin: &V) -> Option<V> {
    if input["kind"] != "clipShape" {
        return None;
    }
    let (x, y) = (
        Axis::read(ops.as_array()?, "x", false)?,
        Axis::read(ops.as_array()?, "y", false)?,
    );
    let mut out = input.clone();
    for item in out["clips"].as_array_mut()? {
        if !super::only(item, &["shape"]) {
            return None;
        }
        let inset = &item["shape"]["inset"];
        let mut result = json!({
            "left":x.edge(&inset["left"],&origin["x"],false)?,
            "right":x.edge(&inset["right"],&origin["x"],true)?,
            "top":y.edge(&inset["top"],&origin["y"],false)?,
            "bottom":y.edge(&inset["bottom"],&origin["y"],true)?
        });
        if let Some(corners) = inset["round"].as_object() {
            for (k, v) in corners {
                result["round"][k] =
                    json!({"x":x.scaled(&v["x"])?.value(),"y":y.scaled(&v["y"])?.value()})
            }
        }
        item["shape"] = json!({"inset":result})
    }
    Some(out)
}

pub fn filter(input: &V, ops: &V) -> Option<V> {
    let mut value = input.clone();
    let Some(list) = value["operations"].as_array_mut() else {
        return Some(value);
    };
    if list.iter().any(|v| v["kind"] == "blur") {
        let x = Axis::read(ops.as_array()?, "x", true)?;
        if Axis::read(ops.as_array()?, "y", true)?.factor != x.factor {
            return None;
        }
        for v in list.iter_mut().filter(|v| v["kind"] == "blur") {
            v["radius"]["value"] = json!(round(v["radius"]["value"].as_f64()? / x.factor));
        }
    }
    Some(value)
}
