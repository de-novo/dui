//! Resolve the anchors and priority of each constraint before emitting the
//! equations for this view. Geometry from guides stays relative to its owner.
use super::{ElementInputs, F, shapes::keyword, table};
use crate::foundation::number::{js_text, six_decimals as tidy};
use serde_json::{Value as V, json};
mod frames;
mod visual;

pub use frames::inputs;
pub(super) use frames::{placed, read};

fn data() -> Option<&'static V> {
    Some(&table()?["constraints"])
}

fn plain(v: &V) -> &V {
    v.get("value").unwrap_or(v)
}

fn field<'a>(v: &'a V, name: &str) -> &'a V {
    plain(&v[name])
}

fn list(v: &V) -> &[V] {
    v.as_array().map_or(std::slice::from_ref(v), Vec::as_slice)
}

fn number(v: &V, k: &str, d: f64) -> Option<f64> {
    v.get(k).map_or(Some(d), |v| plain(v).as_f64())
}

fn named(item: &str) -> bool {
    item.strip_prefix('#').is_some_and(|s| {
        !s.is_empty() && !s.contains(|c: char| c.is_whitespace() || matches!(c, ',' | '.'))
    })
}

fn plus(text: String, n: f64) -> String {
    if n == 0. {
        return text;
    }
    format!(
        "{text} {} {}",
        if n < 0. { "-" } else { "+" },
        js_text(n.abs())
    )
}

fn scale(text: String, n: f64) -> String {
    let n = tidy(n);
    if n == 1. {
        text
    } else {
        format!("{text} * {}", js_text(n))
    }
}

fn offset(name: &str, v: &V, direction: &V) -> Option<f64> {
    let read = |k: &str| field(plain(v), k).as_f64();
    let (l, r, t, b) = (read("left")?, read("right")?, read("top")?, read("bottom")?);
    let rtl = direction == "rtl";
    Some(match name {
        "left" => l,
        "right" => -r,
        "top" => t,
        "bottom" => -b,
        "start" | "end" if l != r && !rtl && direction != "ltr" => return None,
        "start" => {
            if rtl {
                r
            } else {
                l
            }
        }
        "end" => {
            if rtl {
                -l
            } else {
                -r
            }
        }
        "center-x" => (l - r) / 2.,
        "center-y" => (t - b) / 2.,
        "width" => -l - r,
        "height" => -t - b,
        _ => return None,
    })
}

struct Anchor {
    item: String,
    attribute: &'static str,
    offset: f64,
}

impl Anchor {
    fn read(v: &V, direction: &V) -> Option<Self> {
        let v = plain(v);
        let raw = v.as_str().or_else(|| field(v, "attribute").as_str())?;
        let raw = raw.strip_suffix("Anchor").unwrap_or(raw);
        let base = raw
            .strip_suffix("WithinMargins")
            .or_else(|| raw.strip_suffix("Margin"));
        let attribute = data()?["attributes"][base.unwrap_or(raw)].as_str()?;
        let own = field(v, "item");
        let owner = if own.is_string() { v } else { own };
        let item = if v.is_string() {
            "self"
        } else {
            field(owner, "item").as_str()?
        };
        if !matches!(item, "self" | "superview") && !named(item) {
            return None;
        }
        let offset = if base.is_some() {
            offset(attribute, &owner["margins"], direction)?
        } else if owner.get("guide").is_some() {
            offset(attribute, &owner["insets"], direction)?
        } else {
            0.
        };
        Some(Self {
            item: item.to_owned(),
            attribute,
            offset,
        })
    }

    fn operand(&self) -> String {
        let item = if self.item == "superview" {
            "parent"
        } else {
            &self.item
        };
        format!("{item}.{}", self.attribute)
    }
}

struct Equation {
    first: Anchor,
    second: Option<Anchor>,
    relation: &'static str,
    factor: f64,
    constant: f64,
    priority: f64,
}

