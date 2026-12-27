//! Source order applies to assignments, while unordered attributes use
//! only SDK precedence. Every result refers to the original declaration.
use super::*;
const OUTRANKED: &str = "An attribute that takes precedence for this property is unresolved";
const TIE: &str = "Unordered attributes set this property and the SDK documents no precedence";
const REPEATED: &str = "Repeated modifiers compose and are not combined";
fn at(item: &F) -> F {
    F::object([("at", item.at("at").clone())])
}
fn gap(item: &F, reason: &str) -> F {
    F::object([("at", item.at("at").clone()), ("reason", text(reason))])
}
fn index(item: &F) -> f64 {
    item.at("index").number().unwrap_or(f64::NAN)
}
pub(super) fn inherit(v: &F) -> Option<F> {
    let inputs = v.at("inputs").items();
    let (i, source) = v
        .at("sources")
        .items()
        .iter()
        .enumerate()
        .rev()
        .find(|(_, s)| inputs.contains(s.at("input")))?;
    let k = if flag(source, "member") {
        "member"
    } else {
        "field"
    };
    Some(F::object([("at", pos(i)?), ("key", v.at(k).clone())]))
}
pub(super) fn assignments(v: &F) -> Option<F> {
    let items = v.at("items").items();
    // Only an accepted assignment can displace a previous one. Its source
    // index may differ from the result position after grouping or omission.
    let mut latest = std::collections::BTreeMap::new();
    for (i, fact) in v.at("facts").items().iter().enumerate() {
        let Some(input) = fact.text() else { continue };
        let Some(rule) = crate::inputs::declarations::defining_rule(input) else {
            continue;
        };
        if rule.rest.get("assigns") != Some(&F::Bool(true)) {
            continue;
        }
        let place = f64::from(u32::try_from(i).ok()?);
        if !items
            .iter()
            .any(|x| index(x) == place && flag(x, "unresolved"))
        {
            latest.insert(input, place);
        }
    }
    let mut kept = vec![];
    for item in items {
        let lost = item.has("property")
            && item
                .string("input")
                .and_then(|k| latest.get(k))
                .is_some_and(|place| *place > index(item));
        if !lost {
            kept.push(at(item));
        }
    }
    Some(F::List(kept))
}
pub(super) fn overrides(v: &F) -> Option<F> {
    let mut output: Vec<_> = v.at("items").items().iter().collect();
    let mut moved = vec![];
    for item in v.at("items").items() {
        let Some(overrides) = declared(item, "overrides") else {
            continue;
        };
        output.retain(|other| {
            if !other.has("property")
                || item.at("input") == other.at("input")
                || !overrides.items().contains(other.at("property"))
            {
                return true;
            }
            if !item.has("property") {
                moved.push(gap(other, OUTRANKED));
            } else if !flag(v, "unordered") && index(other) > index(item) {
                moved.push(gap(
                    other,
                    &format!(
                        "Changes a value that {} overrides; the model cannot combine them",
                        item.string("input").unwrap_or_default()
                    ),
                ));
            }
            false
        });
    }
    Some(F::List(output.into_iter().map(at).chain(moved).collect()))
}
fn rank(item: &F) -> f64 {
    if flag(item, "low") {
        f64::NEG_INFINITY
    } else if flag(item, "high") {
        f64::INFINITY
    } else {
        item.at("rank").number().unwrap_or(0.)
    }
}
pub(super) fn precedence(v: &F) -> Option<F> {
    let mut props = vec![];
    let mut unresolved = vec![];
    let mut blocked = vec![];
    for item in v.items() {
        if let Some(k) = item.string("property") {
            if !props.contains(&k) {
                props.push(k);
            }
        } else {
            unresolved.push(at(item));
            blocked.extend(item.at("blocked").items());
        }
    }
    let mut out = vec![];
    for k in props {
        let mut rows: Vec<_> = v
            .items()
            .iter()
            .filter(|x| x.string("property") == Some(k))
            .collect();
        rows.sort_by(|a, b| rank(a).total_cmp(&rank(b)));
        let top = rank(rows.last()?);
        let winners = rows.split_off(rows.partition_point(|x| rank(x) < top));
        if winners.iter().all(|x| flag(x, "placeholder")) {
            out.extend(winners.into_iter().map(at));
            continue;
        }
        let first = winners.first()?;
        let tie = winners.iter().any(|x| x.at("input") != first.at("input"))
            && winners.iter().any(|x| x.at("value") != first.at("value"));
        let outranked = blocked.iter().any(|x| {
            x.string("property") == Some(k)
                && rank(x) >= top
                && winners
                    .iter()
                    .any(|y| x.field("constant") != y.field("value"))
        });
        if tie || outranked {
            unresolved.extend(
                winners
                    .into_iter()
                    .map(|x| gap(x, if tie { TIE } else { OUTRANKED })),
            );
        } else {
            out.extend(rows.into_iter().map(at));
            for (i, row) in winners.iter().enumerate() {
                if !winners[..i]
                    .iter()
                    .any(|a| a.at("value") == row.at("value"))
                {
                    out.push(at(row));
                }
            }
        }
    }
    out.extend(unresolved);
    Some(F::List(out))
}
fn repeated(items: &[F], item: &F, k: &str) -> bool {
    items.iter().any(|other| {
        if declared(other, "modifier").is_none() || index(other) == index(item) {
            return false;
        }
        if let Some(p) = other.string("property") {
            p == k && (!flag(item, "keyword") || item.at("value") != other.at("value"))
        } else {
            other
                .at("blocked")
                .items()
                .iter()
                .any(|w| w.string("property") == Some(k))
        }
    })
}
pub(super) fn ordered(v: &F) -> Option<F> {
    let mut latest = F::object([]);
    let mut defaults = vec![];
    let mut out = vec![];
    for x in v.items() {
        if let Some(k) = x.string("property") {
            if declared(x, "modifier").is_some() && repeated(v.items(), x, k) {
                out.push(gap(x, REPEATED));
                continue;
            }
            latest.put(k, x.at("value").clone());
            if flag(x, "fallback") {
                if !defaults
                    .iter()
                    .any(|a: &&F| a.string("property") == Some(k) && a.at("value") == x.at("value"))
                {
                    defaults.push(x);
                }
            } else {
                out.push(at(x));
            }
            continue;
        }
        out.push(at(x));
        if !x.has("input")
            || declared(x, "modifier").is_some()
            || v.items()
                .iter()
                .any(|r| index(r) == index(x) && flag(r, "placeholder"))
        {
            continue;
        }
        for w in x.at("blocked").items() {
            let k = w.string("property")?;
            if latest.has(k) && w.field("constant") != latest.field(k) {
                let mut stale = at(x);
                stale.put("stale", text(k));
                out.push(stale);
                latest.put(k, x.at("replacement").clone());
            }
        }
    }
    Some(F::List(defaults.into_iter().map(at).chain(out).collect()))
}
