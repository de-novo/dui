//! Validate each child before assigning its id. Keep invalid-row locations
//! alongside the diagnostics produced by the existing problem planner.
use super::*;
pub(super) struct Family<'a> {
    pub prepared: &'a Prepared,
    pub style: &'a styles::Styles,
    pub children: Js,
    pub names: Js,
    pub parent: Js,
}
impl Family<'_> {
    fn add(&self, tree: &mut Tree, child: Js, slot: Js) -> Outcome {
        let element = self.style.element;
        let location = element.field("location");
        if !is_string(child)
            && !is_string(fallback(child.field("type"), || {
                child.field("control").field("kind")
            }))
        {
            let prefix = field_name(slot, " of ", element.field("tag"));
            let reason = add(
                add(text("The "), prefix),
                text(" contains an item without a widget type or text"),
            );
            append(
                self.style.problems,
                spread(
                    self.style.from,
                    object([
                        ("location", fallback(child.field("location"), || location)),
                        ("reason", reason),
                    ]),
                ),
            );
            return Ok(NONE);
        }
        let id = field_name(
            element.field("id"),
            ".",
            numeric(f64::from(length(self.children))),
        );
        let built = tree.build(child, id, self.prepared.node)?;
        append(self.children, built);
        let name = child.field("id");
        let actual = built.field("id");
        if name != NONE {
            triple(port("record"), self.names, name, actual)?;
        }
        Ok(actual)
    }
    fn icons(&self, control: Js, slot: Js) -> Outcome {
        let p = self.prepared;
        let config = object([
            ("control", control),
            ("slot", slot),
            ("nameOf", p.names),
            ("location", self.style.element.field("location")),
        ]);
        let icons = call(
            "icons.iconsInside",
            &[
                p.rules.field("icons"),
                p.node,
                object([("around", self.parent.field("icons")), ("context", config)]),
            ],
        )?;
        set(p.node, text("icons"), icons);
        Ok(NONE)
    }
    fn slotted(&self, tree: &mut Tree) -> Outcome {
        let p = self.prepared;
        let (control, pairs) = fill::filled(p.node, p.read, p.primary, p.rest)?;
        let slots = fresh();
        for row in entries(pairs) {
            let slot = at(row, 0);
            let values = at(row, 1);
            self.icons(control, slot)?;
            let ids = array();
            for (_, v) in populated(values) {
                let id = self.add(tree, v, slot)?;
                if id != NONE {
                    append(ids, id)
                }
            }
            if !equal(slot, text("content")) && (length(ids) > 0 || length(values) == 0) {
                define(slots, slot, ids)
            }
        }
        set(
            self.style.element,
            text("control"),
            if length(keys(slots)) > 0 {
                write(control, "slots", slots)
            } else {
                control
            },
        );
        Ok(NONE)
    }
    fn problems(&self, places: Js) -> Outcome {
        let p = self.prepared;
        let node = p.node;
        let rows = fallback(node.field("invalidRowLocations"), array);
        let join = |k: &str| {
            let out = array();
            extend_array(out, p.primary.field(k));
            extend_array(out, p.rest.field(k));
            out
        };
        let unresolved = join("unresolved");
        extend_array(unresolved, keys(p.rest.field("rest")));
        let reasons = plan(
            text("problems"),
            object([
                ("type", node.field("type")),
                ("read", boolean(truth(p.read))),
                ("places", places),
                ("rows", mapped(rows, |_, _| Ok(boolean(true)))?),
                ("unread", node.field("unread")),
                ("missing", join("missing")),
                ("uncalled", join("uncalled")),
                ("unresolved", unresolved),
                (
                    "unknown",
                    fallback(node.field("unknown"), || p.prepared.field("unknown")),
                ),
            ]),
        )?;
        for (i, reason) in populated(reasons) {
            let problem = copy(self.style.from);
            if let Some(index) = i.checked_sub(length(places)).filter(|&v| v < length(rows)) {
                set(problem, text("location"), at(rows, index))
            }
            set(problem, text("reason"), reason);
            append(self.style.problems, problem)
        }
        Ok(NONE)
    }
    pub fn populate(&self, tree: &mut Tree) -> Outcome {
        let p = self.prepared;
        let slots = if truth(p.read) {
            self.slotted(tree)?;
            fresh()
        } else {
            slots::join(&[p.primary, p.rest], NONE, NONE)?
        };
        let places = array();
        for key in entries(keys(slots)) {
            if !equal(key, text("content")) {
                append(places, key)
            }
        }
        self.problems(places)?;
        let rows = array();
        for values in [
            call(
                "widgets.between",
                &[p.prepared.field("between"), p.primary.field("children")],
            )?,
            p.rest.field("children"),
            slots.field("content"),
            p.node.field("content"),
            p.node.field("children"),
        ] {
            extend_array(rows, values)
        }
        let style = self.style.style;
        let result = call("tree.items", &[p.node, rows, style])?;
        let mut inside = at(result, 0);
        let padding = at(result, 1);
        if truth(padding) {
            append(style, padding)
        }
        extend_array(
            style,
            call("widgets.declarations", &[at(result, 2), self.style.from])?,
        );
        if !truth(p.read) {
            inside = call(
                "content.withSelected",
                &[
                    inside,
                    p.primary.field("select"),
                    pair(port("bind"), text("screen.kind"), p.node.field("platform"))?,
                ],
            )?
        }
        self.icons(p.read.field("control"), text("content"))?;
        if length(inside) == 0 && !truth(p.read) {
            inside = fallback(
                call("content.defaultContent", &[p.node])?.field("content"),
                array,
            )
        }
        for child in entries(inside) {
            self.add(tree, child, text("content"))?;
        }
        Ok(NONE)
    }
}
