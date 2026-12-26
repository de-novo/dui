//! A curve may be a table constant, an SDK call or four direct controls.
use super::*;

fn simple(kind: &str) -> F {
    F::object([("kind", text(kind))])
}
fn curve(kind: &str, key: &str, value: F) -> F {
    F::object([("kind", text(kind)), (key, value)])
}
fn bezier(values: F) -> F {
    curve("cubicBezier", "points", values)
}
fn split(at: F, first: F, second: F) -> F {
    F::object([
        ("kind", text("split")),
        ("at", at),
        ("first", first),
        ("second", second),
    ])
}
pub(super) fn flipped(v: F) -> F {
    match v.string("kind") {
        Some("linear") => v,
        Some("flipped") => v.at("easing").clone(),
        _ => curve("flipped", "easing", v),
    }
}
fn end(kind: &str, v: F) -> Read<F> {
    match kind {
        "in" => Ok(v),
        "out" => Ok(flipped(v)),
        "inOut" => Ok(split(number(0.5), v.clone(), flipped(v))),
        _ => Err(gap("The easing mode is not known", kind)),
    }
}
fn written(rule: &F) -> Read<F> {
    if let Some(name) = rule.text() {
        return Ok(simple(name));
    }
    if let Some(key) = rule.string("open") {
        return Err(gap(key, ""));
    }
    let (kind, v) = rule
        .pairs()
        .iter()
        .find(|(k, _)| k != "approximate")
        .ok_or("The curve is not known")?;
    let out = match kind.as_str() {
        "bezier" => bezier(v.clone()),
        "path" => curve("bezierPath", "segments", v.clone()),
        "power" => curve("power", "exponent", v.clone()),
        "elastic" => curve("elastic", "period", v.clone()),
        "cycle" => curve("cycle", "count", v.clone()),
        "flipped" => flipped(written(v)?),
        "split" => {
            let [at, first, second] = v.items() else {
                return Err("The curve is not known".into());
            };
            split(at.clone(), written(first)?, written(second)?)
        }
        _ => return Err(gap("The motion table has an unknown curve", kind)),
    };
    if let Some(near) = rule.at("approximate").number() {
        return match out.string("kind") {
            Some("cubicBezier") => sampled(out.at("points").items().to_vec(), near),
            Some("bezierPath") => points::approximate(out.at("segments"), near),
            name => Err(gap(
                "Only a curve of Bézier segments is read from a table",
                name.unwrap_or_default(),
            )),
        };
    }
    Ok(out)
}
fn sampled(mut control: Vec<F>, near: f64) -> Read<F> {
    control.extend([number(1.), number(1.)]);
    points::approximate(&F::List(vec![F::List(control)]), near)
}
fn member<'a>(values: &'a F, path: &str) -> &'a F {
    if let Some(v) = values.field(path) {
        return v;
    }
    path.split('.').fold(values, |v, k| {
        if let Some(found) = k
            .parse::<usize>()
            .ok()
            .and_then(|index| v.items().get(index))
        {
            found
        } else {
            v.at(k)
        }
    })
}
// String(value) for the source spelling in an easing-mode diagnostic.
fn spelling(v: &F) -> String {
    match v {
        F::Text(s) => s.clone(),
        F::Bool(b) => b.to_string(),
        F::Number(n) => crate::foundation::number::js_text(n.value),
        F::Null => "null".into(),
        F::Record(_) => "[object Object]".into(),
        F::List(items) => items
            .iter()
            .map(|item| {
                if item == &F::Null {
                    String::new()
                } else {
                    spelling(item)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
    }
}
struct Call<'a> {
    platform: &'a str,
    rule: &'a F,
    values: F,
    depth: usize,
}
impl Call<'_> {
    fn name(&self, k: &str) -> &str {
        self.rule.string(k).unwrap_or_default()
    }
    fn get(&self, path: &str) -> Read<f64> {
        numeric(self.platform, member(&self.values, path), path)
    }
    fn parameter(&self, k: &str) -> Read<f64> {
        self.get(self.name(k))
    }
    fn nested(&self, k: &str) -> Read<F> {
        let v = self.values.at(self.name(k));
        read(
            self.platform,
            if *v == F::Null { self.rule.at(k) } else { v },
            self.depth + 1,
        )
    }
    fn controls(&self) -> Read<Vec<F>> {
        self.rule
            .at("points")
            .items()
            .iter()
            .filter_map(F::text)
            .map(|p| self.get(p).map(number))
            .collect()
    }
    fn joined(&self) -> Read<F> {
        let mut values = vec![];
        for k in self.rule.at("points").items().iter().filter_map(F::text) {
            for axis in ["dx", "dy"] {
                values.push(number(numeric(
                    self.platform,
                    self.values.at(k).at(axis),
                    k,
                )?))
            }
        }
        if values.len() != 10 {
            return Err("The curve is not known".into());
        }
        let mut last = values.split_off(6);
        last.extend([number(1.), number(1.)]);
        Ok(curve(
            "bezierPath",
            "segments",
            F::List(vec![F::List(values), F::List(last)]),
        ))
    }
    fn path(&self) -> Read<F> {
        let near = self.rule.at("approximate").number();
        if let Some(data) = self.values.field(self.name("data")) {
            return points::path(data, near.unwrap_or_default());
        }
        let [x, y, x2, _] = self.rule.at("points").items() else {
            return Err("The curve is not known".into());
        };
        if self.values.has(x2.text().unwrap_or_default()) {
            let control = self.controls()?;
            return if let Some(near) = near {
                sampled(control, near)
            } else {
                Ok(bezier(F::List(control)))
            };
        }
        let (x, y) = (
            self.get(x.text().unwrap_or_default())?,
            self.get(y.text().unwrap_or_default())?,
        );
        if let Some(near) = near {
            return sampled(vec![number(x), number(y)], near);
        }
        Ok(bezier(numbers([
            2. * x / 3.,
            2. * y / 3.,
            (2. * x + 1.) / 3.,
            (2. * y + 1.) / 3.,
        ])))
    }
    fn mode(&self) -> Read<F> {
        let v = if self.rule.has("power") {
            curve("power", "exponent", number(self.parameter("power")?))
        } else {
            written(self.rule.at("curve"))?
        };
        let name = self
            .values
            .field("EasingMode")
            .map(spelling)
            .unwrap_or_else(|| "undefined".into());
        let mode = name.rsplit("Ease").next().unwrap_or_default();
        match mode {
            "In" | "in" => end("in", v),
            "Out" | "out" => end("out", v),
            "InOut" | "inOut" => end("inOut", v),
            _ => Err(gap("The easing mode is not known", mode)),
        }
    }
    fn build(&self, kind: &str) -> Read<F> {
        let n = |key| self.parameter(key).map(number);
        let place = |v| end(self.name("end"), v);
        match kind {
            "spline" => points::spline(self.rule),
            "bezier" => Ok(bezier(F::List(self.controls()?))),
            "joined" => self.joined(),
            "flipped" => Ok(flipped(self.nested("curve")?)),
            "interval" => Ok(F::object([
                ("kind", text("interval")),
                ("start", n("start")?),
                ("end", n("end")?),
                ("easing", self.nested("curve")?),
            ])),
            "split" => Ok(split(
                n("at")?,
                self.nested("first")?,
                self.nested("second")?,
            )),
            "sawtooth" | "cycle" => Ok(curve(kind, "count", n("count")?)),
            "threshold" => Ok(points::threshold(self.parameter("at")?)),
            "path" => self.path(),
            "squares" => place(curve(
                "power",
                "exponent",
                number(2. * self.parameter("factor")?),
            )),
            "back" => {
                let tension = self.parameter("tension")?
                    * if self.rule.has("extra") {
                        self.parameter("extra")?
                    } else {
                        1.
                    };
                place(bezier(numbers([1. / 3., 0., 2. / 3., -tension / 3.])))
            }
            "elastic" => place(flipped(curve("elastic", "period", n("period")?))),
            "through" => {
                let key = self.name("through");
                let F::List(items) = self.values.at(key) else {
                    return Err(gap("The list is not known", key));
                };
                Ok(curve(
                    "bezierPath",
                    "segments",
                    points::through(self.platform, items, self.parameter("tension")?)?,
                ))
            }
            "easingMode" => self.mode(),
            _ => Err(gap("The motion table has an unknown curve", kind)),
        }
    }
}

pub(super) fn read(platform: &str, value: &F, depth: usize) -> Read<F> {
    if depth > 32 {
        return Err("The motion curve is nested too deeply".into());
    }
    if value.items().len() == 4 {
        return Ok(bezier(F::List(
            value
                .items()
                .iter()
                .map(|v| numeric(platform, v, "control point").map(number))
                .collect::<Read<_>>()?,
        )));
    }
    if let Some(reason) = value.string("open") {
        return Err(gap(reason, ""));
    }
    let name = value
        .string("type")
        .or_else(|| value.text())
        .ok_or("The curve is not known")?;
    if name == "linear" {
        return Ok(simple(name));
    }
    let entry =
        rule(platform, "curves", name)?.ok_or_else(|| gap("The curve is not known", name))?;
    let Some(kind) = entry.string("call") else {
        return written(&entry);
    };
    let mut values = arguments::resolve(&entry, value.at("arguments"))?;
    // An explicitly unset argument suppresses its default but does not
    // count as written for validation or for choosing a call form.
    for key in value.at("unset").items().iter().filter_map(F::text) {
        values.assign(entry.at("rename").string(key).unwrap_or(key), None);
    }
    if let Some(label) = entry.string("named").and_then(|k| values.field(k)) {
        return read(platform, label, depth + 1);
    }
    Call {
        platform,
        rule: &entry,
        values,
        depth,
    }
    .build(kind)
}
