//! Select the declarations that paint a control, its parts and its items.
//! Inputs keep their indices so tools can convert the original SDK objects.
use super::F;
use serde::Serialize;
use std::collections::BTreeMap;

mod paint;
mod state;
pub use state::{children, shown};

pub struct Table(F);

fn short(path: &str) -> &str {
    let class = path.rsplit_once('.').map_or("", |(class, _)| class);
    class.rfind('.').map_or(path, |i| &path[i + 1..])
}

fn includes(list: &F, name: &str) -> bool {
    list.items().iter().any(|s| s.text() == Some(name))
}

#[derive(Default, Serialize)]
pub struct Split {
    pub facts: Vec<usize>,
    pub told: Vec<usize>,
    pub rest: Vec<usize>,
    pub numbers: BTreeMap<String, f64>,
}

impl Table {
    pub fn load() -> serde_json::Result<Self> {
        serde_json::from_str(include_str!(
            "../../../../../rules/input/control-parts.v1.json"
        ))
        .map(Self)
    }

    fn platform(&self, node: &F) -> &F {
        self.0
            .at("platforms")
            .at(node.string("platform").unwrap_or_default())
    }

    fn rules(&self, node: &F) -> Option<&F> {
        self.platform(node).at("kinds").field(node.string("kind")?)
    }

    pub fn split(&self, node: &F) -> Split {
        let rules = self.rules(node).unwrap_or(&F::Null);
        let mut result = Split::default();
        let facts = node.at("facts").items();
        let mut used = vec![false; facts.len()];
        // Size precedence follows table order, also for two paths writing one number.
        for (key, rule) in rules.at("sizes").pairs() {
            for (i, fact) in facts.iter().enumerate() {
                if short(fact.string("path").unwrap_or_default()) != key {
                    continue;
                }
                let value = fact.at("value");
                if let Some(size) = value.at("value").number().or_else(|| value.number()) {
                    used[i] = true;
                    if let Some(name) = rule.string("number")
                        && state::holds(rule, node.at("state"), None)
                    {
                        result.numbers.insert(name.into(), size);
                    }
                }
            }
        }
        for (i, fact) in facts.iter().enumerate().filter(|(i, _)| !used[*i]) {
            result.facts.push(i);
            let path = short(fact.string("path").unwrap_or_default());
            if rules.at("inputs").has(path) {
                result.told.push(i)
            } else {
                result.rest.push(i)
            }
        }
        result
    }

    /// Map only inputs of the embedded class. The others stay on the parent.
    pub fn composed(&self, node: &F) -> BTreeMap<usize, String> {
        let class = node.string("type").unwrap_or_default();
        let class = class.strip_suffix(".adaptive").unwrap_or(class);
        let rule = self.platform(node).at("composed").at(class);
        node.at("paths")
            .items()
            .iter()
            .enumerate()
            .filter_map(|(i, path)| {
                let (owner, name) = path.text()?.rsplit_once('.')?;
                if owner != class {
                    return None;
                }
                let target = if includes(rule.at("inputs"), name) {
                    name
                } else {
                    rule.at("renamed").string(name)?
                };
                Some((i, format!("{}.{target}", rule.string("into")?)))
            })
            .collect()
    }

    /// The caller supplies bundle membership and converts each selected input once,
    /// even when every child of a segmented control uses its own state.
    pub fn select(&self, node: &F, bundled: &[bool]) -> Option<Vec<usize>> {
        let inputs = self.rules(node)?.at("inputs");
        Some(
            node.at("facts")
                .items()
                .iter()
                .enumerate()
                .filter_map(|(i, fact)| {
                    (inputs.has(short(fact.string("path")?)) || bundled.get(i) == Some(&true))
                        .then_some(i)
                })
                .collect(),
        )
    }

    pub fn apply(&self, node: &F) -> Option<Applied> {
        let rules = self.rules(node)?;
        let mut parent = Painter::new(self, rules, node, false);
        let mut items = BTreeMap::new();
        parent.read(node);
        if let Some(kind) = rules.at("items").string("kind") {
            for (i, child) in node.at("children").items().iter().enumerate() {
                if child.string("kind") != Some(kind) {
                    continue;
                }
                let mut states = child.at("state").items().to_vec();
                if includes(node.at("states"), "disabled") {
                    states.push(F::Text("disabled".into()))
                }
                let mut item = child.clone();
                item.put("states", F::List(states));
                item.put(
                    "numbers",
                    super::overlay(node.at("numbers"), child.at("numbers")),
                );
                let mut painter = Painter::new(self, rules, &item, true);
                painter.read(node);
                if !painter.parts.is_empty() {
                    items.insert(i, painter.finish());
                }
            }
        }
        Some(Applied {
            open: std::mem::take(&mut parent.open),
            parts: parent.finish(),
            items,
        })
    }
}

#[derive(Serialize)]
pub struct Applied {
    pub parts: Vec<Part>,
    pub open: Vec<F>,
    pub items: BTreeMap<usize, Vec<Part>>,
}

