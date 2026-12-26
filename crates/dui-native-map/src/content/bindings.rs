//! Interpret the binding of a control in three stages. Class arguments decide
//! the kind, ordinary arguments fill it, and overrides win wherever written.
use super::{Catalog, F, overlay};
use dui_core::source_model::ControlState;
use std::collections::BTreeMap;

pub(super) fn key(value: &F) -> String {
    match value {
        F::Bool(b) => b.to_string(),
        F::Number(n) => n.value.to_string(),
        F::Text(s) => s.clone(),
        F::Null => "null".into(),
        F::List(values) => values.iter().map(key).collect::<Vec<_>>().join(","),
        F::Record(_) => "[object Object]".into(),
    }
}

pub(super) fn last(word: &str) -> &str {
    word.rsplit('.').next().unwrap_or(word)
}

fn word<'a>(table: &'a F, value: &F) -> Option<&'a F> {
    let name = key(value);
    table
        .field(&name)
        .or_else(|| table.field(last(&name)))
        .or_else(|| (value == &F::Null).then_some(&F::Null))
}

pub(super) fn list(value: &F) -> &[F] {
    if matches!(value, F::List(_)) {
        value.items()
    } else {
        std::slice::from_ref(value)
    }
}

fn js_type(v: &F) -> &'static str {
    match v {
        F::Null => "null",
        F::Number(_) => "number",
        F::Text(_) => "string",
        F::Bool(_) => "boolean",
        F::Record(_) | F::List(_) => "object",
    }
}

fn states(mut values: Vec<F>) -> F {
    values.sort_by_key(|s| s.text().and_then(ControlState::named));
    values.dedup();
    F::List(values)
}

pub fn with_facts(control: &F, facts: &[F]) -> F {
    let mut out = control.clone();
    let mut state = control.at("state").items().to_vec();
    let mut numbers = F::Record(control.at("numbers").pairs().to_vec());
    if let Some(variant) = facts.iter().find_map(|f| f.string("variant")) {
        out.put("variant", F::Text(variant.into()));
    }
    for fact in facts {
        state.extend_from_slice(fact.at("states").items());
        for (key, v) in fact.at("numbers").pairs() {
            numbers.put(key, v.clone())
        }
    }
    if !state.is_empty() {
        out.put("state", states(state))
    }
    if !numbers.pairs().is_empty() {
        out.put("numbers", numbers)
    }
    out
}

pub fn entry(rule: &F, parent: &F) -> F {
    let mut out = rule.clone();
    out.assign("inside", None);
    out.assign("follows", None);
    if let Some(kind) = parent
        .string("kind")
        .and_then(|k| rule.at("inside").field(k))
    {
        out.put("kind", kind.clone());
    }
    if rule.at("follows").items().contains(parent.at("variant")) {
        out.assign("variant", parent.field("variant"));
    }
    out
}

impl Catalog {
    fn binding(&self, node: &F) -> Option<(&F, &F)> {
        self.binding_for(node.string("platform")?, node)
    }

    pub(super) fn binding_for(&self, platform: &str, node: &F) -> Option<(&F, &F)> {
        let index = self.index.get(platform)?;
        let name = index.aliases.get(node.string("type")?)?;
        Some((index.bindings.get(name)?, &index.shared))
    }

    pub fn styled_kind(&self, node: &F) -> Option<&str> {
        self.style_for(node.string("platform")?, node)
    }

    pub(super) fn style_for(&self, platform: &str, node: &F) -> Option<&str> {
        let (binding, _) = self.binding_for(platform, node)?;
        binding
            .at("arguments")
            .pairs()
            .iter()
            .find_map(|(key, rule)| {
                let table = rule
                    .field("kindWhen")?
                    .is_object()
                    .then(|| rule.at("kindWhen"))?;
                word(table, node.at("arguments").field(key)?)?.text()
            })
    }

