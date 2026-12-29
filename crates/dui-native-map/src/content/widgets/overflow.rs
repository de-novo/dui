//! An overflowing row either keeps its indicator or exposes the entries
//! after it. A wrapping flow needs the actual count from layout.
use super::layout::{present, result};
use super::windows::{key, named};
use super::{F, Tree, has, last, merge, name, node, reported, with_args, without};

pub(super) fn views(value: &F) -> Vec<F> {
    fn push(v: &F, out: &mut Vec<F>) {
        if let F::List(items) = v {
            for item in items {
                push(item, out)
            }
        } else {
            out.push(v.clone())
        }
    }
    let mut out = vec![];
    if let Some(v) = result(value).filter(|v| present(v)) {
        push(v, &mut out)
    }
    out
}

fn content(item: &F, rule: &F) -> Vec<F> {
    let value = named(item.at("arguments"), rule, "items");
    views(if present(value) {
        value
    } else {
        item.at("children")
    })
}

fn replace(mut item: F, rule: &F, items: Vec<F>) -> F {
    let k = key(rule, "items");
    let args = item.at("arguments");
    if args.has(k) {
        item.put("arguments", merge(args, &F::object([(k, F::List(items))])))
    } else {
        item.put("children", F::List(items))
    }
    item
}

fn entry(item: &F, rule: &F, menu: &F) -> Vec<F> {
    let args = item.at("arguments");
    let Some(names) = rule.at("entries").field(last(name(item))) else {
        if let Some(v) = args.field(key(menu, "custom")) {
            return views(v);
        }
        let mut unknown = F::object([("type", item.at("type").clone())]);
        unknown.assign("location", item.field("location"));
        return vec![reported(
            unknown,
            format!("What {} shows in the menu is not known", name(item)),
        )];
    };
    let mut label = F::object([]);
    label.assign("text", args.field(key(names, "text")));
    let mut more = F::object([("text", node("Text", label))]);
    for (to, from) in names.pairs() {
        if to != "text"
            && let Some(v) = from.text().and_then(|k| args.field(k))
        {
            more.put(to, v.clone())
        }
    }
    let mut view = node(key(menu, "entry"), more);
    view.assign("location", item.field("location"));
    vec![view]
}

fn count(value: &F) -> Option<usize> {
    value
        .number()
        .filter(|n| n.fract() == 0. && *n >= 0.)
        .map(|n| n as usize)
}

fn row(item: &F, rule: &F, menu: &F) -> F {
    let args = item.at("arguments");
    let items = content(item, rule);
    let removed = [
        key(rule, "most"),
        key(rule, "count"),
        key(rule, "indicator"),
        key(menu, "state"),
    ];
    let rest = with_args(item, without(args, &removed));
    if removed[..2]
        .iter()
        .any(|k| args.field(k).is_some_and(|v| count(v).is_none()))
    {
        return reported(
            rest,
            format!("How many items {} shows is not a number", name(item)),
        );
    }
    let allowed = count(args.at(removed[0]))
        .filter(|n| *n > 0 && *n < items.len())
        .map_or(items.len(), |n| n - 1);
    let shown = count(args.at(removed[1]))
        .unwrap_or(items.len())
        .min(allowed);
    let mut indicator = args
        .field(removed[2])
        .filter(|v| present(v))
        .map(views)
        .unwrap_or_else(|| vec![node(key(rule, "usual"), F::object([]))]);
    let state = indicator
        .iter()
        .find_map(|v| v.at("arguments").field(removed[3]).filter(|s| present(s)))
        .unwrap_or(args.at(removed[3]));
    let open = menu
        .at("showing")
        .items()
        .iter()
        .filter_map(F::text)
        .find_map(|k| state.at("arguments").field(k))
        == Some(&F::Bool(true));
    if shown == items.len() {
        return if open {
            reported(
                rest,
                format!(
                    "The menu of {} is open, and the facts do not include how many items fit",
                    name(item)
                ),
            )
        } else {
            rest
        };
    }
    let mut visible = items[..shown].to_vec();
    if open {
        let entries = items[shown..]
            .iter()
            .flat_map(|v| entry(v, rule, menu))
            .collect();
        let mut popup = node(
            name(menu),
            F::object([("expanded", F::Bool(true)), ("content", F::List(entries))]),
        );
        popup.assign("location", item.field("location"));
        indicator.push(popup);
        let mut group = F::object([
            ("type", super::text("Box")),
            ("children", F::List(indicator)),
        ]);
        group.assign("location", item.field("location"));
        visible.push(group)
    } else {
        visible.extend(indicator)
    }
    replace(rest, rule, visible)
}

fn in_flow<'a>(item: &'a F, key: &str) -> &'a F {
    item.at("arguments")
        .field(key)
        .filter(|v| present(v))
        .or_else(|| {
            item.at("facts")
                .items()
                .iter()
                .find_map(|f| f.at("value").at(key).field("value"))
        })
        .unwrap_or(&F::Null)
}

fn flow(item: &F, rule: &F) -> Option<F> {
    let keys = [
        rule.string("argument")?,
        key(rule, "most"),
        key(rule, "all"),
    ];
    let overflow = in_flow(item, keys[0]);
    let kind = rule.at("kinds").field(last(name(overflow)))?;
    let given = overflow.at("arguments");
    let mut items = content(item, rule);
    let mut rest = with_args(item, without(item.at("arguments"), &keys));
    if let Some(facts) = item.field("facts") {
        let kept = facts
            .items()
            .iter()
            .map(|v| merge(v, &F::object([("value", without(v.at("value"), &keys))])))
            .collect();
        rest.put("facts", F::List(kept))
    }
    let Some(shown) = count(named(given, rule, "count")) else {
        return Some(reported(
            rest,
            format!("How many items of {} fit is not known", name(item)),
        ));
    };
    let total = named(given, rule, "total")
        .number()
        .or_else(|| in_flow(item, keys[2]).number())
        .unwrap_or(items.len() as f64);
    if (shown as f64) < total {
        items.truncate(shown);
        items.extend(views(named(given, kind, "more")))
    } else if kind.has("less") {
        for (k, usual) in kind.at("least").pairs() {
            let v = given.at(k);
            if present(v) && v.field("value").unwrap_or(v) != usual {
                return Some(reported(
                    rest,
                    format!("Whether {} reaches its {k} is not known", name(item)),
                ));
            }
        }
        items.extend(views(named(given, kind, "less")))
    } else {
        return Some(rest);
    }
    Some(replace(rest, rule, items))
}

impl Tree<'_> {
    pub(super) fn overflow(&self, item: &F) -> Option<F> {
        let rules = self.rules.field("overflow")?;
        let class = last(name(item));
        if let Some(rule) = rules.at("rows").field(class) {
            return Some(row(item, rule, rules.at("menu")));
        }
        let flows = rules.at("flows");
        if has(flows.at("types"), class) {
            flow(item, flows)
        } else {
            None
        }
    }
}
