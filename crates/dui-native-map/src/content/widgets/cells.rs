//! Bind tree and combo box renderers to the columns of a GTK row.
use super::{F, merge, name, node, pair, text, with_args, without};
use super::{
    layout::{present, result},
    lists::{cell, filled},
    models::{Row, index, rows},
};

fn render(renderer: &F, values: &[F]) -> F {
    let mut args = merge(renderer.at("arguments"), &F::Null);
    for (k, column) in renderer.at("attributes").pairs() {
        args.assign(k, index(column).and_then(|i| values.get(i)))
    }
    with_args(&without(renderer, &["attributes"]), args)
}

fn column(spec: &F, values: &[F]) -> F {
    let mut cells = spec
        .at("arguments")
        .at("cells")
        .items()
        .iter()
        .map(|v| render(v, values))
        .collect::<Vec<_>>();
    if cells.len() == 1 {
        return cells.remove(0);
    }
    let direction = F::object([("kind", text("keyword")), ("value", text("row"))]);
    super::boxed("GtkTreeViewCell", vec![pair("direction", direction)], cells)
}

struct TreeRows<'a> {
    kind: &'a F,
    columns: Vec<&'a F>,
    flat: bool,
    expander: usize,
}

impl TreeRows<'_> {
    fn line(&self, value: &F, depth: usize) -> F {
        let cells = self
            .columns
            .iter()
            .map(|v| column(v, value.at("values").items()))
            .collect();
        let children = value.at("children").items();
        let mut numbers = F::object([]);
        if !children.is_empty() {
            numbers.put("children", F::numeric(1.))
        }
        if self.flat {
            numbers.put("flat", F::numeric(1.))
        }
        numbers.put("expander", F::numeric(self.expander as f64));
        if depth > 0 {
            numbers.put("depth", F::numeric(depth as f64))
        }
        let states = ["expanded", "selected"]
            .into_iter()
            .filter(|k| value.at(k) == &F::Bool(true))
            .map(text)
            .collect();
        let mut row = cell("GtkTreeViewRow", self.kind, None, numbers, states);
        let nested = if value.at("expanded") == &F::Bool(true) {
            children.iter().map(|v| self.line(v, depth + 1)).collect()
        } else {
            vec![]
        };
        row.put("slots", F::object([("cells", F::List(cells))]));
        row.put("children", F::List(nested));
        row
    }
}

fn tree(item: &F, rule: &F, result: Result<Vec<Row>, String>) -> F {
    let args = item.at("arguments");
    let columns = args
        .at("columns")
        .items()
        .iter()
        .filter(|v| v.at("arguments").at("visible") != &F::Bool(false))
        .collect::<Vec<_>>();
    let expander = args.at("expander-column");
    let title = expander.at("arguments").field("title").unwrap_or(expander);
    let at = columns
        .iter()
        .position(|v| v.at("arguments").field("title") == Some(title))
        .unwrap_or(0);
    let flat = name(args.at("model")) != "GtkTreeStore"
        && !result.as_ref().is_ok_and(|rows| {
            rows.iter()
                .any(|r| !r.value.at("children").items().is_empty())
        });
    let tree = TreeRows {
        kind: rule.at("row"),
        columns,
        flat,
        expander: at,
    };
    let rows = result
        .as_ref()
        .map(|rows| rows.iter().map(|r| tree.line(&r.value, 0)).collect())
        .unwrap_or_default();
    let mut out = filled(item, &["model", "expander-column"], rows, result.err());
    if args.has("columns") {
        let titles = tree
            .columns
            .iter()
            .map(|v| with_args(v, without(v.at("arguments"), &["cells"])))
            .collect();
        out.put(
            "arguments",
            merge(
                out.at("arguments"),
                &F::object([("columns", F::List(titles))]),
            ),
        )
    }
    out
}

fn value<'a>(row: &'a Row, args: &F, k: &str) -> Option<&'a F> {
    row.cells().get(index(args.at(k))?)
}

fn icon(row: &Row, kind: &F, args: &F) -> F {
    let mut slots = F::object([]);
    let mut numbers = F::object([]);
    if let Some(picture) = value(row, args, "pixbuf-column") {
        if let Some(height) = picture.at("height").number() {
            numbers.put("picture", F::numeric(height))
        }
        let renderer = node(
            "GtkCellRendererPixbuf",
            F::object([("pixbuf", picture.clone())]),
        );
        slots.put("icon", F::List(vec![renderer]))
    }
    if let Some(markup) = value(row, args, "markup-column") {
        let label = node(
            "GtkLabel",
            F::object([("label", markup.clone()), ("use-markup", F::Bool(true))]),
        );
        slots.put("title", F::List(vec![label]))
    } else if let Some(label) = value(row, args, "text-column") {
        slots.put("title", F::List(vec![label.clone()]))
    }
    let states = if row.value.at("selected") == &F::Bool(true) {
        vec![text("selected")]
    } else {
        vec![]
    };
    let mut out = cell(
        "GtkIconViewItem",
        kind,
        Some(&text("icons")),
        numbers,
        states,
    );
    out.put("slots", slots);
    out
}

