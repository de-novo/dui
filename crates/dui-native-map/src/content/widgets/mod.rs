//! Apply setters and view modifiers to an ordered, resolved widget tree.
//! Class lookup and rule inheritance are shared with the argument readers.
use super::{
    Catalog, F,
    bindings::{last, list},
    overlay as merge,
};

mod anchors;
pub mod apple;
mod bars;
pub mod calendar;
mod calls;
mod carousel;
mod cells;
mod device;
mod drawers;
pub mod keylines;
pub mod layout;
mod lazy;
mod lists;
mod models;
mod modifiers;
mod overflow;
pub mod panes;
pub mod placement;
mod routes;
mod step;
pub use step::{Step, Widget};
pub mod selection;
pub mod theme;
mod tips;
mod windows;

fn reported(mut view: F, message: String) -> F {
    view.put("unknown", F::Text(message));
    view
}

fn text(s: &str) -> F {
    F::Text(s.to_owned())
}

fn pair(k: &str, v: F) -> F {
    F::List(vec![text(k), v])
}

fn node(kind: &str, args: F) -> F {
    F::object([("type", text(kind)), ("arguments", args)])
}

fn boxed(kind: &str, declares: Vec<F>, children: Vec<F>) -> F {
    F::object([
        ("type", text(kind)),
        ("declares", F::List(declares)),
        ("children", F::List(children)),
    ])
}

fn has(array: &F, key: &str) -> bool {
    array.items().iter().any(|v| v.text() == Some(key))
}

fn without(obj: &F, names: &[&str]) -> F {
    F::Record(
        obj.pairs()
            .iter()
            .filter(|(k, _)| !names.contains(&k.as_str()))
            .cloned()
            .collect(),
    )
}

fn pushed(obj: &mut F, name: &str, value: F) {
    let mut items = obj.at(name).items().to_vec();
    items.push(value);
    obj.put(name, F::List(items))
}

fn name(obj: &F) -> &str {
    obj.string("type").unwrap_or_default()
}

fn word(v: &F) -> &str {
    v.text().map(last).unwrap_or_default()
}

fn with_args(node: &F, args: F) -> F {
    let mut changed = node.clone();
    changed.put("arguments", args);
    changed
}

fn take(gives: &F, given: &F) -> F {
    let mut result = F::object([]);
    for (k, v) in given.pairs() {
        if let Some(target) = gives.string(k) {
            result.put(target, v.clone())
        }
    }
    result
}

fn mapped(value: &F, change: &mut impl FnMut(&F) -> F) -> F {
    match value {
        F::List(items) => F::List(items.iter().map(|item| mapped(item, change)).collect()),
        F::Record(_) if value.has("type") || value.has("control") => change(value),
        F::Record(_) | F::Null | F::Number(_) | F::Text(_) | F::Bool(_) => value.clone(),
    }
}

fn arguments(args: &F, change: &mut impl FnMut(&F) -> F) -> F {
    F::Record(
        args.pairs()
            .iter()
            .map(|(k, v)| (k.clone(), mapped(v, change)))
            .collect(),
    )
}

fn tell(target: &mut F, facts: Vec<F>) -> Vec<F> {
    let mut args = target.at("arguments").clone();
    let mut rest = vec![];
    for fact in facts.iter().filter(|f| !f.has("belongs")) {
        args = merge(fact.at("arguments"), &args);
    }
    for fact in facts.into_iter().filter(|f| f.has("belongs")) {
        let label = fact.string("belongs").unwrap_or_default();
        let child = args.at(label);
        if child.string("type").is_some() {
            args.put(
                label,
                with_args(child, merge(fact.at("arguments"), child.at("arguments"))),
            )
        } else {
            rest.push(fact)
        }
    }
    if args.is_object() {
        target.put("arguments", args)
    }
    rest
}

fn collect_for(waiting: &mut Vec<F>, from: usize, kind: Option<&str>) -> Vec<F> {
    let (mine, others): (Vec<_>, Vec<_>) = waiting
        .drain(from..)
        .partition(|fact| fact.string("on") == kind);
    waiting.extend(others);
    mine
}

