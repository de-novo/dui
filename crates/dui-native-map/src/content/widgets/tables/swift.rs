//! A SwiftUI column reads a key path or the supplied results of its builder.
//! Only visible columns and expanded descendants consume positions.
use super::{
    F, Failure, Found, Read, args, at_path, content, count, field, first, get, has, in_width,
    is_node, items, list, mark, name, named, numbers, one, path, present, text, truthy, word,
};

fn ungroup<'a>(value: &'a F, groups: &F, out: &mut Vec<&'a F>) {
    for item in items(value) {
        if let Some(inner) = first(args(item), groups.at(name(item))) {
            ungroup(inner, groups, out)
        } else {
            out.push(item)
        }
    }
}

struct Row<'a> {
    entry: &'a F,
    depth: usize,
    children: bool,
    open: bool,
}

fn descend<'a>(rows: &'a F, rule: &F, depth: usize, out: &mut Vec<Row<'a>>) {
    let mut flat = vec![];
    ungroup(rows, rule.at("groups"), &mut flat);
    for row in flat {
        let given = args(row);
        let open = given.at("isExpanded") == &F::Bool(true);
        out.push(Row {
            entry: get(given, rule, "data"),
            depth,
            children: field(given, "content").is_some(),
            open,
        });
        if open {
            descend(given.at("content"), rule, depth + 1, out)
        }
    }
}

fn entries<'a>(given: &'a F, rule: &F) -> Vec<Row<'a>> {
    if let Some(written) = named(given, rule, "rows") {
        let mut rows = vec![];
        descend(written, rule, 0, &mut rows);
        return rows;
    }
    let children = path(get(given, rule, "children"));
    items(get(given, rule, "data"))
        .iter()
        .map(|entry| Row {
            entry,
            depth: 0,
            open: false,
            children: children
                .and_then(|key| at_path(entry, key))
                .is_some_and(present),
        })
        .collect()
}

struct Column<'a> {
    title: &'a F,
    key: Option<&'a str>,
    cells: Option<&'a [F]>,
    width: Option<&'a F>,
    side: Option<&'static str>,
}
impl<'a> Column<'a> {
    fn read(column: &'a F) -> Option<Self> {
        let given = args(column);
        if truthy(column.at("unread")) {
            return None;
        }
        let title = given.field("_").filter(|v| content(v))?;
        let side = match word(given.at("alignment")) {
            "numeric" | "trailing" => Some("end"),
            "center" => Some("center"),
            _ => None,
        };
        Some(Self {
            title,
            key: path(given.at("value")),
            cells: field(given, "content").map(list),
            width: given.field("width").filter(|v| v.number().is_some()),
            side,
        })
    }
    fn place(&self, item: &F) -> F {
        self.width
            .map_or_else(|| item.clone(), |width| in_width(item, width, self.side))
    }
    fn cell(&self, entry: &F, i: usize) -> Option<F> {
        let value = if let Some(cells) = self.cells {
            cells.get(i)?
        } else {
            at_path(entry, self.key?)?
        };
        content(value).then(|| self.place(value))
    }
}

fn positions(cols: &[Column<'_>]) -> F {
    let mut out = F::object([]);
    for (key, side) in [
        ("kept", None),
        ("at-end", Some("end")),
        ("at-middle", Some("center")),
    ] {
        let matches = |c: &Column<'_>| {
            if side.is_some() {
                c.side == side
            } else {
                c.width.is_some()
            }
        };
        for (n, (at, _)) in cols
            .iter()
            .enumerate()
            .filter(|(_, c)| matches(c))
            .enumerate()
        {
            let key = if n == 0 {
                key.to_owned()
            } else {
                format!("{key}-{}", n + 1)
            };
            out.put(&key, count(at))
        }
    }
    out
}

