//! Plan one element at a time. The source key is a host equality class,
//! not a source location. Return indices into the two original fact lists.
use super::*;
use crate::inputs::{INPUTS, sdk};
use std::collections::BTreeMap;

struct Source<'a> {
    input: &'a str,
    name: String,
    fact: &'a F,
}
impl<'a> Source<'a> {
    fn read(v: &'a F) -> Option<Self> {
        let input = v.string("input")?;
        let name = INPUTS.as_ref().ok()?.lookup(input).2;
        Some(Self {
            input,
            name,
            fact: v,
        })
    }
    fn shadow(&self) -> bool {
        catalog::lookup(&self.name).is_some_and(|r| {
            r.kind.as_deref() == Some("layerShadow")
                || r.property.as_deref() == Some("shadowOutline")
        })
    }
    fn visible(&self) -> bool {
        !yes(self.fact, "absent")
            || catalog::lookup(&self.name)
                .is_some_and(|r| r.rest.get("nullResets") == Some(&F::Bool(true)))
    }
}
fn sources(values: &F) -> Option<Vec<Source<'_>>> {
    values.items().iter().map(Source::read).collect()
}
fn siblings(entries: &[Source<'_>]) -> Option<F> {
    let mut result = Vec::new();
    for (i, row) in entries.iter().enumerate().rev() {
        if row.visible() {
            result.push(F::List(vec![text(&row.name), position(i)?]))
        }
    }
    Some(F::List(result))
}
fn conditions(
    rule: &crate::foundation::rules::Rule,
    entry: &Source<'_>,
    last: &BTreeMap<&str, usize>,
) -> Option<F> {
    let mut tests = Vec::new();
    for (i, c) in rule.context.as_ref()?.items().iter().enumerate() {
        if let Some(values) = c.field("values")
            && !entry
                .fact
                .field("value")
                .is_some_and(|value| values.items().contains(value))
        {
            continue;
        }
        let input = c.at("input");
        let keys = if input.text().is_some() {
            std::slice::from_ref(input)
        } else {
            input.items()
        };
        let mut refs = vec![];
        if c.string("scope") != Some("parent") {
            for name in keys {
                if let Some(index) = last.get(name.text()?) {
                    refs.push(position(*index)?)
                }
            }
        }
        tests.push(F::object([
            ("index", position(i)?),
            ("refs", F::List(refs)),
        ]))
    }
    Some(F::List(tests))
}

pub(super) fn plan(v: &F) -> Option<F> {
    let own = sources(v.at("facts"))?;
    let inherited = sources(v.at("others"))?;
    let last = own
        .iter()
        .enumerate()
        .map(|(i, s)| (s.name.as_str(), i))
        .collect::<BTreeMap<_, _>>();
    let paths = own
        .iter()
        .filter(|s| s.shadow())
        .filter_map(|s| s.input.split_once('/').map(|(_, path)| text(path)))
        .collect::<Vec<_>>();
    let conflict = sdk::shadow_conflict(&paths);
    let mut rows = Vec::new();
    let mut groups = BTreeMap::new();
    for source in &own {
        let mut row = F::object([("name", text(&source.name))]);
        let rule = catalog::lookup(&source.name);
        if let Some(reason) = conflict
            && source.shadow()
        {
            row.put("conflict", text(reason))
        } else if yes(source.fact, "problem")
            && !rule.is_some_and(|r| r.rest.get("groupUnresolved") == Some(&F::Bool(true)))
        {
            row.put("failed", F::Bool(true))
        } else if let Some(rule) = rule {
            if let Some(tests) = conditions(rule, source, &last) {
                row.put("conditions", tests)
            }
            if rule.part.is_some() {
                let kind = rule.kind.as_deref()?;
                if let Some(read) = projection::observation(rule) {
                    row.put("observe", text(read));
                }
                let separate =
                    matches!(kind, "androidShadow" | "reactNativeShadow" | "labelShadow")
                        && !yes(v, "join");
                let key = if separate {
                    source.fact.at("source").number()? as usize
                } else {
                    0
                };
                let next = groups.len();
                let id = *groups.entry((kind, key)).or_insert(next);
                row.put("group", position(id)?)
            }
        }
        rows.push(row)
    }
    Some(F::object([
        ("own", siblings(&own)?),
        ("inherited", siblings(&inherited)?),
        ("rows", F::List(rows)),
    ]))
}
