//! Read the normal setter calls first, followed by those of the active state.
use super::{
    F, Tree, has, last, list, merge, name, pair, pushed, take, text, with_args, without, word,
};

fn position(value: &F) -> Option<usize> {
    value
        .number()
        .filter(|n| n.fract() == 0. && *n >= 0.)
        .map(|n| n as usize)
}

// List insertion and removal follow Array.toSpliced. Indexed replacement
// instead requires a real entry and reports a missing index as unread.
fn splice_index(value: Option<&F>, len: usize) -> usize {
    let n = value.and_then(F::number).unwrap_or_default().trunc();
    if n < 0. {
        len.saturating_sub((-n) as usize)
    } else {
        (n as usize).min(len)
    }
}

fn translated(x: f64, y: f64, entry: F) -> F {
    let dp = |n| F::object([("value", F::numeric(n)), ("unit", text("dp"))]);
    let op = F::object([("translate", F::object([("x", dp(x)), ("y", dp(y))]))]);
    let transform = F::object([
        ("kind", text("transforms")),
        ("operations", F::List(vec![op])),
    ]);
    super::boxed(
        "moved",
        vec![
            pair("display", text("inline-block")),
            pair("transform", transform),
        ],
        vec![entry],
    )
}

/// Replacing a segment keeps its mark and its displacement. A move replaces
/// just the displacement, even when the segment is marked.
fn edited(entry: &F, replacement: Option<&F>, offset: Option<(f64, f64)>) -> Option<F> {
    if entry.has("control") {
        let content = edited(entry.at("content").items().first()?, replacement, offset)?;
        let mut marked = entry.clone();
        marked.put("content", F::List(vec![content]));
        return Some(marked);
    }
    let moved = name(entry) == "moved";
    if let Some((x, y)) = offset {
        let inner = if moved {
            entry.at("children").items().first()?
        } else {
            entry
        };
        return Some(if x == 0. && y == 0. {
            inner.clone()
        } else {
            translated(x, y, inner.clone())
        });
    }
    let item = replacement?.clone();
    if !moved {
        return Some(item);
    }
    let mut output = entry.clone();
    output.put("children", F::List(vec![item]));
    Some(output)
}

fn changed(list_value: &F, rule: &F, given: &F) -> Option<F> {
    let arg = |key: &str| given.field(rule.string(key)?);
    let mut items = list_value.items().to_vec();
    let value = arg("value").and_then(|v| {
        rule.string("part")
            .map_or(Some(v), |p| v.at("arguments").field(p))
    });
    if rule.has("clear") {
        items.clear()
    } else if rule.has("keyed") {
        let k = arg("keyed");
        items.retain(|item| item.field("at") != k);
        let mut entry = F::object([]);
        entry.assign("at", k);
        entry.assign("value", value);
        items.push(entry)
    } else if rule.has("adds") {
        items.extend_from_slice(list(arg("adds").unwrap_or(&F::Null)))
    } else if rule.has("drops") {
        if let Some(values) = arg("drops") {
            items.retain(|entry| !list(values).contains(entry))
        }
    } else if let Some(mark) = rule.field("mark") {
        let current = items.get_mut(position(arg("at")?)?)?;
        let F::Bool(enabled) = arg("unless")? else {
            return None;
        };
        let inner = if current.has("control") {
            current.at("content").items().first()?.clone()
        } else {
            current.clone()
        };
        *current = if *enabled {
            inner
        } else {
            F::object([("control", mark.clone()), ("content", F::List(vec![inner]))])
        };
    } else if rule.has("moves") {
        let size = arg("moves")?;
        let item = items.get_mut(position(arg("at")?)?)?;
        let offset = (size.at("width").number()?, size.at("height").number()?);
        *item = edited(item, None, Some(offset))?
    } else if rule.has("remove") {
        let idx = splice_index(arg("remove"), items.len());
        if idx < items.len() {
            items.remove(idx);
        }
    } else if rule.has("replace") {
        let item = items.get_mut(position(arg("replace")?)?)?;
        *item = edited(item, Some(value?), None)?
    } else {
        let idx = arg("at")
            .filter(|v| **v != F::Null)
            .map_or(items.len(), |v| splice_index(Some(v), items.len()));
        items.insert(idx, value?.clone())
    }
    Some(F::List(items))
}

