//! Evaluate only facts supplied with a list. Application filters, mapping
//! functions and sorters require recorded results.
use super::{
    F,
    layout::{present, result},
    name, node,
};

#[derive(Clone)]
pub(super) struct Row {
    pub value: F,
    pub selected: Option<bool>,
    pub starts: bool,
}

pub(super) fn index(v: &F) -> Option<usize> {
    v.number()
        .filter(|n| *n >= 0. && n.fract() == 0.)
        .map(|n| n as usize)
}

fn supplied(v: &F) -> Row {
    if let Some(value) = v.field("value") {
        let selected = if let F::Bool(flag) = v.at("selected") {
            Some(*flag)
        } else {
            None
        };
        Row {
            value: value.clone(),
            selected,
            starts: v.at("starts") == &F::Bool(true),
        }
    } else {
        Row::new(v.clone())
    }
}

impl Row {
    fn new(value: F) -> Self {
        Self {
            value,
            selected: None,
            starts: false,
        }
    }

    pub fn cells(&self) -> &[F] {
        self.value.at("values").items()
    }
}

fn numeric(sorter: &F) -> Option<Vec<usize>> {
    if name(sorter) != "GtkNumericSorter" {
        return None;
    }
    let args = sorter.at("arguments");
    let F::List(items) = result(args.at("expression"))? else {
        return None;
    };
    let values = items.iter().map(F::number).collect::<Option<Vec<_>>>()?;
    let mut order = (0..values.len()).collect::<Vec<_>>();
    order.sort_by(|a, b| values[*a].total_cmp(&values[*b]));
    if order
        .windows(2)
        .any(|pair| values[pair[0]] == values[pair[1]])
    {
        return None;
    }
    if args
        .string("sort-order")
        .is_some_and(|s| s.to_lowercase().ends_with("descending"))
    {
        order.reverse()
    }
    Some(order)
}

fn answer<'a>(model: &'a F, label: &str) -> Result<&'a F, String> {
    model
        .at("arguments")
        .field(label)
        .and_then(result)
        .ok_or_else(|| {
            format!(
                "What the code in {label} of {} returns is not known",
                name(model)
            )
        })
}

fn sorted(model: &F, rows: Vec<Row>) -> Result<Vec<Row>, String> {
    let args = model.at("arguments");
    if !present(args.at("sorter")) {
        return Ok(rows);
    }
    let invalid = || format!("The order of {} does not name every row once", name(model));
    let order = if let Some(order) = numeric(args.at("sorter")) {
        order
    } else {
        answer(model, "sorter")?
            .items()
            .iter()
            .map(index)
            .collect::<Option<Vec<_>>>()
            .ok_or_else(invalid)?
    };
    if order.len() != rows.len() {
        return Err(invalid());
    }
    let starts = if present(args.at("section-sorter")) {
        answer(model, "section-sorter")?.items()
    } else {
        &[]
    };
    order
        .into_iter()
        .enumerate()
        .map(|(place, i)| {
            let mut row = rows.get(i).ok_or_else(invalid)?.clone();
            row.starts |= starts.iter().any(|s| index(s) == Some(place));
            Ok(row)
        })
        .collect()
}

fn chosen(mut rows: Vec<Row>, args: &F) -> Vec<Row> {
    let selected = args.at("selected-item");
    let at = if present(args.at("selected")) {
        index(args.at("selected"))
    } else {
        rows.iter()
            .position(|r| present(selected) && r.value == *selected)
            .or_else(|| (args.at("autoselect") != &F::Bool(false)).then_some(0))
    };
    for (i, row) in rows.iter_mut().enumerate() {
        row.selected = Some(at == Some(i))
    }
    rows
}

pub(super) fn rows(rules: &F, model: &F) -> Result<Vec<Row>, String> {
    if let F::List(items) = model {
        return Ok(items.iter().cloned().map(Row::new).collect());
    }
    if !model.is_object() {
        return Err("The model of the list is not known".into());
    }
    if let Some(F::List(items)) = result(model) {
        return Ok(items.iter().map(supplied).collect());
    }
    derived(rules, model)
}

fn derived(rules: &F, model: &F) -> Result<Vec<Row>, String> {
    let class = name(model);
    let args = model.at("arguments");
    let rule = rules.at(class);
    let inner = || rows(rules, args.at("model"));
    let missing = || format!("The rows of {class} are not known");
    match rule.string("does").unwrap_or_default() {
        "rows" => {
            let F::List(values) = args.at(rule.string("from").unwrap_or_default()) else {
                return Err(missing());
            };
            Ok(values
                .iter()
                .map(|v| {
                    let value = if let Some(spec) = rule.field("as") {
                        node(
                            name(spec),
                            F::object([(spec.string("argument").unwrap_or_default(), v.clone())]),
                        )
                    } else {
                        v.clone()
                    };
                    Row::new(value)
                })
                .collect())
        }
        "same" => inner(),
        "slice" => {
            let bad = || format!("The slice of {class} is not two numbers");
            let offset = args
                .field("offset")
                .filter(|v| present(v))
                .map_or(Some(0), index)
                .ok_or_else(bad)?;
            let size = index(
                args.field("size")
                    .filter(|v| present(v))
                    .unwrap_or(rule.at("size")),
            )
            .ok_or_else(bad)?;
            Ok(inner()?.into_iter().skip(offset).take(size).collect())
        }
        "joined" => {
            let mut all = vec![];
            for row in inner()? {
                all.extend(rows(rules, &row.value)?)
            }
            Ok(all)
        }
        "filtered" if !present(args.at("filter")) => inner(),
        "filtered" => {
            let kept = answer(model, "filter")?.items();
            Ok(inner()?
                .into_iter()
                .enumerate()
                .filter_map(|(i, row)| (kept.get(i) == Some(&F::Bool(true))).then_some(row))
                .collect())
        }
        "sorted" => sorted(model, inner()?),
        "mapped" => {
            let results = answer(model, "map-func")?.items();
            let mut mapped = inner()?;
            for (i, row) in mapped.iter_mut().enumerate() {
                row.value = results.get(i).cloned().unwrap_or(F::Null)
            }
            Ok(mapped)
        }
        "chosen" => Ok(chosen(inner()?, args)),
        "marked" => {
            let marks = if args.has("selection") {
                answer(model, "selection")?.items()
            } else {
                &[]
            };
            let mut marked = inner()?;
            for (i, row) in marked.iter_mut().enumerate() {
                row.selected = Some(marks.iter().any(|s| index(s) == Some(i)))
            }
            Ok(marked)
        }
        "selected" => Ok(inner()?
            .into_iter()
            .filter(|row| row.selected == Some(true))
            .map(|mut row| {
                row.selected = None;
                row
            })
            .collect()),
        "app" => Err(format!("The rows that {class} gives are not known")),
        _ => Err(missing()),
    }
}
