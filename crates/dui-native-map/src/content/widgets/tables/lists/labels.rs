//! A label may already be a row. In that case pass additions to its
//! control reader. Otherwise create the list-row part here.
use super::super::appearance;
use super::{
    Around, F, List, args, dressing, entry, field, is_node, items, mark, merge, name, numbers, one,
    present, remove, text, truthy, values, word,
};

fn take<'a>(v: &'a F, key: &str, usual: &'a F) -> &'a F {
    items(args(v).at(key)).first().unwrap_or(usual)
}

fn badge(view: &F, rule: &F, around: &Around) -> (F, Option<F>, Option<F>) {
    if !is_node(view) || !truthy(rule) {
        return (view.clone(), None, None);
    }
    let rest = remove(view, &["badge", "badgeProminence"]);
    let value = take(view, "badge", &F::Null);
    if !present(value) || value.number() == Some(0.) {
        return (rest, None, None);
    }
    let mut facts = F::object([]);
    match word(take(view, "badgeProminence", &around.badge)) {
        "increased" => mark(&mut facts, "prominentBadge"),
        "decreased" => {
            if let Some(key) = rule.string("pale") {
                mark(&mut facts, key)
            }
        }
        _ => (),
    }
    let shown = value
        .number()
        .map_or_else(|| value.clone(), |n| text(&n.to_string()));
    (rest, Some(shown), Some(facts))
}

fn tinted(view: &F, around: &Around, labels: &F) -> (F, Option<F>, bool) {
    if !is_node(view) || !labels.is_object() {
        return (view.clone(), None, false);
    }
    let mut rest = remove(view, &["listItemTint"]);
    let value = take(view, "listItemTint", &around.tint);
    if !present(value) {
        return (rest, None, false);
    }
    if word(value) == "monochrome" {
        return (rest, None, true);
    }
    let color = appearance::tint(value);
    if color.is_none() {
        rest.put(
            "arguments",
            merge(args(&rest), &F::object([("listItemTint", value.clone())])),
        )
    }
    (rest, color, false)
}

impl List<'_, '_> {
    fn plain(&self, view: &F, around: &Around, selected: bool) -> F {
        let labels = self.rule.at("labels");
        let (item, color, mono) = tinted(view, around, labels);
        let (mut rest, badge, facts) = badge(&item, self.rule.at("badges"), around);
        let kind = if entry(&item) {
            self.reader.kind(&item)
        } else {
            None
        };
        let states = if selected {
            one(text("selected"))
        } else {
            F::List(vec![])
        };
        if kind == Some("list-row") {
            let mut gives = merge(item.at("gives"), &F::object([("states", states)]));
            if let Some(facts) = facts {
                gives.put("numbers", facts)
            }
            if let Some(badge) = badge.filter(truthy) {
                rest.put(
                    "arguments",
                    merge(args(&rest), &F::object([("badge", badge)])),
                )
            }
            rest.put("gives", gives);
            return rest;
        }
        let mut control = F::object([("kind", text("list-row"))]);
        if selected {
            control.put("state", states)
        }
        let mut facts = facts.unwrap_or_else(|| F::object([]));
        let content = if let Some(link) = self.rule.at("links").field(name(&item)) {
            let keys = link.items().iter().filter_map(F::text).collect::<Vec<_>>();
            F::List(values(args(&rest), &keys))
        } else if labels.is_object() && kind == Some("icon-label") {
            let label = appearance::label(&rest, labels, color.as_ref().unwrap_or(&F::Null));
            if truthy(label.at("hasIcon")) {
                facts = merge(&facts, labels.at("numbers"));
                if mono {
                    mark(&mut facts, "monochrome")
                }
            }
            one(label.at("label").clone())
        } else {
            one(rest)
        };
        numbers(&mut control, &facts);
        let mut row = F::object([("control", control), ("content", content)]);
        if let Some(badge) = badge.filter(truthy) {
            row.put("slots", F::object([("badge", one(badge))]))
        }
        row
    }

    pub(super) fn row(&self, view: &F, around: &Around) -> F {
        let selected = field(args(view), "tag").is_some_and(|tag| self.chosen.contains(tag));
        let mut dress = around.dress.clone();
        let mut row = if is_node(view) {
            let edit = self.rule.at("editing");
            let mut keys = ["keeps", "stays"]
                .into_iter()
                .filter_map(|k| edit.string(k))
                .collect::<Vec<_>>();
            if truthy(self.rule.at("dressed")) {
                keys.extend(dressing::KEYS);
                dress = dressing::inherited(&dress, args(view));
            }
            let mut row = self.plain(&remove(view, &keys), around, selected);
            around.edits.apply(&mut row, args(view), edit, selected);
            row
        } else {
            self.plain(view, around, selected)
        };
        dressing::apply(&mut row, &dress);
        row
    }
}