fn sorted(cols: &[Column<'_>], order: &F) -> Option<(usize, bool)> {
    let first = args(items(order).first()?);
    let key = path(first.at("_"))?;
    let at = cols.iter().position(|c| c.key == Some(key))?;
    Some((at, word(first.at("order")) != "reverse"))
}

fn style(found: &mut Found, given: &F, rule: &F) {
    let value = get(given, rule, "by");
    let style = if is_node(value) {
        value
            .string("name")
            .unwrap_or_else(|| word(value.at("type")))
    } else {
        word(value)
    };
    if has(rule.at("edges"), style) {
        mark(&mut found.numbers, "bordered");
        found.variant = Some(text("full-width"));
    }
    if get(args(value), rule, "bands") != &F::Bool(false) {
        mark(&mut found.numbers, "striped")
    }
}

fn part(control: F, cells: Vec<F>, platform: &str) -> F {
    F::object([
        ("control", control),
        ("content", F::List(cells)),
        ("platform", text(platform)),
    ])
}

fn heading(cols: &[Column<'_>], order: Option<(usize, bool)>, platform: &str) -> Vec<F> {
    cols.iter()
        .enumerate()
        .map(|(i, col)| {
            let mut control = F::object([("kind", text("table-column"))]);
            if let Some((at, up)) = order
                && i == at
            {
                control.put("state", one(text("selected")));
                control.put(
                    "numbers",
                    F::object([("ascending", count(usize::from(up)))]),
                )
            }
            col.place(&F::object([
                ("control", control),
                ("slots", F::object([("label", one(col.title.clone()))])),
                ("content", F::List(vec![])),
                ("platform", text(platform)),
            ]))
        })
        .collect()
}

fn control(row: &Row<'_>, chosen: &[F], places: &F) -> F {
    let mut control = F::object([("kind", text("table-row"))]);
    let mut state = vec![];
    if field(row.entry, "id").is_some_and(|id| chosen.contains(id)) {
        state.push(text("selected"))
    }
    if row.open {
        state.push(text("expanded"))
    }
    if !state.is_empty() {
        control.put("state", F::List(state))
    }
    let mut facts = F::object([]);
    if row.children {
        mark(&mut facts, "children")
    }
    if row.depth != 0 {
        facts.put("depth", count(row.depth))
    }
    numbers(&mut control, &facts);
    numbers(&mut control, places);
    control
}

pub(super) fn read(found: &mut Found, value: &F, rule: &F, given: &F, platform: &str) -> Read {
    let mut flat = vec![];
    ungroup(value, rule.at("groups"), &mut flat);
    if !flat.iter().all(|v| is_node(v)) {
        return Err(Failure::Invalid);
    }
    let cols = flat
        .into_iter()
        .filter(|v| word(args(v).at("defaultVisibility")) != "hidden")
        .map(Column::read)
        .collect::<Option<Vec<_>>>()
        .ok_or(Failure::Invalid)?;
    let rows = entries(given, rule);
    let places = positions(&cols);
    let chosen = items(get(given, rule, "selection"));
    let order = sorted(&cols, get(given, rule, "order"));
    let mut lines = vec![];
    for (i, row) in rows.iter().enumerate() {
        let cells = cols
            .iter()
            .map(|c| c.cell(row.entry, i))
            .collect::<Option<Vec<_>>>()
            .ok_or(Failure::Invalid)?;
        lines.push(part(control(row, chosen, &places), cells, platform));
    }
    // No header is emitted until all cells have been resolved.
    if let Some(rule) = rule.field("style") {
        style(found, given, rule);
        found.put("header", heading(&cols, order, platform));
        mark(&mut found.numbers, "fills");
        found.numbers = super::merge(&found.numbers, &places);
        if rows.iter().any(|r| r.children) {
            mark(&mut found.numbers, "outline")
        }
    } else {
        let mut head = F::object([("kind", text("table-row")), ("variant", text("header"))]);
        if let Some((at, up)) = order {
            numbers(
                &mut head,
                &F::object([(if up { "ascending" } else { "descending" }, count(at))]),
            )
        }
        numbers(&mut head, &places);
        lines.insert(
            0,
            part(
                head,
                cols.iter().map(|c| c.place(c.title)).collect(),
                platform,
            ),
        );
    }
    found.put("content", lines);
    Ok(())
}
