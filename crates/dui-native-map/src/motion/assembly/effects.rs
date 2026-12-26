//! Resolve Android animation attributes in declaration order. Validate
//! the endpoints before pivots so the first missing input remains visible.
use super::*;
use crate::motion::numeric;

struct Resource<'a> {
    rule: &'a F,
    given: &'a F,
    scalars: &'a F,
}
impl Resource<'_> {
    fn read(&self, key: &str, default: &F, moves: bool) -> Read<F> {
        let value = self
            .given
            .field(key)
            .filter(|v| exists(v))
            .unwrap_or(default);
        if value.text().is_none() {
            return Ok(value.clone());
        }
        prepare::Action::Resource.read(&obj([
            ("what", text(key)),
            ("value", value.clone()),
            ("moves", F::Bool(moves)),
            ("scalar", self.scalars.at(key).clone()),
        ]))
    }
    fn end(&self, field: &str) -> Read<F> {
        let part = self.rule.string("part");
        let read = |k: &F| {
            let key = k.text().unwrap_or_default();
            let default = self
                .rule
                .at("defaults")
                .field(key)
                .unwrap_or(self.rule.at("rest"));
            let value = self.read(key, default, part == Some("translate"))?;
            if part == Some("scale")
                && let Some(fraction) = value.at("fraction").number()
            {
                return Ok(n(fraction));
            }
            Ok(value)
        };
        let keys = self.rule.at(field);
        if let F::List(keys) = keys {
            keys.iter().map(read).collect::<Read<_>>().map(F::List)
        } else {
            read(keys)
        }
    }
    fn pivot(&self) -> Read<F> {
        let mut result = Vec::new();
        for key in self.rule.at("pivot").items().iter().filter_map(F::text) {
            let value = self.read(key, &n(0.), false)?;
            if value.is_object() && !truth(value.at("unit")) {
                result.push(value.at("fraction").clone())
            } else if value.number() == Some(0.) {
                result.push(n(0.))
            } else {
                return Err(gap("pixelPivot", key));
            }
        }
        Ok(F::List(result))
    }
    fn extend(&self, end: &str, size: &F) -> Read<F> {
        let mut op = obj([("kind", text("edgeExtend"))]);
        for (side, axis) in [
            ("Top", "height"),
            ("Right", "width"),
            ("Bottom", "height"),
            ("Left", "width"),
        ] {
            let key = format!("{end}Extend{side}");
            let value = self.read(&key, &n(0.), false)?;
            let (amount, unit) = if let Some(unit) = value.string("unit") {
                (num(&value, "value", f64::NAN), unit)
            } else if value.is_object() {
                let dimension = size
                    .at(axis)
                    .number()
                    .ok_or("The size of the window is not known")?;
                (num(&value, "fraction", f64::NAN) * dimension, "px")
            } else {
                (
                    value
                        .number()
                        .or_else(|| self.scalars.at(&key).number())
                        .unwrap_or(f64::NAN),
                    "px",
                )
            };
            let positive = if amount < 0. { 0. } else { amount };
            let length = if positive.is_finite() {
                n(positive)
            } else {
                obj([("nonFinite", text(&js_text(positive)))])
            };
            op.put(
                &side.to_lowercase(),
                obj([("value", length), ("unit", text(unit))]),
            );
        }
        Ok(obj([
            ("kind", text("filters")),
            ("operations", F::List(vec![op])),
        ]))
    }
}
pub(super) fn effect(v: &F) -> Read<F> {
    let rule = v.at("rule");
    let input = Resource {
        rule,
        given: v.at("given"),
        scalars: v.at("scalars"),
    };
    for k in rule.at("needs").items().iter().filter_map(F::text) {
        if !input.given.has(k) {
            return Err(gap("A motion value is not known", k));
        }
    }
    let extend = rule.has("extends");
    let mut frames = Vec::new();
    for (i, end) in ["from", "to"].into_iter().enumerate() {
        let value = if extend {
            input.extend(end, v.at("size"))?
        } else {
            input.end(end)?
        };
        frames.push(obj([("offset", n(i as f64)), ("value", value)]))
    }
    if rule.has("part") {
        let mut out = obj([("frames", F::List(frames))]);
        if rule.has("pivot") {
            out.put("pivot", input.pivot()?)
        }
        return Ok(out);
    }
    let property = if extend {
        "filter"
    } else {
        for frame in &mut frames {
            let value = numeric(
                v.string("platform").unwrap_or_default(),
                frame.at("value"),
                name(v),
            )?;
            frame.put(
                "value",
                obj([("kind", text("number")), ("value", n(value))]),
            );
        }
        rule.string("property").unwrap_or_default()
    };
    Ok(obj([(
        "tracks",
        F::List(vec![obj([
            ("property", text(property)),
            ("keyframes", F::List(frames)),
        ])]),
    )]))
}