#[derive(Serialize)]
pub struct Part {
    part: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    state: Vec<String>,
    style: Vec<F>,
}

struct Painter<'a> {
    table: &'a Table,
    rules: &'a F,
    control: &'a F,
    item: bool,
    parts: Vec<(i32, usize, Part)>,
    open: Vec<F>,
}

impl<'a> Painter<'a> {
    fn new(table: &'a Table, rules: &'a F, control: &'a F, item: bool) -> Self {
        Self {
            table,
            rules,
            control,
            item,
            parts: vec![],
            open: vec![],
        }
    }

    fn finish(mut self) -> Vec<Part> {
        self.parts
            .sort_by_key(|(level, index, part)| (*level, *index, part.state.len()));
        self.parts.into_iter().map(|(_, _, part)| part).collect()
    }

    fn wanted(&self, name: &str) -> bool {
        self.item == includes(self.rules.at("items").at("parts"), name)
    }

    fn read(&mut self, node: &F) {
        let platform = self.table.platform(node);
        for (index, fact) in node.at("facts").items().iter().enumerate() {
            let path = fact.string("path").unwrap_or_default();
            let name = short(path);
            let told = self.rules.at("inputs").has(name);
            let converted = fact.at("converted");
            let mut whole = F::object([]);
            for key in ["style", "unresolvedStyle"] {
                whole.put(key, F::List(converted.at(key).items().to_vec()));
            }
            whole.assign("state", fact.field("state"));
            let has_whole = told
                && ["style", "unresolvedStyle"]
                    .iter()
                    .any(|k| !whole.at(k).items().is_empty());
            let parts = converted
                .at("parts")
                .items()
                .iter()
                .filter(|p| told || p.has("on"));
            for one in has_whole.then_some(&whole).into_iter().chain(parts) {
                let (table, key) = if told {
                    (self.rules.at("inputs"), name)
                } else {
                    (self.rules.at("names"), one.string("on").unwrap_or_default())
                };
                let specific = one
                    .string("state")
                    .and_then(|s| table.field(&format!("{key} ({s})")));
                let rule = specific.or_else(|| table.field(key));
                let input = Input {
                    platform,
                    index,
                    path,
                    one,
                    specific: specific.is_some(),
                    fixed: fact.has("state"),
                };
                if let Some(list) = rule.filter(|r| r.items().first().is_some_and(F::is_object)) {
                    for entry in list.items() {
                        self.route(&input, entry, entry.field("to"))
                    }
                } else {
                    self.route(&input, &F::Null, rule)
                }
            }
        }
    }

    fn route(&mut self, input: &Input, rule: &F, to: Option<&F>) {
        let one = input.one;
        let item_state = one.string("state").filter(|_| !input.specific);
        let state = rule
            .string("state")
            .or(item_state)
            .filter(|s| !s.is_empty());
        let targets = to
            .into_iter()
            .flat_map(F::items)
            .filter_map(F::text)
            .map(paint::Target::read)
            .filter(|t| self.wanted(t.name))
            .collect::<Vec<_>>();
        let problems = one.at("unresolvedStyle");
        let mut unresolved = F::object([("unresolvedStyle", problems.clone())]);
        unresolved.assign("on", one.field("on"));
        if to.is_some() && targets.is_empty() {
            if !problems.items().is_empty() {
                self.open.push(unresolved)
            }
            return;
        }
        let kind = self.control.string("kind").unwrap_or_default();
        let waits = self.table.waits(state, self.control.at("states"));
        let open = to.is_none()
            || waits == state::Wait::Unknown
            || (state.is_some()
                && !self.rules.has("items")
                && includes(self.table.0.at("itemized"), kind));
        if (waits == state::Wait::Off && !(open && self.table.item_state(kind, one)))
            || ((input.specific || !input.fixed)
                && !state::holds(rule, self.control.at("states"), Some(self.control)))
        {
            return;
        }
        if open {
            self.open.push(one.clone());
            return;
        }
        if !problems.items().is_empty() {
            unresolved.assign("state", one.field("state"));
            self.open.push(unresolved)
        }
        let state::Wait::For(state) = waits else {
            return;
        };
        let level = rule
            .at("level")
            .number()
            .map_or_else(|| self.table.level(input, item_state), |n| n as i32);
        let style = paint::whole(input);
        for target in targets {
            let icon = includes(self.control.at("icons"), target.name);
            if target.icon.is_some_and(|expected| icon != expected) {
                continue;
            }
            let style = target.dress(&style, rule);
            if !style.is_empty() {
                self.parts.push((
                    level,
                    input.index,
                    Part {
                        part: target.name.into(),
                        state: state.clone(),
                        style,
                    },
                ))
            }
        }
    }
}

struct Input<'a> {
    platform: &'a F,
    index: usize,
    path: &'a str,
    one: &'a F,
    specific: bool,
    fixed: bool,
}
