//! Plan a calendar after the host checks edits and formats each text.
//! The host keeps dates, localized strings, callbacks and field controls.
use super::*;

fn header(v: &F, rule: &F) -> Option<F> {
    let mut out = F::object([("slots", F::object([])), ("numbers", F::object([]))]);
    let mut numbers = F::object([]);
    out.assign("kind", rule.field("kind"));
    if let Some(suffix) = rule.string("variant") {
        let variant = v
            .string("variant")
            .filter(|s| !s.is_empty())
            .map(|s| format!("{s}-{suffix}"))
            .unwrap_or_else(|| suffix.to_owned());
        out.put("variant", text(&variant))
    }
    for (name, length) in v.at("lengths").pairs() {
        let field = rule.at("texts").at(name);
        if field.has("unset") && !yes(v, "range") {
            numbers.put(&format!("{name}-unset"), num(1.))
        }
        if yes(field, "isSelected") && !yes(v, "entered") {
            let range = F::List(vec![num(0.), num(length.number()?)]);
            out.put(
                "selected",
                F::object([("ranges", slot(range)), ("while", text("always"))]),
            );
            numbers.put("selecting", num(1.))
        }
    }
    out.put("numbers", numbers);
    Some(out)
}

fn grid(v: &F, rule: &F) -> F {
    let shown = yes(v, "shown");
    let grid = yes(rule, "grid");
    let following = rule.at("following").items().contains(v.at("variant"));
    let named = yes(v, "weekStart") || (rule.has("weekdays") && yes(v, "localized"));
    F::object([
        ("days", F::Bool(grid && shown)),
        ("next", F::Bool(following && shown)),
        ("closed", F::Bool(grid && shown && yes(v, "allowed"))),
        ("names", F::Bool(grid && named)),
        ("around", F::Bool(rule.has("weeks") && shown)),
        (
            "whole",
            F::Bool(yes(rule, "wholeWeeks") && yes(v, "week") && shown),
        ),
        ("decorate", F::Bool(grid && shown && yes(v, "decorations"))),
    ])
}

pub(super) fn plan(v: &F) -> Option<F> {
    let rule = v.field("rule")?;
    let mut parts = Vec::new();
    let mut marks = F::object([]);
    if rule.has("years") {
        parts.push(text("years"))
    }
    if rule.has("clock") && yes(v, "hour") {
        parts.push(text("clock"));
        if let Some(s) = v.field("separator").filter(|s| s.text() != Some(":")) {
            marks.put("separator", slot(s.clone()));
            if s.text() == Some("h") {
                marks.put("wide-separator", num(1.))
            }
        }
        if yes(v, "periodFirst") {
            marks.put("period-first", num(1.))
        }
    }
    if rule.at("wheels").has("columns") {
        parts.push(text("dateWheels"))
    } else if rule.has("wheels") && !rule.has("timer") {
        parts.push(text("wheels"));
        if rule.has("order") && yes(v, "localized") {
            parts.push(text("order"))
        }
    }
    if rule.has("numbers") {
        parts.push(text("numbers"))
    }
    if rule.has("timer") && yes(v, "seconds") {
        parts.push(text(if rule.has("wheels") {
            "timerWheels"
        } else {
            "timer"
        }))
    }
    let empty = rule.string("entered") == Some("time") && yes(v, "empty");
    let mut out = F::object([
        ("header", header(v, rule)?),
        ("grid", grid(v, rule)),
        ("parts", F::List(parts)),
        ("marks", marks),
        ("empty", F::Bool(empty)),
    ]);
    if yes(v, "entered")
        && let Some(state) = rule.field("fails")
    {
        out.put("states", slot(state.clone()))
    }
    Some(out)
}
