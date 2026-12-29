//! Bind measured scroll positions to source nodes and keep knob callbacks live.
use super::*;
fn motion(key: &str, input: Js) -> Outcome {
    pair(port("motion"), object([("scroll", text(key))]), input)
}
fn frame(v: Js) -> Js {
    if is_array(v) {
        let out = array();
        for i in length(v).saturating_sub(2)..length(v) {
            append(out, at(v, i))
        }
        out
    } else {
        object([("width", v.field("width")), ("height", v.field("height"))])
    }
}
fn attach(v: Js, ink: Js) -> Js {
    if null(v) {
        let children = Js(2).field("children");
        return if length(children) == 1 {
            at(children, 0)
        } else {
            object([("type", text("content")), ("children", children)])
        };
    }
    if v.field("arguments").yes("knobStyle") {
        set(v.field("arguments"), text("knobStyle"), ink)
    }
    if v.yes("children") {
        let out = array();
        for child in entries(v.field("children")) {
            append(out, attach(child, ink))
        }
        set(v, text("children"), out)
    }
    v
}
pub(super) fn scrollers(style: Js, rule: Js, given: Js) -> Outcome {
    let field = |k: &str| get(given, rule.field("scrollers").field(k));
    let ink = field("knobStyle");
    let input = object([
        ("style", style),
        ("down", field("down")),
        ("across", field("across")),
        ("hides", field("hides")),
        ("knob", boolean(truth(ink))),
        ("frame", frame(field("frame"))),
        (
            "document",
            frame(field("document").field("arguments").field("frame")),
        ),
    ]);
    let plan = motion("scrollers", input)?;
    if equal(plan, boolean(false)) {
        return Ok(plan);
    }
    if truth(plan) {
        set(Js(2), text("children"), list(&[attach(plan, ink)]))
    }
    Ok(NONE)
}
pub(super) fn indicators(v: Js, rule: Js) -> Outcome {
    let keys = rule.field("indicators");
    let args = v.field("arguments");
    let extra = if absent(args) {
        false
    } else {
        args.fields().any(|k| !includes(keys, k))
    };
    let selected = motion(
        "indicators",
        object([
            ("down", get(args, at(keys, 0))),
            ("across", get(args, at(keys, 1))),
            ("extra", boolean(extra)),
        ]),
    )?;
    if !truth(selected) {
        return Ok(boolean(false));
    }
    append(Js(2).field("style"), selected);
    Ok(NONE)
}

