//! Flutter and GTK supply the cells of a row directly.
use super::{
    F, Failure, Found, Read, args, content, count, field, first, get, has, name, numbers, one,
    pair, text, truthy,
};

fn cell(value: &F, rule: &F) -> Option<F> {
    if value.text().is_some() {
        return Some(value.clone());
    }
    let item = first(args(value), rule.at("rows")).filter(|v| content(v))?;
    if let [key, opacity] = rule.at("faded").items()
        && args(value).at(key.text()?) == &F::Bool(true)
    {
        return Some(F::object([
            ("type", text(name(value))),
            ("declares", one(pair("opacity", opacity.clone()))),
            ("children", one(item.clone())),
        ]));
    }
    Some(item.clone())
}

fn sort(columns: &[F], given: &F, rule: &F) -> Option<F> {
    let by = rule.at("sortedBy");
    let mut out = F::object([]);
    if by.is_object() {
        if let Some(i) = columns
            .iter()
            .position(|c| get(args(c), by, "column") == &F::Bool(true))
        {
            let order = get(args(&columns[i]), by, "order").text();
            let desc = order.is_some_and(|s| has(by.at("descending"), s));
            let flip = get(given, by, "upsideDown") == &F::Bool(true);
            out.put(
                if desc != flip {
                    "descending"
                } else {
                    "ascending"
                },
                count(i),
            )
        }
    } else if let [column, ascending] = rule.at("sorted").items()
        && let Some(at) = field(given, column.text()?).filter(|v| **v != F::Null)
    {
        at.number().filter(|n| n.fract() == 0.)?;
        let down = field(given, ascending.text()?).is_some_and(|v| *v != F::Null && !truthy(v));
        out.put(if down { "descending" } else { "ascending" }, at.clone())
    }
    Some(out)
}

pub(super) fn read(found: &mut Found, value: &F, rule: &F, given: &F, platform: &str) -> Read {
    let F::List(values) = value else {
        return Err(Failure::Invalid);
    };
    let sorted = sort(values, given, rule).ok_or(Failure::Invalid)?;
    let line = |cells: &[F], selected: bool| {
        let shown = cells
            .iter()
            .map(|c| cell(c, rule))
            .collect::<Option<Vec<_>>>()?;
        let mut control = F::object([("kind", text("table-row"))]);
        control.assign("variant", rule.field("variant"));
        if selected {
            control.put("state", one(text("selected")))
        }
        numbers(&mut control, &sorted);
        Some(F::object([
            ("control", control),
            ("content", F::List(shown)),
            ("platform", text(platform)),
        ]))
    };
    if let Some(key) = rule.string("cells") {
        found.rows(values.iter().map(|row| {
            // A row can legitimately have no cells. A missing row must
            // fail before at() turns its absent arguments into an empty list.
            if !super::is_node(row) && !args(row).is_object() {
                return None;
            }
            let cells = args(row).at(key);
            if super::present(cells) && !matches!(cells, F::List(_)) {
                return None;
            }
            line(cells.items(), truthy(args(row).at("selected")))
        }))
    } else {
        found.rows(std::iter::once(line(values, false)))
    }
}
