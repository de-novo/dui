//! Inherited arguments travel through the classes named by the rule.
//! Gather before passing, then assign rows and finally section positions.
use super::{
    F, Reader, args, entry, has, holds, items, list, merge, name, present, sections, text, truthy,
    with_args, without,
};

fn gather(view: &F, rule: &F) -> F {
    let mut values = vec![];
    let inside = [view.at("children"), view.at("content")]
        .into_iter()
        .chain(args(view).pairs().iter().map(|(_, v)| v));
    for item in inside
        .flat_map(items)
        .filter(|v| has(rule.at("from"), name(v)))
    {
        for key in list(rule.at("argument")) {
            let value = if let Some(k) = key.text() {
                args(item).at(k)
            } else {
                let value = args(item).at(key.string("name").unwrap_or_default());
                if name(value) != name(key)
                    || holds(
                        &F::object([("when", key.at("unless").clone())]),
                        args(value),
                    )
                {
                    continue;
                }
                value
            };
            if present(value) {
                values.push(value.clone())
            }
        }
    }
    if values.is_empty() {
        return view.clone();
    }
    let target = rule.string("into").unwrap_or_default();
    with_args(
        view,
        merge(args(view), &F::object([(target, F::List(values))])),
    )
}

fn map_entries(value: &F, f: &impl Fn(&F) -> F) -> F {
    let change = |item: &F| if entry(item) { f(item) } else { item.clone() };
    if let F::List(values) = value {
        F::List(values.iter().map(change).collect())
    } else {
        change(value)
    }
}

impl Reader<'_> {
    fn pass(&self, view: &F, passes: &[F]) -> F {
        let going = passes
            .iter()
            .filter(|r| holds(r, args(view)))
            .collect::<Vec<_>>();
        if going.is_empty() {
            return view.clone();
        }
        let change = |inner: &F| {
            let kind = self.kind(inner);
            let class = name(inner);
            let mut reached = inner.clone();
            let mut further = vec![];
            for rule in &going {
                if rule
                    .at("to")
                    .items()
                    .iter()
                    .filter_map(F::text)
                    .any(|target| {
                        Some(target) == kind
                            || target == class
                            || class
                                .strip_prefix(target)
                                .is_some_and(|end| end.starts_with('('))
                    })
                {
                    reached = with_args(&reached, merge(args(rule), args(&reached)));
                }
                if has(rule.at("through"), class) {
                    further.push(without(rule, &["when"]))
                }
            }
            if further.is_empty() {
                reached
            } else {
                self.pass(&reached, &further)
            }
        };
        let mut out = view.clone();
        for key in ["children", "content"] {
            if let Some(v) = view.field(key) {
                out.put(key, map_entries(v, &change))
            }
        }
        if args(view).is_object() {
            out.put(
                "arguments",
                F::Record(
                    args(view)
                        .pairs()
                        .iter()
                        .map(|(k, v)| (k.clone(), map_entries(v, &change)))
                        .collect(),
                ),
            )
        }
        out
    }

    pub(super) fn parts(&self, view: &F) -> F {
        let rules = self.exact(view);
        let mut out = view.clone();
        if let Some(rule) = rules.field("$gathers") {
            out = gather(&out, rule)
        }
        if let Some(rules) = rules.field("$passes") {
            out = self.pass(&out, rules.items())
        }
        if let Some(rule) = rules.field("$rows").filter(|r| holds(r, args(&out))) {
            out = self.rows(&out, rule);
        }
        if let Some(rule) = rules.field("$titles").filter(|r| holds(r, args(&out))) {
            out = titled(&out, rule);
        }
        if let Some(rule) = rules.field("$list") {
            out = sections::collection(&out, rule)
        }
        if let Some(rule) = self.exact(&out).field("$sections") {
            out = self.sectioned(&out, rule)
        }
        out
    }
}

fn in_args(view: &F) -> bool {
    let value = args(view).at("content");
    matches!(value, F::List(_)) || entry(value)
}

pub(super) fn children(view: &F) -> &[F] {
    if in_args(view) {
        items(args(view).at("content"))
    } else if truthy(view.at("children")) {
        view.at("children").items()
    } else {
        view.at("content").items()
    }
}

pub(super) fn filled(view: &F, items: Vec<F>) -> F {
    let content = F::List(items);
    if in_args(view) {
        return with_args(view, merge(args(view), &F::object([("content", content)])));
    }
    let key = if truthy(view.at("children")) {
        "children"
    } else {
        "content"
    };
    merge(view, &F::object([(key, content)]))
}

pub(super) fn titled(view: &F, rule: &F) -> F {
    let mut any = false;
    let mut cells = vec![];
    let mut untitled = None;
    for (index, row) in children(view).iter().enumerate() {
        let keys = rule.at("of").at(name(row));
        let key = keys
            .items()
            .iter()
            .filter_map(F::text)
            .find(|k| present(args(row).at(k)));
        let (title, field) = if let Some(k) = key {
            let title = args(row).at(k);
            let mut field = with_args(row, without(args(row), &[k]));
            let mut content = list(title).to_vec();
            content.retain(|v| v.text().is_some() || entry(v));
            if content.len() != list(title).len() {
                super::pushed(&mut field, "unread", text(k));
                if content.is_empty() {
                    untitled.get_or_insert_with(|| children(view).to_vec())[index] = field.clone();
                    cells.push(field);
                    continue;
                }
            }
            any |= title.text() != Some("");
            (content, field)
        } else {
            (vec![text("")], row.clone())
        };
        cells.push(F::object([
            ("type", rule.at("cell").clone()),
            ("content", F::List(title)),
        ]));
        cells.push(field);
    }
    if !any {
        return untitled.map_or_else(|| view.clone(), |rows| filled(view, rows));
    }
    let mut gives = merge(view.at("gives"), &F::Null);
    super::numbers(&mut gives, &F::object([("titled", super::count(1))]));
    let mut out = filled(view, cells);
    out.put("gives", gives);
    out
}
