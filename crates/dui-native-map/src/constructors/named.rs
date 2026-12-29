//! Follow SDK family and alias declarations before choosing a constant,
//! a measured color, a whole palette or a constructor. Leave argument
//! objects on the host and validate them in their original read order.
use super::*;
use crate::recipes::{Answer, Recipe};
use std::collections::BTreeMap;

fn index() -> Option<&'static BTreeMap<String, F>> {
    static VALUES: LazyLock<Option<BTreeMap<String, F>>> = LazyLock::new(|| {
        let mut out = BTreeMap::new();
        for pair in tables::entries()?.items() {
            let [name, value] = pair.items() else {
                return None;
            };
            if out.insert(name.text()?.to_owned(), value.clone()).is_some() {
                return None;
            }
        }
        Some(out)
    });
    VALUES.as_ref()
}

fn error(message: &str) -> F {
    F::object([("reason", text(message))])
}

fn color(entry: &F, environment: &F) -> Result<F, String> {
    let mut input = entry.clone();
    input.put("environment", environment.clone());
    match Recipe::Variant.read(&input) {
        Some(Answer::Typed { value, .. }) => Ok(value),
        Some(Answer::Problem { reason }) => Err(reason),
        Some(Answer::Gradient { .. } | Answer::Named { .. } | Answer::Selected { .. }) | None => {
            Err("Unresolved color variant".into())
        }
    }
}
fn palette(items: &[F], env: &F) -> F {
    match items
        .iter()
        .map(|item| color(item, env))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(values) => F::object([("colors", F::List(values))]),
        Err(reason) => error(&reason),
    }
}
fn named(entry: &F, api: &str, depth: usize, v: &F) -> F {
    if entry.has("variants") {
        return match color(entry, v.at("environment")) {
            Ok(value) => F::object([
                ("type", text("color")),
                ("value", value),
                ("depth", num(depth as f64)),
            ]),
            Err(reason) => error(&reason),
        };
    }
    if let Some(list) = entry.field("list") {
        return palette(list.items(), v.at("environment"));
    }
    if !entry.has("make") {
        let mut out = F::object([("depth", num(depth as f64))]);
        for k in ["unit", "type"] {
            out.assign(k, entry.field(k))
        }
        out.assign("value", entry.field("constant"));
        return out;
    }
    let F::List(args) = v.at("arguments") else {
        return error(&format!("Unreadable arguments of {api}"));
    };
    let mut out = F::object([
        ("entry", entry.clone()),
        ("api", text(api)),
        ("depth", num(depth as f64)),
    ]);
    // A failing earlier argument wins over a later malformed argument.
    for (i, keys) in args.iter().enumerate() {
        if !keys.items().contains(&text("value"))
            || keys
                .items()
                .iter()
                .any(|k| !matches!(k.text(), Some("value" | "unit")))
        {
            out.put("invalid", num(i as f64));
            break;
        }
    }
    out
}
pub(super) fn resolve(v: &F) -> Option<F> {
    let db = inputs::INPUTS.as_ref().ok()?;
    let values = index()?;
    let platform = v.string("platform")?;
    let mut api = v.string("api")?;
    for depth in 0..=values.len() {
        let key = format!("{platform}/{api}");
        let Some(entry) = db.candidates(&key).iter().find_map(|name| values.get(name)) else {
            return Some(error(&format!("Unknown SDK value {api}")));
        };
        if let Some(next) = entry.string("same") {
            api = next;
            continue;
        }
        return Some(named(entry, api, depth, v));
    }
    Some(error("Unreadable SDK value"))
}