fn override_child(args: &mut F, rule: &F, given: &F) -> Option<()> {
    let target = given.field(rule.string("child")?)?;
    let (key, items) = rule
        .at("among")
        .items()
        .iter()
        .filter_map(F::text)
        .find_map(|k| {
            let children = args.at(k).items();
            children
                .iter()
                .any(|v| v.to_json() == target.to_json())
                .then_some((k, children))
        })?;
    let additions = take(rule.at("gives"), given);
    let changed = items
        .iter()
        .map(|item| {
            if item.to_json() == target.to_json() {
                with_args(item, merge(item.at("arguments"), &additions))
            } else {
                item.clone()
            }
        })
        .collect();
    args.put(key, F::List(changed));
    Some(())
}

fn set(args: &mut F, rule: &F, given: &F) -> Option<()> {
    if rule.at("when").pairs().iter().any(|(k, choices)| {
        let value = given.at(k);
        !list(choices)
            .iter()
            .any(|item| item == value || item.text() == Some(word(value)))
    }) {
        return Some(());
    }
    if let Some(key) = rule.string("list") {
        args.put(key, changed(args.at(key), rule, given)?);
        return Some(());
    }
    if rule.has("child") {
        return override_child(args, rule, given);
    }
    let mut change = F::Record(rule.at("sets").pairs().to_vec());
    for (name, flip) in rule.at("flips").pairs() {
        let [a, b] = flip.at("between").items() else {
            return None;
        };
        let current = args
            .field(name)
            .filter(|v| **v != F::Null)
            .unwrap_or(args.at(flip.string("from").unwrap_or_default()));
        let first = if b.text().is_some() {
            word(current) == word(b)
        } else {
            current == b
        };
        change.put(name, if first { a.clone() } else { b.clone() })
    }
    *args = merge(&merge(args, &change), &take(rule.at("gives"), given));
    if let Some(label) = rule.string("named") {
        let place = word(given.at(label));
        let key = if rule.has("of") {
            rule.at("of").string(place)
        } else {
            Some(place)
        };
        if let Some(k) = key.filter(|k| !k.is_empty()) {
            // A named setter still supplies the argument if its callback
            // has no result. Keep the key so the reader reports the gap.
            args.put(
                k,
                given
                    .field("_")
                    .cloned()
                    .unwrap_or_else(|| F::object([("\0undefined", F::Bool(true))])),
            )
        }
    }
    Some(())
}

impl Tree<'_> {
    pub fn call(&self, class: &str, called: &str) -> Option<&F> {
        self.rules
            .at("callsOf")
            .items()
            .iter()
            .find(|v| has(v.at("classes"), last(class)))
            .and_then(|v| v.at("calls").field(called))
            .or_else(|| self.rules.at("calls").field(called))
    }

    pub(super) fn setters(&self, node: &F) -> F {
        let mut output = without(node, &["calls"]);
        let mut args = F::Record(node.at("arguments").pairs().to_vec());
        let mut normal = vec![];
        let mut active = vec![];
        let shown = [
            ("isEnabled", false, "disabled"),
            ("isHighlighted", true, "highlighted"),
            ("isSelected", true, "selected"),
        ]
        .into_iter()
        .filter_map(|(k, flag, s)| (args.at(k) == &F::Bool(flag)).then_some(s))
        .collect::<Vec<_>>()
        .join("+");
        for call in node.at("calls").items() {
            let label = call.string("name").unwrap_or_default();
            let rule = self.call(name(node), label);
            let given = call.at("arguments");
            let mut names = rule
                .and_then(|r| r.string("inState"))
                .and_then(|k| given.field(k))
                .map(list)
                .unwrap_or_default()
                .iter()
                .map(word)
                .collect::<Vec<_>>();
            names.sort_unstable();
            let state = names.join("+");
            if state.is_empty() || state == "normal" {
                normal.push((label, rule, given))
            } else if state == shown {
                active.push((label, rule, given))
            }
        }
        for (label, rule, given) in normal.into_iter().chain(active) {
            if rule.and_then(|r| set(&mut args, r, given)).is_none() {
                pushed(&mut output, "unread", text(label))
            }
        }
        output.put("arguments", args);
        output
    }
}