    pub fn control(&self, node: &F) -> Option<F> {
        let (binding, shared) = self.binding(node)?;
        let given = node.at("arguments");
        let rules = binding.at("arguments");
        let style = node
            .string("style")
            .map_or(&F::Null, |s| binding.at("styles").at(s));
        let mut control = F::object([
            ("kind", binding.at("kind").clone()),
            ("look", binding.at("look").clone()),
        ]);
        for name in ["variant", "size"] {
            control.assign(name, style.field(name).or_else(|| binding.field(name)));
        }
        control.assign(
            "kind",
            style.field("kind").or_else(|| binding.field("kind")),
        );
        let mut result = Read {
            control,
            slots: F::object([]),
            hidden: vec![],
            state: binding.at("state").items().to_vec(),
            numbers: binding.at("numbers").pairs().iter().cloned().collect(),
            given,
        };
        let decides = |r: &F| r.has("kindWhen") || r.has("kind");
        let mut names = rules
            .pairs()
            .iter()
            .filter(|(k, r)| decides(r) && given.has(k))
            .map(|(k, _)| k)
            .collect::<Vec<_>>();
        for over in [false, true] {
            names.extend(
                given
                    .pairs()
                    .iter()
                    .filter(|(k, _)| {
                        let r = rules.at(k);
                        !decides(r) && (r.at("over") == &F::Bool(true)) == over
                    })
                    .map(|(k, _)| k),
            );
        }
        let mut unresolved = Vec::new();
        for name in names {
            let rule = rules.field(name).or_else(|| shared.field(name));
            if !rule.is_some_and(|r| *r == F::Null || result.read(r, given.at(name))) {
                unresolved.push(F::Text(name.clone()))
            }
        }
        for (key, rule) in binding.at("absent").pairs() {
            if given.has(key) {
                continue;
            }
            if let Some(v) = rule.field("kind") {
                result.control.put("kind", v.clone())
            }
            if !result.control.has("variant") {
                result.control.assign("variant", rule.field("variant"))
            }
            if let Some(v) = rule.field("state") {
                result.state.push(v.clone())
            }
            if let Some(k) = rule.string("number") {
                result.mark(k)
            }
        }
        Some(result.finish(unresolved))
    }
}

struct Read<'a> {
    control: F,
    slots: F,
    hidden: Vec<F>,
    state: Vec<F>,
    numbers: BTreeMap<String, F>,
    given: &'a F,
}

