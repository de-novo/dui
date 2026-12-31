//! Resolve sources before evaluating the applicable conditions and groups.
//! Every surviving write retains the index of its originating declaration.
use super::*;
fn sources(facts: Js, join: Js, others: Js) -> Outcome {
    let mut locations = std::collections::BTreeMap::new();
    let facts = mapped(facts, |_, fact| {
        let input = input(fact);
        let rule = rule(input)?;
        let v = fact.field("value");
        let row = object([
            ("input", input),
            ("absent", boolean(v == NONE)),
            ("problem", boolean(fact.yes("problem"))),
        ]);
        if rule.yes("context")
            && (absent(v)
                || matches!(
                    string_value(type_of(v)).as_str(),
                    "number" | "string" | "boolean"
                ))
        {
            set(row, text("value"), v)
        }
        if rule.yes("part") && !truth(join) {
            let from = fact.field("from");
            let loc = from.field("location");
            let source = list(&[
                from.field("syntax"),
                from.field("text"),
                loc.field("file"),
                loc.field("line"),
                loc.field("column"),
                loc.field("start"),
                loc.field("end"),
            ]);
            let key = string_value(builtins::serialize(source)?);
            let index = locations.len();
            let n = locations.entry(key).or_insert(index);
            set(row, text("source"), numeric(*n as f64))
        }
        Ok(row)
    })?;
    let others = mapped(others, |_, f| {
        Ok(object([
            ("input", input(f)),
            ("absent", boolean(f.field("value") == NONE)),
        ]))
    })?;
    declare(
        "sources",
        object([
            ("facts", facts),
            ("join", boolean(truth(join))),
            ("others", others),
        ]),
        false,
    )
}
pub(super) fn sibling(data: Js, input: Js, options: Js) -> Js {
    let names = flat_one(list(&[input]));
    let plan = data.field("plan");
    for (key, source) in [("own", "facts"), ("inherited", "others")] {
        if key == "inherited" && options.yes("own") {
            break;
        }
        for row in entries(plan.field(key)) {
            if includes(names, at(row, 0)) {
                return get(data.field(source), at(row, 1));
            }
        }
    }
    NONE
}
fn context(rule: Js, conditions: Js, facts: Js) -> Outcome {
    for row in entries(fallback(conditions, array)) {
        let condition = get(rule.field("context"), row.field("index"));
        let inputs = flat_one(list(&[condition.field("input")]));
        let refs = mapped(row.field("refs"), |_, i| {
            let other = get(facts, i);
            let value = other.field("value");
            let known = entries(convert::one(other, NONE)?).all(|r| !r.yes("unresolvedStyle"));
            Ok(object([
                ("known", boolean(known)),
                ("isNull", boolean(null(value))),
                (
                    "value",
                    if null(value) || is_object(value) {
                        NONE
                    } else {
                        value
                    },
                ),
            ]))
        })?;
        let result = declare(
            "context",
            object([("condition", condition), ("inputs", inputs), ("refs", refs)]),
            false,
        )?;
        if truth(result) {
            return Ok(if result.yes("substitute") {
                object([("as", condition.field("as"))])
            } else {
                result
            });
        }
    }
    Ok(NONE)
}
fn observe(item: Js) -> Outcome {
    let rule = item.field("rule");
    let fact = item.field("fact");
    let v = fact.field("value");
    let kind = item.field("observe");
    let part = rule.field("part");
    let structured = equal(kind, text("record"))
        || !truth(kind) && (equal(part, text("color")) || equal(part, text("offset")));
    let out = if truth(kind) {
        object([("input", rule.field("input"))])
    } else {
        object([("part", part)])
    };
    if structured || is_number(v) {
        set(out, text("value"), v)
    }
    if fact.field("unit") != NONE {
        set(out, text("unit"), fact.field("unit"))
    }
    if equal(kind, text("named")) {
        set(out, text("key"), builtins::written(v)?)
    }
    if truth(kind) && null(v) {
        set(out, text("isNull"), boolean(true))
    }
    Ok(out)
}
fn join_source(join: Js, items: Js) -> Outcome {
    if !truth(join) {
        return Ok(NONE);
    }
    single(
        join,
        mapped(items, |_, v| Ok(v.field("fact").field("from")))?,
    )
}
fn grouped(items: Js, kind: Js, join: Js) -> Outcome {
    let first = at(items, 0);
    let input = first.field("rule").field("input");
    let key = if first.yes("observe") {
        "facts"
    } else {
        "entries"
    };
    let parts = mapped(items, |_, v| observe(v))?;
    let plan = declare(
        "group",
        object([("input", input), ("kind", kind), (key, parts)]),
        string_value(kind).ends_with("Shadow"),
    )?;
    if !truth(plan) {
        return Ok(NONE);
    }
    let from = if truth(join) {
        join_source(join, items)?
    } else {
        get(items, plan.field("source")).field("fact").field("from")
    };
    if !truth(from) || !plan.yes("style") {
        return Ok(NONE);
    }
    let style = plan.field("style");
    set(style, text("from"), from);
    Ok(object([("style", style), ("precedence", numeric(0.))]))
}
fn native(items: Js, combine: Js, join: Js, last: Js) -> Outcome {
    let from = fallback(join_source(join, items)?, || {
        last.field("fact").field("from")
    });
    let styles = single(combine, items)?;
    if absent(styles) {
        return Ok(NONE);
    }
    mapped(styles, |_, style| {
        let usual = style.yes("usual");
        builtins::remove(style, text("usual"))?;
        set(style, text("from"), from);
        let row = object([
            ("style", style),
            (
                "precedence",
                numeric(if usual { f64::NEG_INFINITY } else { 0. }),
            ),
        ]);
        if usual {
            set(row, text("default"), boolean(true))
        }
        Ok(row)
    })
}
fn reason(kind: Js) -> Outcome {
    Ok(match string_value(kind).as_str() {
        "androidShadow" => text("Incomplete, ambiguous or invalid native text shadow"),
        "viewTransform" => {
            text("Native transform parts are invalid or compose in an undocumented order")
        }
        _ => {
            let names = builtins::lasting("declaration groups", || {
                builtins::wire(object([("kind", text("$declarationGroups"))]))
            })?;
            entries(names)
                .find(|&pair| equal(at(pair, 0), kind))
                .map_or(NONE, |row| at(row, 1))
        }
    })
}
fn unresolved_row(fact: Js, reason: Js) -> Js {
    list(&[object([(
        "unresolvedStyle",
        write(fact.field("from"), "reason", reason),
    )])])
}
/// The groups of the readers and of the drawings, each with the reason for no result.
fn style_groups() -> Outcome {
    let out = readers::elements::input_groups()?;
    // Use the same projections for a resolved drawable and its separate fields.
    let background = text("Android/R.attr.background");
    let writes = entries(registry()?)
        .find(|rule| equal(rule.field("input"), background))
        .unwrap_or(NONE)
        .field("writes");
    readers::elements::add_group(
        out,
        "androidDrawable",
        builtins::bound("readers.androidDrawable", &[writes]),
        "The drawable needs its owning shape, resolved fields and compatible geometry",
    );
    readers::elements::add_group(
        out,
        "layerTransform",
        builtins::bound("readers.layerTransform", &[]),
        "Native transform parts are invalid or compose in an undocumented order",
    );
    readers::elements::add_group(
        out,
        "siblingEdges",
        builtins::bound("geometry.siblingEdges", &[]),
        "The other child of the layout, or a margin, is not known",
    );
    for group in dui_native_map::drawing::groups::GROUPS {
        let combine = builtins::bound("readers.drawingGroup", &[text(group.name)]);
        readers::elements::add_group(out, group.name, combine, group.unresolved)
    }
    Ok(out)
}
fn combine(items: Js, results: Js, join: Js) -> Outcome {
    let kind = at(items, 0).field("rule").field("kind");
    let last = at(items, length(items) - 1);
    let native_groups = builtins::lasting("style groups", style_groups)?;
    let (result, reason) = if own(native_groups, kind) {
        let group = get(native_groups, kind);
        (native(items, at(group, 0), join, last)?, at(group, 1))
    } else {
        (grouped(items, kind, join)?, reason(kind)?)
    };
    if truth(result) {
        let rows = mapped(flat_one(list(&[result])), |_, v| {
            Ok(spread(object([("input", kind)]), v))
        })?;
        set(results, last.field("index"), rows)
    } else {
        for row in entries(items) {
            let fact = row.field("fact");
            set(
                results,
                row.field("index"),
                unresolved_row(fact, fallback(fact.field("problem"), || reason)),
            )
        }
    }
    Ok(NONE)
}
pub(in super::super) fn many(facts: Js, join: Js, others: Js) -> Outcome {
    let plan = sources(facts, join, others)?;
    let siblings = builtins::bound(
        "styles.siblings",
        &[object([
            ("plan", plan),
            ("facts", facts),
            ("others", others),
        ])],
    );
    let consumed = builtins::new_set()?;
    let mut groups: Vec<(Js, Js)> = Vec::new();
    let results = mapped(facts, |i, original| {
        let row = at(plan.field("rows"), i);
        if row.yes("conflict") {
            return Ok(unresolved_row(original, row.field("conflict")));
        }
        let fact = write(original, "siblings", siblings);
        let input = input(fact);
        let rule = entry(row.field("name"))?;
        let from = fact.field("from");
        if row.yes("failed") {
            return convert::failed(input, from, object([("reason", fact.field("problem"))]));
        }
        let decision = context(rule, row.field("conditions"), facts)?;
        if decision.yes("reason") {
            return convert::failed(input, from, object([("context", decision.field("reason"))]));
        }
        if truth(decision) {
            set(fact, text("value"), decision.field("as"))
        }
        let key = row.field("group");
        if key == NONE {
            return convert::one(fact, consumed);
        }
        let items = if let Some((_, items)) = groups.iter().find(|&&(k, _)| equal(k, key)) {
            *items
        } else {
            let a = array();
            groups.push((key, a));
            a
        };
        let item = object([
            ("fact", fact),
            ("index", numeric(f64::from(i))),
            ("rule", rule),
        ]);
        if row.yes("observe") {
            set(item, text("observe"), row.field("observe"))
        }
        append(items, item);
        Ok(array())
    })?;
    for (_, items) in groups {
        combine(items, results, join)?;
    }
    let out = array();
    for (i, rows) in populated(results) {
        if !truth(builtins::method(consumed, "has", &[at(facts, i)])?) {
            for r in entries(rows) {
                append(out, write(r, "index", numeric(f64::from(i))))
            }
        }
    }
    Ok(out)
}
