//! Resolve SwiftUI list structure before individual controls are read.
//! Groups inherit edit permissions, while sections start a new depth.
use super::{
    F, Reader, args, at_path, count, dressing,
    editing::Edits,
    entry, field, first, get, has, is_node, items, mark, merge, name, node, numbers, one,
    parts::{children, filled},
    path, present, pushed, spacing, text, truthy, with_args, without, word,
};
mod labels;

#[derive(Clone)]
struct Around {
    badge: F,
    tint: F,
    header: F,
    dress: F,
    edits: Edits,
}

struct List<'a, 'b> {
    reader: &'a Reader<'b>,
    rule: &'a F,
    chosen: &'a [F],
    section: F,
    unread: bool,
    invalid_locations: Vec<F>,
}

fn remove(view: &F, names: &[&str]) -> F {
    with_args(view, without(args(view), names))
}
fn values(given: &F, names: &[&str]) -> Vec<F> {
    names
        .iter()
        .flat_map(|k| items(given.at(k)))
        .cloned()
        .collect()
}

fn branches(view: &F, rule: &F) -> F {
    let tree = rule.at("tree");
    let outline = rule.at("outline");
    let Some(key) = path(get(args(view), tree, "holds")) else {
        return view.clone();
    };
    let rows = children(view);
    let classes = outline.at("classes");
    let nested = rows.iter().any(|r| has(classes, name(r)));
    let data = get(args(view), tree, "data");
    if !nested && (!matches!(data, F::List(_)) || data.items().len() != rows.len()) {
        return view.clone();
    }
    let rows = rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            if nested || !at_path(&data.items()[i], key).is_some_and(present) {
                return row.clone();
            }
            let class = classes
                .items()
                .first()
                .and_then(F::text)
                .unwrap_or_default();
            let label = outline
                .at("label")
                .items()
                .first()
                .and_then(F::text)
                .unwrap_or_default();
            node(
                class,
                F::object([
                    (label, row.clone()),
                    (outline.string("open").unwrap_or_default(), F::Bool(false)),
                ]),
            )
        })
        .collect();
    filled(
        &remove(view, &[tree.string("holds").unwrap_or_default()]),
        rows,
    )
}

fn place(mut row: F, depth: usize, open: Option<bool>) -> F {
    if depth == 0 && open.is_none() {
        return row;
    }
    let (key, states) = if row.has("control") {
        ("control", "state")
    } else {
        ("gives", "states")
    };
    let mut target = merge(row.at(key), &F::Null);
    let mut facts = F::object([]);
    if depth > 0 {
        facts.put("depth", count(depth))
    }
    if open.is_some() {
        mark(&mut facts, "children")
    }
    numbers(&mut target, &facts);
    if open == Some(true) {
        pushed(&mut target, states, text("expanded"))
    } else if key == "gives" && !target.has(states) {
        target.put(states, F::List(vec![]))
    }
    row.put(key, target);
    row
}

impl List<'_, '_> {
    fn inherited(&self, view: &F, around: &Around) -> (Around, F) {
        let mut next = around.clone();
        let mut keys = vec![];
        for (key, feature, value) in [
            ("badgeProminence", "badges", &mut next.badge),
            ("listItemTint", "labels", &mut next.tint),
            ("headerProminence", "headers", &mut next.header),
        ] {
            if truthy(self.rule.at(feature)) {
                keys.push(key);
                if let Some(v) = field(args(view), key) {
                    *value = v.clone()
                }
            }
        }
        if truthy(self.rule.at("dressed")) {
            next.dress = dressing::inherited(&around.dress, args(view));
            keys.extend(dressing::KEYS)
        }
        (next, remove(view, &keys))
    }

    fn section(&mut self, view: &F, around: &Around) -> F {
        let given = args(view);
        let mut slots = F::object([]);
        let mut control = self.section.clone();
        for (key, names) in [("title", &["_", "header"][..]), ("footer", &["footer"][..])] {
            let shown = values(given, names);
            if shown.is_empty() {
                continue;
            }
            slots.put(key, F::List(shown));
            let header = field(given, "headerProminence")
                .filter(|v| present(v))
                .unwrap_or(&around.header);
            if key == "title" && word(header) == "increased" {
                numbers(&mut control, &F::object([("prominent", count(1))]))
            }
        }
        let (inside, rest) = self.inherited(&remove(view, &["_", "header", "footer"]), around);
        let mut out = filled(&rest, self.contents(&rest, &inside));
        out.put("control", control);
        out.put("slots", slots);
        out
    }

    fn bare(&self, view: &F) -> bool {
        let exact = self.reader.exact(view);
        !truthy(view.at("facts"))
            && !truthy(view.at("declares"))
            && args(view).pairs().iter().all(|(key, _)| {
                key == "content"
                    || exact.field(key) == Some(&F::Null)
                    || truthy(exact.at(key).at("through"))
            })
    }