impl Read<'_> {
    fn finish(mut self, unresolved: Vec<F>) -> F {
        if let Some(size) = self.control.field("size").cloned() {
            self.control.assign("size", None);
            self.control.put("size", size);
        }
        if !self.state.is_empty() {
            self.control.put("state", states(self.state))
        }
        if !self.numbers.is_empty() {
            self.control
                .put("numbers", F::Record(self.numbers.into_iter().collect()))
        }
        F::object([
            ("control", self.control),
            ("slots", self.slots),
            ("hidden", F::List(self.hidden)),
            ("unresolved", F::List(unresolved)),
        ])
    }

    fn mark(&mut self, name: &str) {
        self.numbers.insert(name.into(), F::numeric(1.));
    }

    fn put(&mut self, key: &str, items: &[F]) {
        let mut slot = self.slots.at(key).items().to_vec();
        slot.extend_from_slice(items);
        self.slots.put(key, F::List(slot));
    }

    fn read(&mut self, rule: &F, v: &F) -> bool {
        let other = rule.string("per").map(|k| key(self.given.at(k)));
        let local = other
            .as_deref()
            .map(|name| overlay(rule, rule.at("of").at(last(name))));
        let rule = local.as_ref().unwrap_or(rule);
        if let Some(by) = rule.string("by") {
            let branch = if by == "type" {
                js_type(v)
            } else {
                self.control.string("kind").unwrap_or_default()
            };
            // A null branch defers to the default. A null default leaves
            // the argument unresolved, unlike a top-level ignored input.
            return rule
                .field(branch)
                .filter(|r| r.is_object())
                .or_else(|| rule.field("default"))
                .is_some_and(|r| r.is_object() && self.read(r, v));
        }
        if let Some(parts) = rule.field("parts")
            && v.string("type").is_some()
        {
            return self.read(rule, v.at("type"))
                && v.at("arguments")
                    .pairs()
                    .iter()
                    .all(|(k, item)| parts.field(k).is_some_and(|r| self.read(r, item)));
        }
        if let Some(k) = rule.field("kind") {
            self.control.put("kind", k.clone())
        }
        let chosen = rule.field("kindWhen").and_then(|table| {
            if table.text().is_some() {
                if matches!(v, F::Null | F::Bool(false)) {
                    Some(&F::Null)
                } else {
                    Some(table)
                }
            } else {
                word(table, v)
            }
        });
        if let Some(k) = chosen.and_then(F::text) {
            self.control.put("kind", F::Text(k.into()))
        }
        if let Some(map) = rule.field("hides") {
            match word(map, v) {
                None => return false,
                Some(F::Null) => (),
                Some(names) => self.hidden.extend_from_slice(list(names)),
            }
        }
        if let Some(slot) = rule.string("slot") {
            if matches!(v, F::Null) {
                return true;
            }
            if !list(v)
                .iter()
                .all(|item| item.text().is_some() || item.string("type").is_some())
            {
                return false;
            }
            self.put(slot, list(v));
            if let Some(state) = rule.field("state") {
                self.state.push(state.clone())
            }
        } else if let Some(state) = rule.field("state") {
            if !matches!(v, F::Bool(_)) {
                return false;
            }
            if v == rule.field("when").unwrap_or(&F::Bool(true)) {
                self.state.push(state.clone())
            }
        } else if let Some(state) = rule.field("present") {
            if matches!(v, F::Null) {
                self.state.push(state.clone())
            }
        } else if let Some(map) = rule.field("states") {
            let Some(state) = word(map, v) else {
                return false;
            };
            if state.text().is_some() {
                self.state.push(state.clone())
            }
        } else {
            return self.attribute(rule, v, chosen);
        }
        true
    }

    fn attribute(&mut self, rule: &F, v: &F, chosen: Option<&F>) -> bool {
        if let Some(k) = rule.string("number") {
            if v.number().is_none() {
                return false;
            }
            self.numbers.insert(k.into(), v.clone());
        } else if let Some(map) = rule.field("variant") {
            if let Some(name) = word(rule.at("numberWhen"), v).and_then(F::text) {
                self.mark(name)
            }
            let mut variant = None;
            for item in list(v) {
                match word(map, item) {
                    Some(name) if name.text().is_some() => variant = Some(name),
                    None if !rule.has("others") => return chosen.and_then(F::text).is_some(),
                    None | Some(_) => (),
                }
            }
            if let Some(name) = variant {
                self.control.put("variant", name.clone())
            }
        } else if let Some(map) = rule.field("numberWhen") {
            if let [F::Text(k), value] = map.items() {
                if value == v {
                    self.mark(k)
                }
            } else if let Some(name) = word(map, v) {
                if let Some(k) = name.text() {
                    self.mark(k)
                }
            } else {
                return false;
            }
        } else if let Some(range) = rule.field("range") {
            let args = v.at("arguments");
            let ends = if v.string("type").is_some() {
                [args.at("start"), args.at("end")]
            } else if let [a, b] = v.items() {
                [a, b]
            } else {
                return false;
            };
            if !ends.iter().all(|v| v.number().is_some()) {
                return false;
            }
            for (k, value) in range.items().iter().filter_map(F::text).zip(ends) {
                self.numbers.insert(k.into(), value.clone());
            }
        } else if rule.has("usual") || rule.has("fields") || rule.has("named") {
            return self.read_numbers(rule, v);
        } else if let Some(variant) = rule.field("variantWhen") {
            if v == &F::Bool(true) {
                self.control.put("variant", variant.clone())
            }
        } else if let Some(map) = rule.field("size") {
            let Some(size) = word(map, v) else {
                return false;
            };
            if size.text().is_some() {
                self.control.put("size", size.clone())
            }
        } else if let Some(action) = rule.field("action") {
            let Some(title) = v.text() else { return false };
            if !title.is_empty() {
                let mut button = F::object([
                    ("kind", F::Text("button".into())),
                    ("look", self.control.at("look").clone()),
                ]);
                if action.text().is_some() {
                    button.put("variant", action.clone())
                }
                self.put(
                    "actions",
                    &[F::object([
                        ("control", button),
                        ("content", F::List(vec![v.clone()])),
                    ])],
                );
            }
        } else if rule.has("kindWhen") && chosen.is_none() {
            return false;
        }
        true
    }

    fn read_numbers(&mut self, rule: &F, v: &F) -> bool {
        let name = if v.string("type").is_some() {
            v.at("type")
        } else {
            v
        };
        let fields = rule.at("fields");
        let args = v.at("arguments").pairs();
        if !args
            .iter()
            .all(|(k, n)| fields.string(k).is_some() && n.number().is_some())
        {
            return false;
        }
        let table = rule.field("usual").unwrap_or(rule.at("named"));
        let base = word(table, name);
        if base.is_none() && args.is_empty() {
            return false;
        }
        for (k, n) in base.unwrap_or(&F::Null).pairs() {
            if !rule.has("usual") || !self.numbers.contains_key(k) {
                self.numbers.insert(k.clone(), n.clone());
            }
        }
        for (k, n) in args {
            if let Some(key) = fields.string(k) {
                self.numbers.insert(key.into(), n.clone());
            }
        }
        true
    }
}
