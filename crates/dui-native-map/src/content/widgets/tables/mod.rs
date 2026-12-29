//! Table content is read one container at a time. A row keeps the order of
//! the source cells. Failed readers leave any earlier rows in the result.
use super::{
    Catalog, F, apple::appearance, has, layout::present, list, merge, name, node, pair, pushed,
    text, with_args, without, word,
};
use crate::content::arguments::{holds, truthy};
use serde::Deserialize;

mod columns;
mod dressing;
mod editing;
mod lists;
mod parts;
mod rows;
mod sections;
mod spacing;
mod swift;
mod widths;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Parts,
    Rows,
    Columns,
    Table,
}

struct Reader<'a> {
    catalog: &'a Catalog,
    platform: &'a str,
}

impl Reader<'_> {
    fn exact(&self, view: &F) -> &F {
        self.catalog.exact(self.platform, name(view))
    }

    fn kind<'a>(&'a self, view: &'a F) -> Option<&'a str> {
        self.catalog
            .style_for(self.platform, view)
            .or_else(|| view.at("control").string("kind"))
            .or_else(|| self.exact(view).at("$control").string("kind"))
            .or_else(|| {
                self.catalog
                    .binding_for(self.platform, view)?
                    .0
                    .string("kind")
            })
    }
}

impl Action {
    pub fn read(self, catalog: &Catalog, input: &F) -> F {
        let reader = Reader {
            catalog,
            platform: input.string("platform").unwrap_or_default(),
        };
        let given = args(input);
        let value = input
            .string("name")
            .map_or(input.at("value"), |k| given.at(k));
        let rule = input.at("rule");
        let mut found = Found::new();
        let result = match self {
            Self::Parts => return reader.parts(input),
            Self::Rows => rows::read(&mut found, value, rule, given, reader.platform),
            Self::Columns => reader.columns(&mut found, value, rule.at("columns"), given),
            Self::Table => swift::read(&mut found, value, rule.at("table"), given, reader.platform),
        };
        found.finish(result)
    }
}

enum Failure {
    Invalid,
    Width,
}
type Read = Result<(), Failure>;

struct Found {
    slots: F,
    numbers: F,
    states: Vec<F>,
    variant: Option<F>,
}

impl Found {
    fn new() -> Self {
        Self {
            slots: F::object([]),
            numbers: F::object([]),
            states: vec![],
            variant: None,
        }
    }
    fn put(&mut self, slot: &str, items: Vec<F>) {
        self.slots.put(slot, F::List(items))
    }
    // Keep the valid prefix when the next row is unreadable. Accumulate
    // in place so adding a row never copies the preceding ones.
    fn rows(&mut self, rows: impl Iterator<Item = Option<F>>) -> Read {
        let mut content = vec![];
        let mut result = Ok(());
        for row in rows {
            let Some(item) = row else {
                result = Err(Failure::Invalid);
                break;
            };
            content.push(item);
        }
        if !content.is_empty() {
            self.put("content", content)
        }
        result
    }

    fn finish(self, result: Read) -> F {
        let mut out = F::object([
            ("slots", self.slots),
            ("numbers", self.numbers),
            ("states", F::List(self.states)),
        ]);
        out.assign("variant", self.variant.as_ref());
        match result {
            Err(Failure::Width) => out.put(
                "missing",
                text("The width of the table, or how its columns take it, is not known"),
            ),
            other => out.put("ok", F::Bool(other.is_ok())),
        }
        out
    }
}

fn field<'a>(v: &'a F, key: &str) -> Option<&'a F> {
    v.field(key).filter(|v| !v.has("\0undefined"))
}
fn named<'a>(v: &'a F, rule: &F, key: &str) -> Option<&'a F> {
    field(v, rule.string(key)?)
}
fn get<'a>(v: &'a F, rule: &F, key: &str) -> &'a F {
    named(v, rule, key).unwrap_or(&F::Null)
}
fn args(v: &F) -> &F {
    v.at("arguments")
}
fn items(v: &F) -> &[F] {
    if present(v) { list(v) } else { &[] }
}
fn is_node(v: &F) -> bool {
    v.string("type").is_some()
}
fn entry(v: &F) -> bool {
    is_node(v) || truthy(v.at("control"))
}
fn content(v: &F) -> bool {
    is_node(v) || v.text().is_some()
}
fn one(v: F) -> F {
    F::List(vec![v])
}
fn count(at: usize) -> F {
    F::numeric(at as f64)
}
fn mark(obj: &mut F, k: &str) {
    obj.put(k, count(1))
}
fn numbers(control: &mut F, facts: &F) {
    if !facts.pairs().is_empty() {
        control.put("numbers", merge(control.at("numbers"), facts))
    }
}
fn first<'a>(v: &'a F, keys: &F) -> Option<&'a F> {
    list(keys)
        .iter()
        .filter_map(F::text)
        .find_map(|key| field(v, key))
}

fn path(value: &F) -> Option<&str> {
    let s = value.text()?;
    if let Some((ty, rest)) = s.strip_prefix('\\').and_then(|s| s.split_once('.'))
        && ty.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return Some(rest);
    }
    Some(s)
}
fn at_path<'a>(v: &'a F, path: &str) -> Option<&'a F> {
    path.split('.').try_fold(v, |parent, key| match parent {
        F::List(values) => values.get(key.parse::<usize>().ok()?),
        F::Record(_) | F::Null | F::Text(_) | F::Bool(_) | F::Number(_) => field(parent, key),
    })
}

fn in_width(item: &F, width: &F, side: Option<&str>) -> F {
    let mut declares = item.at("declares").items().to_vec();
    declares.push(pair("width", width.clone()));
    if let Some(side) = side {
        declares.push(pair("display", text("flex")));
        declares.push(pair("justifyContent", text(side)));
    }
    if entry(item) {
        merge(item, &F::object([("declares", F::List(declares))]))
    } else {
        F::object([
            ("type", text("cell")),
            ("declares", F::List(declares)),
            ("children", one(item.clone())),
        ])
    }
}

#[cfg(test)]
mod tests;