fn point(v: Js) -> Js {
    if !truth(v) {
        return NONE;
    }
    let inner = v.field("arguments").field("_");
    let src = if absent(inner) { v } else { inner };
    object([("x", src.field("x")), ("y", src.field("y"))])
}
fn optional(v: Js) -> Js {
    if null(v) { NONE } else { v }
}
fn declarations(node: Js, extra: Js) -> Outcome {
    let all = pair(port("declarations"), node.field("declares"), extra)?;
    Ok(spread(node, object([("declares", all)])))
}
struct Target {
    named: Js,
    inside: Js,
    id: Js,
    extra: Js,
    found: bool,
}
// Traverse in argument, child and content order. Keep ancestors separate
// from aliases so a shared node can still appear in two sibling positions.
impl Target {
    fn within(&mut self, root: Js) -> Outcome {
        enum Work {
            Visit {
                value: Js,
                parent: Js,
                key: Js,
                root: bool,
            },
            Leave,
        }
        let container = fresh();
        let mut stack = vec![Work::Visit {
            value: root,
            parent: container,
            key: text("tree"),
            root: true,
        }];
        let mut parents = Vec::new();
        while let Some(work) = stack.pop() {
            let Work::Visit {
                value,
                parent,
                key,
                root,
            } = work
            else {
                parents.pop();
                continue;
            };
            let many = is_array(value);
            if !root && !many {
                if self.found || !(node(value) || value.yes("control")) {
                    define(parent, key, value);
                    continue;
                }
                if equal(member(value.field("arguments"), self.named), self.id) {
                    self.found = true;
                    define(parent, key, declarations(value, self.extra)?);
                    continue;
                }
                if includes(self.inside, value.field("type")) {
                    define(parent, key, value);
                    continue;
                }
            }
            if parents.iter().any(|v| equal(*v, value)) {
                return single(port("cycle"), value);
            }
            stack.push(Work::Leave);
            parents.push(value);
            if many {
                let items = array();
                resize(items, length(value));
                define(parent, key, items);
                for i in (0..length(value)).rev() {
                    let key = numeric(f64::from(i));
                    if has(value, key) {
                        stack.push(Work::Visit {
                            value: at(value, i),
                            parent: items,
                            key,
                            root: false,
                        })
                    }
                }
                continue;
            }
            let out = spread(fresh(), value);
            define(parent, key, out);
            for field in ["content", "children"] {
                if value.yes(field) {
                    stack.push(Work::Visit {
                        value: value.field(field),
                        parent: out,
                        key: text(field),
                        root: false,
                    })
                }
            }
            let args = value.field("arguments");
            if truth(args) {
                let items = fresh();
                set(out, text("arguments"), items);
                for key in entries(keys(args)).rev() {
                    stack.push(Work::Visit {
                        value: get(args, key),
                        parent: items,
                        key,
                        root: false,
                    })
                }
            }
        }
        Ok(container.field("tree"))
    }
}
fn placement(node: Js, rule: Js, given: Js, held: Js) -> Outcome {
    let mut inset = NONE;
    let facts = node.field("facts");
    if !absent(facts) {
        let suffix = format!(".{}", string_value(js_string(rule.field("inset"))));
        for fact in entries(facts).rev() {
            if string_value(fact.field("path")).ends_with(&suffix) {
                inset = fact.field("value");
                break;
            }
        }
    }
    let source = member(given, rule.field("position"));
    let args = source.field("arguments");
    let position = if truth(source) {
        let names = if absent(args) { array() } else { keys(args) };
        let p = args.field("point");
        let xy = if truth(p) {
            object([("x", p.field("x")), ("y", p.field("y"))])
        } else {
            NONE
        };
        object([
            ("names", names),
            ("id", boolean(!absent(args.field("id")))),
            ("edge", optional(args.field("edge"))),
            ("point", xy),
            ("x", args.field("x")),
            ("y", args.field("y")),
        ])
    } else {
        NONE
    };
    let edges = object([
        ("left", optional(inset.field("left"))),
        ("top", optional(inset.field("top"))),
    ]);
    motion(
        "position",
        object([
            ("rule", rule),
            ("id", boolean(!absent(member(given, rule.field("id"))))),
            ("anchor", optional(member(given, rule.field("anchor")))),
            ("held", point(held)),
            ("offset", point(member(given, rule.field("offset")))),
            ("inset", edges),
            ("position", position),
        ]),
    )
}
pub(super) fn scrolled(node: Js, rule: Js) -> Outcome {
    let mut given = node.field("arguments");
    if absent(given) {
        given = fresh()
    }
    let holder = rule.field("holder");
    let offset = rule.field("offset");
    let held = member(member(given, holder).field("arguments"), offset);
    let names = ["position", "id", "anchor", "offset"]
        .map(|k| rule.field(k))
        .into_iter()
        .filter(|&k| truth(k) && own(given, k))
        .collect::<Vec<_>>();
    if names.is_empty() && held == NONE {
        return Ok(node);
    }
    let bare = fresh();
    let mut outer = NONE;
    for name in given.fields() {
        if names.iter().any(|&key| equal(name, key)) {
            continue;
        }
        if equal(name, js_string(holder)) {
            outer = get(given, name)
        } else {
            define(bare, name, get(given, name))
        }
    }
    if truth(outer) {
        let rest = pictures::omit(outer.field("arguments"), &[offset])?;
        if length(keys(rest)) > 0 {
            define(bare, holder, spread(outer, object([("arguments", rest)])))
        }
    }
    let rest = spread(node, object([("arguments", bare)]));
    let plan = placement(node, rule, given, held)?;
    if plan.yes("target") {
        let id = if plan.is("target", "position") {
            member(given, rule.field("position"))
                .field("arguments")
                .field("id")
        } else {
            member(given, rule.field("id"))
        };
        let mut target = Target {
            named: rule.field("named"),
            inside: rule.field("inside"),
            id,
            extra: plan.field("declares"),
            found: false,
        };
        let tree = target.within(rest)?;
        if target.found {
            return Ok(tree);
        }
    }
    if !truth(plan) || plan.yes("target") {
        let unread = pair(
            port("declarations"),
            node.field("unread"),
            list(&[rule.field("says")]),
        )?;
        return Ok(spread(rest, object([("unread", unread)])));
    }
    if length(plan.field("declares")) > 0 {
        declarations(rest, plan.field("declares"))
    } else {
        Ok(rest)
    }
}
