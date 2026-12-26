//! AppKit keeps hidden columns in the source index space. Project the
//! visible ones after sizing and leave a group row at its full width.
use super::{
    F, Failure, Found, Read, Reader, appearance, args, content, count, field, get, holds, in_width,
    is_node, items, merge, name, named, numbers, one, pair, present, pushed, text, truthy,
    widths::{Column, resize},
    with_args, word,
};

fn set(view: &F, k: &str, v: F) -> F {
    with_args(view, merge(args(view), &F::object([(k, v)])))
}

fn header(c: &Column<'_>, marked: &F) -> F {
    let width = F::numeric(c.width);
    let view = if c.width != c.initial {
        set(c.view, "width", width)
    } else {
        c.view.clone()
    };
    if marked.is_object() && marked.to_json() == view.to_json() {
        set(&view, "isSelected", F::Bool(true))
    } else {
        view
    }
}

fn cell(cell: &F, view: &F, group: bool, size: &F, selected: bool, tint: &F) -> F {
    if !is_node(cell) || name(cell) != name(view) {
        return cell.clone();
    }
    let mut result = cell.clone();
    let flag = if group {
        view.string("group")
    } else {
        view.at("sizes").string(word(size))
    };
    if let (Some(key), Some(flag)) = (view.string("text"), flag)
        && let Some(label) = args(cell).field(key).filter(|v| is_node(v))
    {
        let mut gives = merge(label.at("gives"), &F::Null);
        numbers(&mut gives, &F::object([(flag, count(1))]));
        result = set(&result, key, merge(label, &F::object([("gives", gives)])));
    }
    if let Some(key) = view.string("icon")
        && let Some(icon) = args(cell).field(key).filter(|v| is_node(v))
    {
        let mut image = icon.clone();
        if !selected && let Some(color) = appearance::tint(args(tint).at("fixedColor")) {
            pushed(&mut image, "declares", pair("color", color));
        }
        result = set(
            &result,
            key,
            F::object([
                ("type", text(name(icon))),
                ("control", F::object([("kind", text("icon-label"))])),
                ("slots", F::object([("icon", one(image))])),
            ]),
        );
    }
    result
}

fn placed(row: &F, given: &F, rule: &F, shown: &[Column<'_>]) -> Option<F> {
    let outer = args(row);
    let cells = items(get(outer, rule, "cells"));
    if !cells.iter().all(content) {
        return None;
    }
    let group = get(outer, rule, "group") == &F::Bool(true);
    let size = named(given, rule, "size")
        .filter(|v| present(v))
        .or_else(|| cells.iter().find_map(|c| named(args(c), rule, "size")));
    let tint = rule.at("tinted");
    let color = if holds(tint.at("when"), given) {
        get(outer, tint, "by")
    } else {
        &F::Null
    };
    let place = |c: &F| {
        cell(
            c,
            rule.at("view"),
            group,
            size.unwrap_or(&F::Null),
            outer.at("isSelected") == &F::Bool(true),
            color,
        )
    };
    let placed = if group {
        cells.iter().map(place).collect()
    } else {
        shown
            .iter()
            .filter_map(|col| {
                Some(in_width(
                    &place(cells.get(col.index)?),
                    &F::numeric(col.width),
                    None,
                ))
            })
            .collect()
    };
    let mut out = set(row, rule.string("cells")?, F::List(placed));
    if let Some(size) = size {
        out = set(&out, rule.string("size")?, size.clone())
    }
    Some(out)
}

fn selected(given: &F, rule: &F) -> Option<Vec<F>> {
    let chosen = rule
        .at("chosen")
        .items()
        .iter()
        .filter_map(F::text)
        .flat_map(|key| items(given.at(key)))
        .collect::<Vec<_>>();
    let plain = |given: &F| rule.has("plain") && holds(rule.at("plain"), given);
    items(get(given, rule, "rows"))
        .iter()
        .enumerate()
        .map(|(i, row)| {
            if !is_node(row) {
                return None;
            }
            let picked = chosen.contains(&&count(i));
            let hidden = plain(given) || plain(args(row));
            if !picked && !hidden {
                return Some(row.clone());
            }
            let active = !hidden
                && field(args(row), "isSelected")
                    .filter(|v| present(v))
                    .is_none_or(|v| truthy(v));
            Some(set(row, "isSelected", F::Bool(active)))
        })
        .collect()
}

impl Reader<'_> {
    pub(super) fn columns(&self, found: &mut Found, value: &F, rule: &F, given: &F) -> Read {
        let F::List(columns) = value else {
            return Err(Failure::Invalid);
        };
        let mut shown = vec![];
        for (index, view) in columns.iter().enumerate() {
            if !is_node(view) {
                return Err(Failure::Invalid);
            }
            if get(args(view), rule, "hidden") == &F::Bool(true) {
                continue;
            }
            let width = field(args(view), "width")
                .filter(|v| present(v))
                .unwrap_or_else(|| self.exact(view).at("$given").at("width"))
                .number()
                .ok_or(Failure::Invalid)?;
            shown.push(Column {
                index,
                view,
                width,
                initial: width,
            });
        }
        resize(&mut shown, given, rule.at("resized"))?;
        let rows = selected(given, rule).ok_or(Failure::Invalid)?;
        if rows.iter().any(|r| {
            truthy(args(r).at("isSelected")) && get(args(r), rule, "emphasized") == &F::Bool(true)
        }) {
            found.states.push(text("focused"));
        }
        if named(given, rule, "header") != Some(&F::Null) {
            let marked = get(given, rule, "marked");
            found.put("header", shown.iter().map(|c| header(c, marked)).collect())
        }
        let mut content = vec![];
        for row in rows {
            let Some(item) = placed(&row, given, rule, &shown) else {
                if !content.is_empty() {
                    found.put("content", content)
                }
                return Err(Failure::Invalid);
            };
            content.push(item)
        }
        if !content.is_empty() {
            found.put("content", content)
        }
        Ok(())
    }
}
