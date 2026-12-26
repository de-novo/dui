//! Direction, contextual overrides and winners. Return indices into the
//! host's writes so components keep the original source and identity.
use super::*;

fn opposite(property: &str) -> Option<String> {
    for (side, other) in [
        ("left", "right"),
        ("right", "left"),
        ("Left", "Right"),
        ("Right", "Left"),
    ] {
        if property.contains(side) {
            return Some(property.replacen(side, other, 1));
        }
    }
    if let Some(prefix) = property.strip_suffix("Start") {
        return Some(format!("{prefix}End"));
    }
    Some(format!("{}Start", property.strip_suffix("End")?))
}

pub(super) fn mirror(v: &F) -> Option<F> {
    let property = v.string("property")?;
    // React Native swaps left/right names unless swapSides is false.
    let logical = property.ends_with("Start") || property.ends_with("End");
    let changes = if v.string("mirrored") == Some("swapped") {
        logical != yes(v, "swapSides")
    } else {
        yes(v, "mirrored")
    };
    let rtl = v.string("direction") == Some("rtl");
    let name = if changes && rtl {
        text(&opposite(property)?)
    } else {
        text(property)
    };
    Some(F::object([
        ("changes", F::Bool(changes)),
        ("property", name),
    ]))
}

pub(super) fn context(v: &F) -> Option<F> {
    let c = v.at("condition");
    let refs = v.at("refs").items();
    let depends = || {
        format!(
            "Its meaning depends on {}",
            v.at("inputs")
                .items()
                .iter()
                .filter_map(F::text)
                .collect::<Vec<_>>()
                .join(" and ")
        )
    };
    let reason = || {
        F::object([(
            "reason",
            c.field("reason")
                .cloned()
                .unwrap_or_else(|| text(&depends())),
        )])
    };
    if c.string("scope") == Some("parent") {
        return Some(reason());
    }
    let known = |f: &F| yes(f, "known");
    match c.string("when") {
        Some("missing") => return (!refs.iter().any(known)).then(reason),
        Some("present") => return refs.iter().any(|r| !yes(r, "isNull")).then(reason),
        _ => {}
    }
    if !refs.iter().all(known) {
        return Some(F::object([(
            "reason",
            text(&format!("{}, which is unresolved", depends())),
        )]));
    }
    let when = c.at("when");
    let holds = refs.iter().any(|r| {
        let Some(value) = r.field("value") else {
            return false;
        };
        if let Some(any) = when.field("any") {
            return any.items().contains(value);
        }
        number(value)
            .zip(number(when.at("atLeast")))
            .is_some_and(|(x, limit)| x >= limit)
    });
    if !holds {
        return None;
    }
    Some(if c.has("as") {
        F::object([("substitute", F::Bool(true))])
    } else {
        reason()
    })
}

fn precedence(w: &F) -> f64 {
    if yes(w, "default") {
        f64::NEG_INFINITY
    } else {
        number(w.at("precedence")).unwrap_or(0.)
    }
}

// Inventory exposes every possible side in first-seen order. A declaration
// instead takes the order of its winning assignments. Equal ranks must
// carry the same host value, even when a later write supersedes both.
pub(super) fn select(input: &F, inventory: bool) -> Option<F> {
    let writes = input.items();
    let mut selected: Vec<(String, usize)> = Vec::new();
    let mut ties = Vec::new();
    for (index, w) in writes.iter().enumerate() {
        let property = w.string("property")?;
        let mut names = vec![property.to_owned()];
        if inventory && yes(w, "both") {
            names.push(opposite(property)?)
        }
        for name in names {
            if let Some(pos) = selected.iter().position(|(p, _)| p == &name) {
                let old = selected[pos].1;
                let before = precedence(&writes[old]);
                let next = precedence(w);
                if before == next && !inventory {
                    ties.push(F::List(vec![position(old)?, position(index)?]));
                }
                if before >= next {
                    continue;
                }
                if inventory {
                    selected[pos].1 = index;
                    continue;
                }
                selected.remove(pos);
            }
            selected.push((name, index));
        }
    }
    let kept = selected
        .into_iter()
        .map(|(name, index)| {
            Some(F::object([
                ("property", F::Text(name)),
                ("index", position(index)?),
            ]))
        })
        .collect::<Option<_>>()?;
    Some(F::object([
        ("kept", F::List(kept)),
        ("ties", F::List(ties)),
    ]))
}