impl Equation {
    fn read(value: &V, fact: &V, listed: bool) -> Option<Option<Self>> {
        let data = data()?;
        let mut v = json!({});
        for (k, n) in value.as_object()? {
            v[data["members"][k].as_str().unwrap_or(k)] = n.clone();
        }
        let anchor = |key: &str| {
            let given = format!("{key}Anchor");
            let fallback =
                json!({"item":v[format!("{key}Item")],"attribute":v[format!("{key}Attribute")]});
            Anchor::read(v.get(&given).unwrap_or(&fallback), &fact["direction"])
        };
        let first = anchor("first")?;
        let alone = v.get("secondAnchor").map_or_else(
            || {
                field(&v, "secondItem").is_null()
                    && (v.get("secondItem").is_some()
                        || field(&v, "secondAttribute") == "notAnAttribute")
            },
            |a| plain(a).is_null(),
        );
        let second = if alone { None } else { Some(anchor("second")?) };
        let parent = first.item == "superview" && second.as_ref().is_some_and(|s| s.item == "self");
        if listed && first.item != "self" && !parent {
            return Some(None);
        }
        if alone && !matches!(first.attribute, "width" | "height") {
            return None;
        }
        let relation = data["relations"][field(&v, "relation").as_str()?].as_str()?;
        let priority = match v.get("priority").map(plain) {
            None => 1000.,
            Some(V::String(s)) => data["priorities"][s].as_f64()?,
            Some(n) => n.as_f64()?,
        };
        if !(1.0..=1000.).contains(&priority) {
            return None;
        }
        let m = number(&v, "multiplier", 1.)?;
        let (factor, constant) = if field(&v, "spacing") == true {
            let other = second.as_ref()?;
            if first.attribute.contains("baseline") || other.attribute.contains("baseline") {
                return None;
            }
            let spacing = if fact["platform"] == "macOS" && other.item == "superview" {
                20.
            } else {
                8.
            };
            (1., m * spacing)
        } else {
            (m, number(&v, "constant", 0.)?)
        };
        Some(Some(Self {
            first,
            second,
            relation,
            factor,
            constant,
            priority,
        }))
    }

    fn render(self) -> Option<String> {
        let Self {
            first,
            second,
            relation,
            factor,
            constant,
            priority,
        } = self;
        let strength = if priority == 1000. {
            String::new()
        } else {
            format!(" @{}", js_text(priority))
        };
        let rest = constant - first.offset + factor * second.as_ref().map_or(0., |s| s.offset);
        if factor == 0. || second.is_none() {
            return (first.item == "self").then(|| {
                format!(
                    "{} {relation} {}{strength}",
                    first.attribute,
                    js_text(tidy(rest))
                )
            });
        }
        let other = second?;
        let (attribute, sign, rhs, by, extra) = if first.item == "self" {
            (first.attribute, relation, other.operand(), factor, rest)
        } else if other.item == "self" {
            let flipped = match relation {
                "<=" if factor > 0. => ">=",
                ">=" if factor > 0. => "<=",
                s => s,
            };
            (
                other.attribute,
                flipped,
                first.operand(),
                1. / factor,
                -rest / factor,
            )
        } else {
            return None;
        };
        Some(format!(
            "{attribute} {sign} {}{strength}",
            plus(scale(rhs, by), tidy(extra))
        ))
    }
}

fn rules(fact: &V, rule: &V) -> Option<Vec<String>> {
    let value = &fact["value"];
    if !value.is_object() && !value.is_array() {
        return None;
    }
    let part = rule["part"].as_str()?;
    let listed = matches!(part, "list" | "near" | "away" | "format");
    let mut direct;
    let parsed;
    let items = if part == "format" {
        parsed = visual::from_fact(value, fact["platform"].as_str()?)?;
        parsed.as_slice()
    } else if listed {
        if part != "list" {
            let edge = field(value, "edge").as_str()?;
            if !matches!(edge, "leading" | "trailing" | "top" | "bottom") {
                return None;
            }
            if (part == "near") != (edge == "bottom") {
                return Some(vec![]);
            }
        }
        let given = ["constraints", "trackingConstraints", "constraint"]
            .iter()
            .find_map(|k| value.get(k).filter(|v| !v.is_null()))
            .unwrap_or(value);
        list(plain(given))
    } else {
        direct = json!({"relation":part,"spacing":rule["spacing"]});
        direct.as_object_mut()?.extend(value.as_object()?.clone());
        std::slice::from_ref(&direct)
    };
    let mut output = vec![];
    for item in items {
        let item = if listed { plain(item) } else { item };
        if field(item, "isActive") == false {
            continue;
        }
        if let Some(eq) = Equation::read(item, fact, listed)? {
            output.push(eq.render()?);
        }
    }
    Some(output)
}

pub(crate) fn moves(fact: &V, rule: &V) -> bool {
    rules(fact, rule).is_none_or(|r| !r.is_empty())
}

pub(super) fn group(entries: &[F]) -> Option<Vec<V>> {
    let mut lines = vec![];
    for entry in entries {
        for line in rules(&entry.at("fact").to_json(), &entry.at("rule").to_json())? {
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
    }
    let mut out = vec![];
    if lines.is_empty() {
        return Some(out);
    }
    if let Some(owner) = entries.first()?.at("fact").string("owner")
        && let Some(usual) = data()?["hugging"][owner].as_object()
    {
        for (name, n) in usual {
            out.push(json!({"property":name,"value":{"kind":"number","value":n},"usual":true}));
        }
    }
    out.push(
        json!({"property":"edgeConstraint","value":keyword(format!("\"{}\"",lines.join(", ")))}),
    );
    Some(out)
}
