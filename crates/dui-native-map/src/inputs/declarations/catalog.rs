//! Resolve the defining input first. Expand every conditional branch for
//! inventory, but only the selected branch for a concrete declaration.
use super::*;
use crate::{
    foundation::{convert::constant, register::Converted, rules::Rule},
    inputs::INPUTS,
};

pub(super) fn lookup(input: &str) -> Option<&'static Rule> {
    let db = INPUTS.as_ref().ok()?;
    db.registry
        .rule(input)
        .or_else(|| db.registry.rule(&db.lookup(input).2))
}
pub(super) fn gap(input: &str) -> Option<F> {
    let db = INPUTS.as_ref().ok()?;
    let reference = db.family(input);
    let reason = if let Some(reason) = db.registry.unconverted(&reference) {
        format!("Not converted: {reason}")
    } else if let Some(fact) = db.gaps.get(&reference) {
        let reason = db.registry.reason(fact.string("reason")?)?;
        let needs = fact
            .string("needs")
            .filter(|s| !s.is_empty())
            .map(|s| format!(" ({s})"))
            .unwrap_or_default();
        format!("Not converted: {reason}{needs}")
    } else if db.calls.contains_key(input) || db.values.contains_key(input) {
        "A named value sets nothing by itself; another input reads it".into()
    } else {
        "Unmapped native style input".into()
    };
    Some(text(&reason))
}
fn overlay(base: &F, case: &F) -> F {
    let mut write = base.clone();
    for (key, value) in case.pairs() {
        write.put(key, value.clone())
    }
    write.assign("by", None);
    write
}
pub(super) fn selected(rule: &Rule, v: &F) -> Option<F> {
    if yes(v, "list") {
        return rule.rest.get("list").cloned();
    }
    let n = number(v.at("index"))?;
    if n < 0. || n.fract() != 0. {
        return None;
    }
    let i = n as usize;
    let write = rule.writes.as_ref()?.get(i)?;
    if !write.has("by") {
        return Some(write.clone());
    }
    let case = write.at("by").at("cases").field(v.string("choice")?)?;
    case.is_object().then(|| overlay(write, case))
}
fn forms(rule: &Rule) -> Vec<F> {
    let mut all = Vec::new();
    if let Some(writes) = &rule.writes {
        for w in writes {
            if let Some(by) = w.field("by") {
                for (_, case) in by.at("cases").pairs().iter().filter(|(_, c)| c.is_object()) {
                    all.push(overlay(w, case))
                }
            } else {
                all.push(w.clone())
            }
        }
    } else {
        let mut w = F::object([]);
        if let Some(p) = &rule.property {
            w.put("property", text(p))
        }
        if let Some(n) = rule.precedence {
            w.put("precedence", F::numeric(n))
        }
        w.assign("mirrored", rule.rest.get("mirrored"));
        w.assign("default", rule.rest.get("default"));
        w.assign("constant", rule.constant.as_ref());
        all.push(w)
    }
    all.extend(rule.rest.get("list").cloned());
    all
}
pub(super) fn properties(input: &str) -> Option<F> {
    let Some(rule) = lookup(input) else {
        let db = INPUTS.as_ref().ok()?;
        return Some(F::List(
            db.registry
                .affected(&db.family(input))
                .iter()
                .map(|p| F::object([("property", text(p)), ("gap", F::Bool(true))]))
                .collect(),
        ));
    };
    let mut forms = forms(rule);
    for w in &mut forms {
        if yes(w, "mirrored") || w.string("mirrored").is_some() {
            w.put("both", F::Bool(true))
        }
    }
    let all = F::List(forms);
    let selected = winners::select(&all, true)?;
    let mut rows = vec![];
    for kept in selected.at("kept").items() {
        let write = all.items().get(kept.at("index").number()? as usize)?;
        let mut row = F::object([
            ("property", kept.at("property").clone()),
            (
                "precedence",
                write
                    .field("precedence")
                    .cloned()
                    .unwrap_or_else(|| F::numeric(0.)),
            ),
        ]);
        row.assign("default", write.field("default"));
        if (!write.has("kind") || write.string("kind") == Some("constant"))
            && let Some(meaning) = write.field("constant")
        {
            let Converted::Value(value) = constant(meaning) else {
                return None;
            };
            // Preserve the model's field order, just like a concrete write.
            row.put(
                "constant",
                serde_json::from_slice(&serde_json::to_vec(&value).ok()?).ok()?,
            );
        }
        rows.push(row);
    }
    Some(F::List(rows))
}
