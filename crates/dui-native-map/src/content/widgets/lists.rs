//! GTK list and column factories can supply concrete views even when
//! the underlying model is unknown. Keep selection from the model first.
use super::layout::{present, result};
use super::models::{Row, rows};
use super::{F, Tree, merge, name, reported, text, with_args, without};

pub(super) fn filled(item: &F, take: &[&str], rows: Vec<F>, reason: Option<String>) -> F {
    let mut out = with_args(item, without(item.at("arguments"), take));
    let mut children = item.at("children").items().to_vec();
    children.extend(rows);
    out.put("children", F::List(children));
    if let Some(reason) = reason {
        out = reported(out, reason)
    }
    out
}

pub(super) fn cell(class: &str, kind: &F, variant: Option<&F>, numbers: F, states: Vec<F>) -> F {
    let mut control = F::object([("kind", kind.clone())]);
    control.assign("variant", variant);
    if !numbers.pairs().is_empty() {
        control.put("numbers", numbers)
    }
    let mut out = F::object([("type", text(class)), ("control", control)]);
    if !states.is_empty() {
        out.put("gives", F::object([("states", F::List(states))]))
    }
    out
}

fn factory(value: &F, count: Option<usize>) -> Result<&[F], String> {
    if !present(value) {
        return Ok(&[]);
    }
    let Some(F::List(views)) = result(value) else {
        return Err(format!(
            "What the code in factory of {} returns is not known",
            value.string("type").unwrap_or("the list")
        ));
    };
    if let Some(n) = count
        && views.len() != n
    {
        return Err(format!(
            "The factory made {} views for {n} rows",
            views.len()
        ));
    }
    Ok(views)
}

fn held<'a>(v: Option<&'a F>, holder: &str) -> (Option<&'a F>, bool) {
    if let Some(view) = v
        && name(view) == holder
    {
        let args = view.at("arguments");
        return (args.field("child"), args.at("selected") == &F::Bool(true));
    }
    (v, false)
}

struct List<'a> {
    model: Vec<Row>,
    factories: Vec<&'a [F]>,
    count: usize,
}

