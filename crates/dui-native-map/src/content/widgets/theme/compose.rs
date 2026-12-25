//! Read an adaptive class before looking up its embedded control. Preserve
//! original facts when rewriting their paths for the embedded class.
use super::{F, Tree, has, merge, name, node, text, without, word};
use crate::content::parts::Table;
use std::sync::LazyLock;

static TABLE: LazyLock<serde_json::Result<Table>> = LazyLock::new(Table::load);

fn inner(platform: &str, view: &F) -> Vec<F> {
    let facts = view.at("facts").items();
    if facts.is_empty() {
        return vec![];
    }
    let input = F::object([
        ("platform", text(platform)),
        ("type", text(name(view))),
        (
            "paths",
            F::List(facts.iter().map(|f| f.at("path").clone()).collect()),
        ),
    ]);
    let Ok(table) = TABLE.as_ref() else {
        return vec![];
    };
    table
        .composed(&input)
        .into_iter()
        .map(|(i, path)| {
            let mut fact = facts[i].clone();
            fact.put("path", text(&path));
            fact
        })
        .collect()
}

impl Tree<'_> {
    pub fn composed_arguments(&self, platform: &str, view: &F) -> F {
        let rule = self.lookup(self.rules.at("composes"), name(view));
        let args = view.at("arguments");
        let Some(part) = rule.string("part") else {
            return args.clone();
        };
        let side = rule.at("side");
        let turn = side
            .string("argument")
            .is_some_and(|key| Some(word(args.at(key))) == side.string("turns"));
        let places = rule.at("into").items();
        let Some(key) = places.get(usize::from(turn)).and_then(F::text) else {
            return args.clone();
        };
        let mut own = F::object([]);
        let mut moved = merge(&F::Null, rule.at("with"));
        for (name, value) in args.pairs() {
            let moves = if rule.has("keeps") {
                !has(rule.at("keeps"), name)
            } else {
                has(rule.at("takes"), name)
            };
            if !moves
                && side.string("argument") != Some(name)
                && rule.string("beside") != Some(name)
            {
                own.put(name, value.clone())
            }
            if moves || has(rule.at("shares"), name) {
                moved.put(name, value.clone())
            }
        }
        if let Some(v) = rule.string("beside").and_then(|k| args.field(k))
            && let Some(other) = places.get(usize::from(!turn)).and_then(F::text)
        {
            own.put(other, v.clone())
        }
        let mut control = node(part, moved);
        control.assign("declares", rule.field("declares"));
        let facts = inner(platform, view);
        if !facts.is_empty() {
            control.put("facts", F::List(facts))
        }
        own.put(key, control);
        own
    }
}

/// Adaptive choices used to return through the sorted JSON bridge. Keep
/// that ordering because callers enumerate the selected arguments.
pub(super) fn adapt(rules: &F, node: &F, theme: &F) -> Option<F> {
    let rule = rules.at("types").field(name(node))?;
    let target = word(theme.at(rules.string("by")?));
    if target.is_empty() {
        return None;
    }
    let args = node.at("arguments");
    let mut other = node.clone();
    if !has(rules.at("platforms"), target) {
        other.put(
            "arguments",
            without(args, &[rule.string("only").unwrap_or_default()]),
        );
        return serde_json::from_value(other.to_json()).ok();
    }
    let mut taken = F::object([]);
    let mut read = vec![];
    for (key, from) in rule.at("takes").pairs() {
        let source = from.text()?;
        read.push(source);
        taken.assign(key, args.field(source))
    }
    let size = rule.at("box").at("height");
    read.extend(size.string("by"));
    read.extend(rule.at("drops").items().iter().filter_map(F::text));
    let unread = args
        .pairs()
        .iter()
        .filter(|(key, _)| !read.contains(&key.as_str()))
        .map(|(k, _)| text(k))
        .collect::<Vec<_>>();
    other.put("type", rule.at("type").clone());
    other.put("arguments", taken);
    if !unread.is_empty() {
        other.put("unread", F::List(unread))
    }
    if rule.has("box") {
        let height = size
            .at("of")
            .field(word(args.at(size.string("by")?)))
            .unwrap_or(size.at("else"));
        use super::super::{boxed, pair};
        other = boxed(
            "box",
            vec![
                pair("width", rule.at("box").at("width").clone()),
                pair("height", height.clone()),
                pair("display", text("flex")),
                pair("alignItems", text("center")),
                pair("justifyContent", text("center")),
            ],
            vec![other],
        );
        other.assign("location", node.field("location"))
    }
    serde_json::from_value(other.to_json()).ok()
}