fn active(rows: &[Row], args: &F) -> Option<usize> {
    let id = args.at("active-id");
    rows.iter()
        .position(|r| present(id) && value(r, args, "id-column") == Some(id))
        .or_else(|| index(args.at("active")))
}

fn labels(args: &F, row: &Row, key: &str) -> Vec<F> {
    if !key.is_empty()
        && let Some(v) = value(row, args, key)
    {
        return vec![v.clone()];
    }
    args.at("cells")
        .items()
        .iter()
        .map(|v| render(v, row.cells()))
        .collect()
}

fn choices(rows: &[Row], args: &F, kind: &F) -> Vec<F> {
    let active = active(rows, args);
    rows.iter()
        .enumerate()
        .map(|(i, r)| {
            let states = if active == Some(i) {
                vec![text("hovered")]
            } else {
                vec![]
            };
            let mut row = cell(
                "GtkComboBoxItem",
                kind,
                None,
                F::object([("cell", F::numeric(1.))]),
                states,
            );
            row.put(
                "slots",
                F::object([("label", F::List(labels(args, r, "text-column")))]),
            );
            row
        })
        .collect()
}

fn completion(item: &F, kind: &F, rows: &[Row]) -> Result<Vec<F>, String> {
    let args = item.at("arguments");
    let matches = if present(args.at("match-func")) {
        let Some(F::List(matches)) = result(args.at("match-func")) else {
            return Err(format!(
                "What the code in match-func of {} returns is not known",
                name(item)
            ));
        };
        Some(matches)
    } else {
        None
    };
    let prefix = args.string("text").unwrap_or_default().to_lowercase();
    let mut cells = vec![];
    for (i, row) in rows.iter().enumerate() {
        let label = value(row, args, "text-column").unwrap_or(&F::Null);
        let keep = matches.map_or_else(
            || {
                label
                    .text()
                    .unwrap_or_default()
                    .to_lowercase()
                    .starts_with(&prefix)
            },
            |v| v.get(i) == Some(&F::Bool(true)),
        );
        if keep {
            let mut line = cell(
                "GtkTreeViewRow",
                kind,
                None,
                F::object([("flat", F::numeric(1.))]),
                vec![],
            );
            line.put(
                "slots",
                F::object([("cells", F::List(vec![label.clone()]))]),
            );
            cells.push(line)
        }
    }
    if cells.is_empty() {
        return Err("No row of the completion matches the text of the entry".into());
    }
    Ok(cells)
}

pub(super) fn show(item: &F, rules: &F, rule: &F, action: &str) -> Option<F> {
    let args = item.at("arguments");
    let model = args.at("model");
    if !present(model) && matches!(action, "tree" | "icons" | "chosen") {
        return None;
    }
    let result = rows(rules.at("models"), model);
    let kind = rule.at("row");
    let taken: &[&str] = match action {
        "tree" => return Some(tree(item, rule, result)),
        "icons" => &["model", "text-column", "markup-column", "pixbuf-column"],
        "chosen" => &[
            "model",
            "active",
            "active-id",
            "id-column",
            "entry-text-column",
            "displayed-row",
            "cells",
        ],
        "choices" => &[
            "model",
            "active",
            "active-id",
            "id-column",
            "text-column",
            "cells",
        ],
        "completed" => &["model", "text-column", "text", "match-func"],
        _ => return None,
    };
    let result = result.and_then(|rows| match action {
        "icons" => Ok(rows.iter().map(|r| icon(r, kind, args)).collect()),
        "chosen" => {
            let at = index(args.at("displayed-row")).or_else(|| active(&rows, args));
            let key = if args.at("has-entry") == &F::Bool(true) {
                "entry-text-column"
            } else {
                ""
            };
            Ok(at
                .and_then(|i| rows.get(i))
                .map(|r| labels(args, r, key))
                .unwrap_or_default())
        }
        "choices" => Ok(choices(&rows, args, kind)),
        _ => completion(item, kind, &rows),
    });
    Some(match result {
        Ok(rows) => filled(item, taken, rows, None),
        Err(reason) => filled(item, taken, vec![], Some(reason)),
    })
}
