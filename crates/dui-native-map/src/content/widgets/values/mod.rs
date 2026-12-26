//! Common native content rules. A failed action can still have written
//! earlier facts (for example, the first recognized names in a list of marks).
//! Return those writes in encounter order alongside the action's answer.
use super::{F, last, list, node, pair, placement, text, word};
use crate::{
    content::{arguments::truthy, bindings},
    foundation::number::js_text,
};
use serde::{Deserialize, Serialize};

mod children;
mod choices;
mod slots;
mod styles;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Children,
    Replaces,
    Paragraph,
    Overlay,
    StandsIn,
    Behind,
    BarAt,
    Glyph,
    Pick,
    Number,
    Keyword,
    Styles,
    Color,
    Icons,
    Pages,
    Only,
    Through,
    Shows,
    Marks,
    Exceeds,
    Stands,
    Places,
    Slot,
    State,
    Equals,
    Range,
    Amount,
    Length,
    Entries,
    Chosen,
}

struct Input<'a> {
    rule: &'a F,
    given: &'a F,
    value: &'a F,
    prior: &'a F,
}

impl<'a> Input<'a> {
    fn arg(&self, name: &str) -> Option<&'a F> {
        defined(self.given, self.rule.string(name)?)
    }
}

// A list used as a property key joins its members, with an empty
// field for null. Only a string input is a qualified SDK name.
fn key(v: &F) -> String {
    match v {
        F::List(values) => values
            .iter()
            .map(|item| {
                if *item == F::Null {
                    String::new()
                } else {
                    key(item)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        F::Number(number) => js_text(number.value),
        F::Text(_) | F::Record(_) | F::Bool(_) | F::Null => bindings::key(v),
    }
}

fn short_name(v: &F) -> String {
    v.text().map_or_else(|| key(v), |s| last(s).to_owned())
}

fn defined<'a>(v: &'a F, k: &str) -> Option<&'a F> {
    v.field(k).filter(|n| !n.has("\0undefined"))
}
fn present(v: &&F) -> bool {
    **v != F::Null
}
fn yes(v: &F, k: &str) -> bool {
    v.at(k) == &F::Bool(true)
}
fn index(i: usize) -> F {
    F::numeric(i as f64)
}
fn integer(v: &F) -> Option<f64> {
    v.number().filter(|n| n.fract() == 0.)
}
// Per counted slot, one scalar can generate thousands of nested control
// records in Wasm and again in the host. Bound this amplification before
// allocation. 4096 allows at most 8192 new part and control records per slot.
// This is a tool budget, not an SDK limit. Reject the whole write on overflow.
const MAX_SLOT_ITEMS: usize = 4096;
fn expansion_count(value: &F) -> Option<usize> {
    let n = integer(value)?;
    (0.0..=MAX_SLOT_ITEMS as f64)
        .contains(&n)
        .then_some(n as usize)
}

fn same(a: &F, b: &F) -> bool {
    !matches!(a, F::Record(_) | F::List(_)) && a == b
}
fn class(v: &F) -> Option<&str> {
    v.string("type")
}
fn items(value: &F) -> Option<Vec<F>> {
    list(value)
        .iter()
        .filter(present)
        .map(|v| {
            if let Some(n) = v.number() {
                return Some(text(&js_text(n)));
            }
            (v.text().is_some() || class(v).is_some() || truthy(v.at("control"))).then(|| v.clone())
        })
        .collect()
}
fn part(item: F, kind: &F, states: Vec<F>) -> F {
    let mut control = if kind.text().is_some() {
        F::object([("kind", kind.clone())])
    } else {
        kind.clone()
    };
    if !states.is_empty() {
        control.put("state", F::List(states))
    }
    F::object([("control", control), ("content", F::List(vec![item]))])
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Writes {
    children: Vec<F>,
    first: Vec<F>,
    style: Vec<F>,
    states: Vec<F>,
    slots: Vec<(String, Vec<F>)>,
    numbers: F,
    fields: F,
    reset_children: bool,
    reset_slot: Option<String>,
    replaced: Option<String>,
    answer: Option<F>,
}

impl Writes {
    fn new() -> Self {
        Self {
            children: vec![],
            first: vec![],
            style: vec![],
            states: vec![],
            slots: vec![],
            numbers: F::object([]),
            fields: F::object([]),
            reset_children: false,
            reset_slot: None,
            replaced: None,
            answer: None,
        }
    }
    fn put(&mut self, k: &str, items: Vec<F>) {
        if let Some((_, values)) = self.slots.iter_mut().find(|(name, _)| name == k) {
            values.extend(items)
        } else {
            self.slots.push((k.to_owned(), items))
        }
    }
    fn replace(&mut self, k: &str) {
        self.reset_slot = Some(k.to_owned());
        self.replaced = Some(k.to_owned());
    }
}

impl Action {
    pub fn read(self, v: &F) -> Writes {
        let input = Input {
            rule: v.at("rule"),
            given: v.at("arguments"),
            value: v.at("value"),
            prior: v.at("prior"),
        };
        let mut out = Writes::new();
        if self.apply(&input, &mut out).is_none() {
            out.answer = Some(F::Bool(false))
        }
        out
    }

    fn apply(self, i: &Input<'_>, out: &mut Writes) -> Option<()> {
        use Action::*;
        match self {
            Children => children::append(i, out),
            Replaces => {
                out.children = items(i.value)?;
                out.reset_children = true;
                Some(())
            }
            Paragraph => children::paragraph(i, out),
            Overlay => children::overlay(i, out),
            Behind => children::behind(i, out),
            BarAt => children::bar(i, out),
            StandsIn => children::position(i, out),
            Glyph => styles::glyph(i, out),
            Pick => {
                if *i.value != F::Null {
                    integer(i.value)?;
                }
                out.fields.put("pick", i.value.clone());
                Some(())
            }
            Number => styles::number(i, out),
            Keyword => styles::keyword(i, out),
            Styles => styles::multiple(i, out),
            Color => styles::color(i, out),
            Icons => choices::icons(i, out),
            Pages => choices::pages(i, out),
            Only => i
                .rule
                .at("only")
                .items()
                .iter()
                .any(|v| same(v, i.value))
                .then_some(()),
            Through => list(i.rule.at("through"))
                .iter()
                .filter_map(F::text)
                .any(|k| defined(i.given, k).is_some())
                .then_some(()),
            Shows => slots::shows(i, out),
            Marks => styles::marks(i, out),
            Exceeds => {
                if i.value.number()? > i.arg("exceeds")?.number()? {
                    styles::mark(i.rule.at("mark"), out)?
                }
                Some(())
            }
            Stands => slots::stands(i, out),
            Places => slots::places(i, out),
            Slot => slots::slot(i, out),
            State => styles::state(i, out),
            Equals => {
                if i.arg("equals").is_some_and(|v| same(i.value, v)) {
                    out.states.push(i.rule.at("is").clone())
                }
                Some(())
            }
            Range => styles::range(i, out),
            Amount => styles::amount(i, out),
            Length => choices::length(i, out),
            Entries => choices::entries(i, out),
            Chosen => choices::chosen(i, out),
        }
    }
}

#[cfg(test)]
mod tests;
