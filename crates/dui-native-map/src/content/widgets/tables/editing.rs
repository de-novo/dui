//! The list enables editing, a group supplies actions, and each row can
//! opt out separately. An existing row receives facts instead of a wrapper.
use super::{F, args, get, has, items, mark, merge, node, numbers, one, present, text, word};

#[derive(Clone, Copy, Default)]
pub(super) struct Edits {
    enabled: bool,
    marks: bool,
    deletes: bool,
    moves: bool,
}

fn accessory(kind: &str, selected: bool) -> F {
    let mut given = F::object([("displayed", text("always"))]);
    if selected {
        given.put("isSelected", F::Bool(true))
    }
    node(&format!("UIKit.UICellAccessory.{kind}"), given)
}

impl Edits {
    pub(super) fn new(given: &F, rule: &F) -> Self {
        let edit = rule.at("editing");
        let enabled = has(edit.at("on"), word(get(given, edit, "by")));
        Self {
            enabled,
            marks: matches!(get(given, rule, "chosen"), F::List(_)),
            ..Self::default()
        }
    }

    pub(super) fn group(self, given: &F, rule: &F) -> Self {
        Self {
            deletes: self.deletes || present(get(given, rule, "deletes")),
            moves: self.moves || present(get(given, rule, "moves")),
            ..self
        }
    }

    pub(super) fn apply(self, row: &mut F, said: &F, rule: &F, chosen: bool) {
        let delete = self.deletes && get(said, rule, "keeps") != &F::Bool(true);
        let reorder = self.moves && get(said, rule, "stays") != &F::Bool(true);
        if !self.enabled || !(delete || reorder || self.marks) {
            return;
        }
        let mut facts = F::object([]);
        if delete {
            mark(&mut facts, "editing");
            mark(&mut facts, "delete")
        }
        let mut slots = F::object([]);
        if self.marks {
            mark(&mut facts, "choosing");
            slots.put("leading-accessory", one(accessory("multiselect", chosen)))
        }
        if reorder {
            slots.put("trailing", one(accessory("reorder", false)))
        }
        if row.has("control") {
            let mut control = row.at("control").clone();
            numbers(&mut control, &facts);
            row.put("control", control);
            row.put("slots", merge(row.at("slots"), &slots))
        } else {
            let mut accessories = items(args(row).at("accessories")).to_vec();
            for (_, values) in slots.pairs() {
                accessories.extend_from_slice(values.items())
            }
            let mut given = merge(args(row), &F::Null);
            if !accessories.is_empty() {
                given.put("accessories", F::List(accessories))
            }
            row.put("arguments", given);
            let mut gives = merge(row.at("gives"), &F::Null);
            gives.put("numbers", merge(gives.at("numbers"), &facts));
            row.put("gives", gives)
        }
    }
}