pub struct Tree<'a> {
    rules: &'a F,
    index: Option<&'a super::Index>,
}

impl Catalog {
    pub fn tree(&self, platform: &str) -> Tree<'_> {
        Tree {
            rules: self.tables.get(platform).unwrap_or(&F::Null),
            index: self.index.get(platform),
        }
    }
}

impl Tree<'_> {
    pub(super) fn kind(&self, class: &str) -> Option<&str> {
        let index = self.index?;
        index
            .bindings
            .get(index.aliases.get(class)?)?
            .string("kind")
    }

    fn inner(&self, view: &F, columns: &F, waiting: &mut Vec<F>) -> F {
        let (changed, up) = self.visit(view);
        let from = waiting.len();
        waiting.extend(up);
        if let Some(kind) = columns.string("on") {
            let mine = collect_for(waiting, from, Some(kind));
            if !mine.is_empty() {
                let mut page = node(
                    columns.string("type").unwrap_or_default(),
                    F::object([(columns.string("as").unwrap_or_default(), changed)]),
                );
                waiting.extend(tell(&mut page, mine));
                return page;
            }
        }
        changed
    }

    fn visit(&self, view: &F) -> (F, Vec<F>) {
        let mut waiting = vec![];
        let rules = self.rules.at("types").at(name(view));
        let columns = rules.at("$columns");
        let inner = |v: &F, w: &mut Vec<F>| self.inner(v, columns, w);
        let mut inside = view.clone();
        if let Some(args) = view.field("arguments") {
            inside.put(
                "arguments",
                arguments(args, &mut |v| inner(v, &mut waiting)),
            );
        }
        for key in ["modifiers", "calls"] {
            if !view.has(key) {
                continue;
            }
            let mut changes = Vec::new();
            for item in view.at(key).items() {
                let from = waiting.len();
                let mut made = without(item, &["arguments"]);
                made.put(
                    "arguments",
                    arguments(item.at("arguments"), &mut |v| inner(v, &mut waiting)),
                );
                if key == "modifiers"
                    && let Some(class) = self.modifier(item).string("makes")
                {
                    let said = collect_for(&mut waiting, from, self.kind(class));
                    if !said.is_empty() {
                        made.put("said", F::List(said))
                    }
                }
                changes.push(made);
            }
            inside.put(key, F::List(changes));
        }
        for key in ["children", "content"] {
            if let Some(items) = view.field(key) {
                inside.put(key, mapped(items, &mut |v| inner(v, &mut waiting)))
            }
        }
        let (mut made, mut up) = self.modify(self.setters(&inside));
        if let Some(search) = rules.field("$searched") {
            up.append(&mut waiting);
            panes::search(&mut made, &mut up, search);
        }
        let mine = collect_for(&mut waiting, 0, self.kind(name(view)));
        waiting.extend(tell(&mut made, mine));
        waiting.append(&mut up);
        if made.at("unread").items().is_empty() {
            made.assign("unread", None)
        }
        (tips::apply(&made, self.rules.at("tooltips")), waiting)
    }

    pub fn settled(&self, root: &F) -> F {
        let (mut result, up) = self.visit(root);
        for fact in up {
            pushed(&mut result, "unread", fact.at("name").clone())
        }
        result
    }
}

pub use modifiers::style_word;

impl Tree<'_> {
    pub fn arrange(&self, item: F, theme: &F) -> F {
        let anchored = self.anchor(item, theme);
        let moved = self.moved_bar(&anchored).unwrap_or(anchored);
        self.with_start(&moved).unwrap_or(moved)
    }

    pub fn children(&self, item: &F, items: &[F], style: &F) -> (Vec<F>, Option<F>, Vec<F>) {
        let (children, padding) = self
            .lazy(item, items, style)
            .unwrap_or_else(|| (items.to_vec(), None));
        (children, padding, bars::slide(item, style))
    }
}
