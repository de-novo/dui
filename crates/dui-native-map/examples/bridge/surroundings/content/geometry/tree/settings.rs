//! Collect edits before walking makers. A setter is consumed only when a
//! matching constraint was actually made somewhere in the tree.
use super::*;
#[derive(Default)]
struct Settings {
    names: Vec<Js>,
    changes: Vec<(Js, Js)>,
    targets: Vec<Js>,
    accepted: Vec<Js>,
    met: Vec<Js>,
}
fn same(a: Js, b: Js) -> bool {
    equal(a, b) || (is_number(a) && is_number(b) && as_number(a).is_nan() && as_number(b).is_nan())
}
fn position(list: &[Js], key: Js) -> Option<usize> {
    list.iter().position(|&v| same(v, key))
}
impl Settings {
    fn collect(root: Js) -> Result<Self, Js> {
        let mut data = Self::default();
        let views = array();
        each(root, |node| {
            let local = array();
            for fact in entries(fallback(node.field("facts"), array)) {
                let id = fact.field("of");
                let path = fact.field("path");
                if id == NONE
                    || !is_string(path)
                    || !string_value(path).contains(".NSLayoutConstraint.")
                {
                    continue;
                }
                let key = position(&data.names, id).unwrap_or_else(|| {
                    data.names.push(id);
                    data.names.len() - 1
                });
                let value = fact.field("value");
                let unit = fact.field("unit");
                let arg = if record(value) {
                    value
                } else if unit == NONE {
                    wrap(value)
                } else {
                    object([("value", value), ("unit", unit)])
                };
                let source = numeric(data.changes.len() as f64);
                append(
                    local,
                    object([
                        ("path", path),
                        ("target", text(&key.to_string())),
                        ("source", source),
                        ("argument", arg),
                    ]),
                );
                data.changes.push((fact, arg))
            }
            if length(local) > 0 {
                append(views, local)
            }
            Ok(node)
        })?;
        if length(views) > 0 {
            let answer = plan("constraintSettings", views)?;
            for index in entries(answer.field("accepted")) {
                data.accepted
                    .push(data.changes[as_number(index) as usize].0)
            }
            for i in 0..data.names.len() {
                data.targets
                    .push(get(answer.field("targets"), text(&i.to_string())))
            }
        }
        Ok(data)
    }
    fn target(&self, id: Js) -> Js {
        position(&self.names, id).map_or(NONE, |i| self.targets[i])
    }
    fn edit(&self, args: Js, id: Js) -> Js {
        let result = copy(args);
        let target = self.target(id);
        if absent(target) {
            return result;
        }
        for name in target.fields() {
            if equal(name, text("problem")) {
                continue;
            }
            let edit = get(target, name);
            let arg = self.changes[as_number(edit.field("source")) as usize].1;
            let unit = get(args, name).field("unit");
            set(
                result,
                name,
                if edit.yes("inheritUnit") && truth(unit) {
                    write(arg, "unit", unit)
                } else {
                    arg
                },
            )
        }
        result
    }
    fn settle(&self, value: Js, inside: &mut Vec<Js>) -> Outcome {
        let root = fresh();
        let root_key = text("value");
        let mut todo = vec![(root, root_key, value, false)];
        let mut active = Vec::new();
        while let Some((parent, key, item, closing)) = todo.pop() {
            if closing {
                active.pop();
                continue;
            }
            if !is_object(item) {
                define(parent, key, item);
                continue;
            }
            let id = item.field("id");
            if !is_array(item) && is_string(item.field("api")) && id != NONE {
                inside.push(id);
                let rest = builtins::without(item, list(&[text("id")]))?;
                define(
                    parent,
                    key,
                    write(rest, "args", self.edit(rest.field("args"), id)),
                );
                continue;
            }
            if active.iter().any(|&v| equal(v, item)) {
                return Err(builtins::cycle());
            }
            active.push(item);
            todo.push((parent, key, item, true));
            let next = if is_array(item) {
                let out = array();
                resize(out, length(item));
                out
            } else {
                fresh()
            };
            define(parent, key, next);
            for k in entries(keys(item)).rev() {
                todo.push((next, k, get(item, k), false))
            }
        }
        Ok(get(root, root_key))
    }
    fn fact(&mut self, fact: Js) -> Outcome {
        if makes(fact)? == NONE {
            return Ok(fact);
        }
        let id = fact.field("id");
        let mut inside = Vec::new();
        if id != NONE {
            inside.push(id)
        }
        let result = builtins::without(fact, list(&[text("id")]))?;
        let value = self.settle(fact.field("value"), &mut inside)?;
        let mut problem = NONE;
        for name in inside {
            if absent(problem) {
                problem = self.target(name).field("problem")
            }
            self.met.push(name)
        }
        if truth(problem) {
            set(result, text("problem"), problem)
        }
        let value = if !truth(problem) && record(value) {
            self.edit(value, id)
        } else {
            value
        };
        set(result, text("value"), value);
        Ok(result)
    }
}
pub(super) fn apply(root: Js) -> Outcome {
    let mut data = Settings::collect(root)?;
    let settled = each(root, |node| {
        let facts = node.field("facts");
        if !truth(facts) {
            return Ok(node);
        }
        let conflicts = array();
        let facts = mapped(facts, |i, f| {
            let next = data.fact(f)?;
            if next.yes("problem") && !equal(next.field("problem"), f.field("problem")) {
                append(conflicts, numeric(f64::from(i)))
            }
            Ok(next)
        })?;
        Ok(write(node, "facts", dimensions(facts, conflicts)?))
    })?;
    each(settled, |node| {
        if !node.yes("facts") {
            return Ok(node);
        }
        let out = array();
        for (_, fact) in populated(node.field("facts")) {
            if position(&data.accepted, fact).is_none()
                || position(&data.met, fact.field("of")).is_none()
            {
                append(out, fact)
            }
        }
        Ok(write(node, "facts", out))
    })
}