    // Check before wrapping the content. An invalid label must not
    // become a real row or take a position in its section.
    fn readable(&mut self, item: &F, owner: &F) -> bool {
        if item.text().is_some() || entry(item) {
            return true;
        }
        if let Some(loc) = item
            .field("location")
            .or_else(|| owner.field("location"))
            .filter(|loc| loc.is_object())
        {
            self.invalid_locations.push(loc.clone())
        } else {
            self.unread = true;
        }
        false
    }

    fn visit(&mut self, item: &F, around: &Around, depth: usize, out: &mut Vec<F>) {
        if !self.readable(item, item) {
            return;
        }
        let group = has(self.rule.at("groups"), name(item));
        let stripped;
        let mut view = item;
        if group {
            let edit = self.rule.at("editing");
            let keys = ["deletes", "moves"]
                .into_iter()
                .filter_map(|k| edit.string(k))
                .collect::<Vec<_>>();
            stripped = remove(&branches(item, self.rule), &keys);
            view = &stripped;
            if self.bare(view) {
                let mut inner = around.clone();
                inner.edits = around.edits.group(args(item), edit);
                for child in children(view) {
                    self.visit(child, &inner, depth, out)
                }
                return;
            }
        }
        let outline = self.rule.at("outline");
        if has(outline.at("classes"), name(view)) {
            let given = args(view);
            let label = first(given, outline.at("label")).unwrap_or(&F::Null);
            if !self.readable(label, view) {
                return;
            }
            let open = get(given, outline, "open") == &F::Bool(true);
            out.push(place(self.row(label, around), depth, Some(open)));
            if open {
                let inner = [
                    get(given, outline, "holds"),
                    view.at("children"),
                    view.at("content"),
                ]
                .into_iter()
                .find(|v| present(v))
                .unwrap_or(&F::Null);
                for child in items(inner) {
                    self.visit(child, around, depth + 1, out)
                }
            }
        } else if has(self.rule.at("sections"), name(view)) {
            out.push(self.section(view, around))
        } else {
            out.push(place(self.row(view, around), depth, None))
        }
    }

    fn contents(&mut self, view: &F, around: &Around) -> Vec<F> {
        let mut rows = vec![];
        for item in children(view) {
            self.visit(item, around, 0, &mut rows)
        }
        dressing::lines(&mut rows);
        rows
    }

    fn loose(&self, rows: Vec<F>) -> Vec<F> {
        let mut sections = vec![];
        let mut group = vec![];
        let flush = |rows: &mut Vec<F>, out: &mut Vec<F>| {
            if rows.is_empty() {
                return;
            }
            let class = self.rule.at("sections").items().first().unwrap_or(&F::Null);
            out.push(F::object([
                ("type", class.clone()),
                ("control", self.section.clone()),
                ("slots", F::object([])),
                ("content", F::List(std::mem::take(rows))),
            ]))
        };
        for row in rows {
            if row.at("control").string("kind") == Some("list-section") {
                flush(&mut group, &mut sections);
                sections.push(row)
            } else {
                group.push(row)
            }
        }
        flush(&mut group, &mut sections);
        sections
    }
}

impl Reader<'_> {
    pub(super) fn rows(&self, view: &F, rule: &F) -> F {
        // The builder result replaces content. Keep arguments at the end
        // just as when rebuilding a node from its other fields.
        let mut given = merge(args(view), &F::Null);
        if let Some(key) = rule.string("made")
            && let Some(rows) = field(args(view), key)
        {
            given.assign(key, None);
            given.put("content", rows.clone())
        }
        let list = branches(&with_args(&without(view, &["arguments"]), given), rule);
        let given = args(&list);
        let variant = rule
            .at("styles")
            .field(word(given.at("listStyle")))
            .or_else(|| rule.field("usual"));
        let mut section = F::object([("kind", text("list-section"))]);
        section.assign("variant", variant);
        let mut reader = List {
            reader: self,
            rule,
            chosen: items(get(given, rule, "chosen")),
            section,
            unread: false,
            invalid_locations: vec![],
        };
        let initial = Around {
            edits: Edits::new(given, rule),
            badge: F::Null,
            tint: F::Null,
            header: F::Null,
            dress: F::object([]),
        };
        let (mut around, mut rest) = reader.inherited(&list, &initial);
        let loose = truthy(rule.at("loose"));
        if loose {
            around.tint = F::Null;
        }
        let rows = reader.contents(&rest, &around);
        if !reader.invalid_locations.is_empty() {
            rest.put(
                "invalidRowLocations",
                F::List(std::mem::take(&mut reader.invalid_locations)),
            )
        }
        if reader.unread {
            let source = rule
                .string("made")
                .filter(|k| field(args(view), k).is_some())
                .unwrap_or("content");
            pushed(&mut rest, "unread", text(source))
        }
        if !loose {
            return filled(&rest, rows);
        }
        let spacing = items(args(&rest).at("listSectionSpacing"))
            .first()
            .unwrap_or(&F::Null);
        let bare = remove(&rest, &["listSectionSpacing"]);
        let sections = reader.loose(rows);
        let mut out = filled(&bare, spacing::spaced(&sections, spacing));
        let mut gives = F::object([]);
        gives.assign("variant", variant);
        gives.put("numbers", F::object([("sections", count(1))]));
        out.put("gives", gives);
        out
    }
}
