//! A missing write, an omitted SDK argument and an ineffective constant
//! have distinct outcomes. Only selected host arguments are converted.
use super::*;
fn status(name: &str) -> Option<F> {
    Some(F::object([("status", text(name))]))
}
fn contains(allowed: &F, value: Option<&F>) -> bool {
    value.is_some_and(|x| allowed.items().contains(x))
}
pub(super) fn choose(v: &F) -> Option<F> {
    let rule = v.at("by");
    let cases = rule.at("cases");
    let value = if flag(v, "missing") {
        rule.string("missing")?
    } else {
        v.string("key")?
    };
    let key = if cases.has(value) { value } else { "other" };
    if cases.field(key)? == &F::Null {
        return status("inert");
    }
    let gap = v.at("gap");
    let component = gap.string("reason") == Some("component")
        && gap.at("needs") == v.at("target")
        && v.string("exact") == Some(key)
        && flag(v, "plain");
    Some(F::object([
        ("key", text(key)),
        ("component", F::Bool(component)),
    ]))
}
pub(super) fn optional(v: &F) -> Option<F> {
    if flag(v, "null") {
        return Some(text("drop"));
    }
    if flag(v, "undefined") {
        return Some(text("invalid"));
    }
    (flag(v, "valid") && v.at("args").items().iter().all(|x| x == &F::Bool(true)))
        .then(|| text("drop"))
}
pub(super) fn arguments(v: &F) -> Option<F> {
    let rule = v.at("rule");
    let writes = rule.at("writes").items();
    if !rule.has("accepts")
        && !rule.has("required")
        && writes.iter().all(|w| !w.has("field") && !w.has("fields"))
        && (!writes.is_empty() || matches!(rule.at("noEffect"), F::Null | F::List(_)))
    {
        return status("whole");
    }
    if flag(v, "unit") || flag(rule, "emptyIsAbsent") && flag(v, "undefined") {
        return None;
    }
    let bare = flag(v, "absent") && writes.iter().any(|w| flag(w, "always") || flag(w, "bare"));
    if !flag(v, "valid") && !bare {
        return None;
    }
    let mut args = v.at("args").clone();
    if rule
        .at("required")
        .items()
        .iter()
        .any(|keys| !names(keys).any(|key| args.has(key)))
    {
        return None;
    }
    for (key, allowed) in rule.at("accepts").pairs() {
        if args.has(key) && !contains(allowed, args.at(key).field("value")) {
            return None;
        }
    }
    let mut changed = F::object([]);
    for sub in rule.at("substitute").items() {
        let when = sub.at("when");
        let field = sub.string("field")?;
        if contains(sub.at("values"), args.at(field).field("value"))
            && let Some(limit) = args.at(when.string("field")?).at("value").number()
            && limit >= when.at("atLeast").number()?
        {
            let choice = F::object([("value", sub.at("as").clone())]);
            args.put(field, choice.clone());
            changed.put(field, choice);
        }
    }
    Some(F::object([("changed", changed)]))
}
fn applies(when: &F, v: &F) -> bool {
    if when == &F::Null {
        return true;
    }
    if when.has("owner") && !contains(when.at("owner"), v.field("owner")) {
        return false;
    }
    let Some(set) = v
        .at("args")
        .at(when.string("field").unwrap_or("undefined"))
        .field("value")
    else {
        return false;
    };
    if let F::List(items) = set {
        items
            .iter()
            .any(|item| contains(when.at("any"), Some(item)))
    } else {
        contains(when.at("any"), Some(set))
    }
}
pub(super) fn argument(v: &F) -> Option<F> {
    let w = v.at("write");
    let args = v.at("args");
    if !applies(w.at("when"), v) {
        return status("omit");
    }
    if let Some(fields) = w.field("fields") {
        let mut roles = F::object([]);
        let mut incomplete = false;
        for (role, name) in fields.pairs() {
            if let Some(arg) = args.field(name.text()?)
                && arg.field("value") != Some(&F::Null)
            {
                roles.put(role, name.clone());
            } else if !w.at("defaults").has(role) {
                incomplete = true;
            }
        }
        if roles.pairs().is_empty() && !flag(w, "bare") {
            return status("omit");
        }
        if incomplete {
            return None;
        }
        return Some(F::object([("roles", roles)]));
    }
    let key = w.string("field").unwrap_or("");
    if !flag(w, "always") && !args.has(key) {
        return status("omit");
    }
    if flag(v, "mirrored") && v.has("direction") {
        if !matches!(v.string("direction"), Some("ltr" | "rtl")) {
            return None;
        }
    } else if flag(v, "mirrored") && w.has("equalInput") {
        if !flag(v, "equalInput") {
            return None;
        }
    } else if w.has("equal") {
        if !flag(v, "equal") {
            return None;
        }
    } else if flag(v, "mirrored") {
        return None;
    }
    Some(F::object([
        ("field", text(key)),
        ("always", F::Bool(flag(w, "always"))),
    ]))
}
pub(super) fn decision(v: &F) -> Option<F> {
    let w = v.at("write");
    if contains(w.at("skip"), v.field("value")) {
        return status("inert");
    }
    if v.field("value") == Some(&F::Null) && !flag(v, "reads") && !w.at("values").has("null") {
        if flag(w, "unset") {
            return status("omit");
        }
        return Some(F::object([("missing", w.field("automatic")?.clone())]));
    }
    for (k, allowed) in w.at("needs").pairs() {
        let value = given(v.at("args").at(k), "value")?;
        if allowed != &F::Bool(true) && !contains(allowed, Some(value)) {
            return None;
        }
    }
    if w.string("kind") == Some(crate::foundation::owner::SELECTOR.name) {
        use crate::foundation::owner;
        let class = v.string("owner");
        if owner::meaning(w.field("owners"), class).is_none() {
            return Some(F::object([
                ("effective", F::Bool(true)),
                ("missing", text(owner::MISSING)),
            ]));
        }
        // The host forwards only this observation, never the argument object.
        return Some(F::object([
            ("status", text("convert")),
            ("observation", F::object([("owner", text(class?))])),
        ]));
    }
    status("convert")
}
pub(super) fn inert(v: &F) -> Option<F> {
    let rule = v.at("noEffect");
    let hit = |k: &str, values: &F| contains(values, v.at("args").at(k).field("value"));
    Some(F::Bool(if matches!(rule, F::List(_)) {
        hit("", rule)
    } else {
        rule.pairs().iter().any(|(k, values)| hit(k, values))
    }))
}