impl<'a> List<'a> {
    fn read(rules: &F, model: &F, factories: &[&'a F]) -> Result<Self, String> {
        let known = present(model).then(|| rows(rules.at("models"), model));
        let expected = known.as_ref().and_then(|r| r.as_ref().ok()).map(Vec::len);
        let factories = factories
            .iter()
            .map(|v| factory(v, expected))
            .collect::<Result<Vec<_>, _>>()?;
        let count = if factories.is_empty() {
            0
        } else {
            expected.unwrap_or_else(|| factories.iter().map(|v| v.len()).max().unwrap_or_default())
        };
        if count == 0
            && !factories.is_empty()
            && let Some(Err(msg)) = known
        {
            return Err(msg);
        }
        Ok(Self {
            model: known.and_then(Result::ok).unwrap_or_default(),
            factories,
            count,
        })
    }

    fn starts(&self, i: usize) -> bool {
        i == 0 || self.model.get(i).is_some_and(|r| r.starts)
    }

    fn lines(&self, headers: &F, rule: &F, table: bool, numbers: &F) -> (Vec<F>, Option<String>) {
        let mut unknown = None;
        let mut titles = if present(headers) {
            let count = (0..self.count).filter(|i| self.starts(*i)).count();
            if let Some(F::List(titles)) = result(headers)
                && titles.len() == count
            {
                titles.iter()
            } else {
                unknown =
                    Some("What the code in header-factory of the list returns is not known".into());
                [].iter()
            }
        } else {
            [].iter()
        };
        let mut lines = vec![];
        for i in 0..self.count {
            if self.starts(i)
                && let Some(title) = titles.next()
            {
                let variant = text("table");
                let mut header = cell(
                    "GtkListHeader",
                    &text("list-section-header"),
                    table.then_some(&variant),
                    F::Null,
                    vec![],
                );
                let (v, _) = held(Some(title), "GtkListHeader");
                header.put("children", F::List(v.into_iter().cloned().collect()));
                lines.push(header)
            }
            let mut selected = false;
            let mut cells = vec![];
            for views in &self.factories {
                let (v, chosen) = held(
                    views.get(i),
                    if table {
                        "GtkColumnViewCell"
                    } else {
                        "GtkListItem"
                    },
                );
                selected |= chosen;
                if table {
                    cells.push(
                        v.filter(|v| present(v))
                            .cloned()
                            .unwrap_or_else(|| text("")),
                    )
                } else if let Some(v) = v {
                    cells.push(v.clone())
                }
            }
            let on = self
                .model
                .get(i)
                .and_then(|r| r.selected)
                .unwrap_or(selected);
            let class = if table {
                "GtkColumnViewRow"
            } else {
                "GtkListItem"
            };
            let mut line = cell(
                class,
                rule.at("row"),
                rule.field("variant"),
                numbers.clone(),
                if on { vec![text("selected")] } else { vec![] },
            );
            line.put("children", F::List(cells));
            lines.push(line)
        }
        (lines, unknown)
    }
}

fn items(item: &F, rule: &F, rules: &F) -> F {
    let args = item.at("arguments");
    let taken = ["model", "factory", "header-factory"];
    let list = match List::read(rules, args.at("model"), &[args.at("factory")]) {
        Ok(list) => list,
        Err(msg) => return filled(item, &taken, vec![], Some(msg)),
    };
    let headers = args.at("header-factory");
    let mut numbers = F::object([]);
    if rule.string("row") == Some("grid-cell") {
        if present(headers) {
            return filled(
                item,
                &taken,
                vec![],
                Some("The titles of the sections of a grid are not converted".into()),
            );
        }
        let least = args.at("min-columns").number().unwrap_or(1.);
        let most = args.at("max-columns").number().unwrap_or(7.);
        if least == most && most > 0. {
            numbers.put("share", F::numeric(1. / most))
        }
    }
    let (lines, reason) = list.lines(headers, rule, false, &numbers);
    filled(item, &taken, lines, reason)
}

fn places(key: &str, indices: impl Iterator<Item = usize>) -> F {
    let mut out = F::object([]);
    for (n, i) in indices.enumerate() {
        let field = if n == 0 {
            key.to_owned()
        } else {
            format!("{key}-{}", n + 1)
        };
        out.put(&field, F::numeric(i as f64))
    }
    out
}

fn order(columns: &[&F], sorter: &F) -> (F, Option<String>) {
    let primary = sorter.at("arguments").at("primary-sort-column");
    let mut reason = None;
    let sorted = if present(primary) {
        let args = primary.at("arguments");
        let at = columns.iter().position(|c| {
            if args.has("id") {
                c.field("id") == args.field("id")
            } else {
                c.at("title") == args.field("title").unwrap_or(primary)
            }
        });
        if at.is_none() {
            reason = Some("The column that the table is sorted by is not one of its columns".into())
        }
        at
    } else {
        None
    };
    let mut numbers = places(
        "sortable",
        (0..columns.len()).filter(|&i| present(columns[i].at("sorter")) && Some(i) != sorted),
    );
    if let Some(i) = sorted {
        let order = sorter
            .at("arguments")
            .string("primary-sort-order")
            .unwrap_or("ascending");
        let up = order
            .rsplit('_')
            .next()
            .is_some_and(|v| v.eq_ignore_ascii_case("ascending"));
        numbers.put(
            if up { "ascending" } else { "descending" },
            F::numeric(i as f64),
        )
    }
    (numbers, reason)
}

fn table(item: &F, rule: &F, rules: &F) -> Option<F> {
    let args = item.at("arguments");
    let F::List(columns) = args.at("columns") else {
        return None;
    };
    let shown = columns
        .iter()
        .map(|col| col.at("arguments"))
        .filter(|v| v.at("visible") != &F::Bool(false))
        .collect::<Vec<_>>();
    let factories = shown.iter().map(|c| c.at("factory")).collect::<Vec<_>>();
    let widths = if shown.iter().any(|c| c.at("expand") == &F::Bool(true)) {
        places(
            "kept",
            (0..shown.len()).filter(|&i| shown[i].at("expand") != &F::Bool(true)),
        )
    } else {
        F::object([])
    };
    let (sort, order_error) = order(&shown, args.at("sorter"));
    let mut header = cell(
        "GtkColumnViewTitle",
        rule.at("row"),
        Some(&text("header")),
        merge(&widths, &sort),
        vec![],
    );
    header.put(
        "children",
        F::List(
            shown
                .iter()
                .map(|c| {
                    c.field("title")
                        .filter(|v| present(v))
                        .cloned()
                        .unwrap_or_else(|| text(""))
                })
                .collect(),
        ),
    );
    let (mut rows, reason) = match List::read(rules, args.at("model"), &factories) {
        Ok(list) => list.lines(args.at("header-factory"), rule, true, &widths),
        Err(msg) => (vec![], Some(msg)),
    };
    rows.insert(0, header);
    Some(filled(
        item,
        &["model", "columns", "header-factory", "sorter"],
        rows,
        reason.or(order_error),
    ))
}

impl Tree<'_> {
    pub(super) fn model_rows(&self, item: &F) -> Option<F> {
        let rules = self.rules.at("modelLists");
        let rule = rules.at("lists").field(name(item))?;
        let given = item.field("arguments")?;
        let model = given.at("model");
        match rule.string("does")? {
            "items" => Some(items(item, rule, rules)),
            "table" => table(item, rule, rules),
            "plain" if matches!(model, F::List(_) | F::Null) => None,
            "plain" => Some(match rows(rules.at("models"), model) {
                Ok(rows) => with_args(
                    item,
                    merge(
                        given,
                        &F::object([(
                            "model",
                            F::List(rows.into_iter().map(|r| r.value).collect()),
                        )]),
                    ),
                ),
                Err(msg) => filled(item, &["model"], vec![], Some(msg)),
            }),
            action => super::cells::show(item, rules, rule, action),
        }
    }
}