// The host reports the outcome of just this conversion. The next write
// may need a sibling lookup and must not run after an invalid result.
pub(super) fn converted(v: &F) -> Option<F> {
    if flag(v, "inert") {
        return status("inert");
    }
    if !flag(v, "converted") {
        if let Some(reason) = v.string("unresolved").filter(|s| !s.is_empty()) {
            return Some(F::object([("missing", text(reason))]));
        }
        return if flag(v, "partial") && !flag(v, "listed") {
            status("omit")
        } else {
            None
        };
    }
    let mut out = F::object([(
        "precedence",
        given(v, "precedence")
            .cloned()
            .unwrap_or_else(|| F::numeric(0.)),
    )]);
    if flag(v, "default") {
        out.put("default", F::Bool(true));
    }
    if let Some(keyword @ ("start" | "end")) = v.string("keyword") {
        match v.string("direction")? {
            "ltr" => {}
            "rtl" => out.put(
                "keyword",
                text(if keyword == "start" { "end" } else { "start" }),
            ),
            _ => return None,
        }
    }
    Some(out)
}

// A conversion can fail before later SDK reads. Fold its completed steps
// only after the last read, keeping source handles and equality on the host.
pub(super) fn compound(v: &F) -> Option<F> {
    use crate::inputs::declarations::Action::Winners;
    let mut writes = Vec::new();
    let mut missing = Vec::new();
    let mut effective = flag(v, "empty");
    let mut idle = false;
    for step in v.at("steps").items() {
        effective |= flag(step, "effective");
        if let Some(reason) = step.field("missing") {
            missing.push(F::object([
                ("property", step.field("property")?.clone()),
                ("reason", reason.clone()),
            ]));
        } else if step.string("status") == Some("inert") {
            idle = true
        } else if !step.has("status") {
            writes.push(step.clone())
        }
    }
    if writes.is_empty() && effective && !idle && missing.is_empty() && inert(v)? != F::Bool(true) {
        return None;
    }
    let mut out = Winners.read(&F::List(writes))?;
    out.put("missing", F::List(missing));
    Some(out)
}
