//! Attach the anchor to the unique opener, preserving the bar's original
//! sizing declarations. Ambiguous sibling placement stays explicit.
use super::windows::{
    background, key, length, lowered, named, open, read, rest, rule_of, scrim, wide,
};
use super::{
    F, Tree, boxed, last, list, merge, name, node, pair, placement, pushed, text, with_args,
    without,
};

fn peeking(rules: &F, item: &F) -> Option<F> {
    let rule = rules.at("scaffolds").field(last(name(item)))?;
    let given = item.at("arguments");
    let content = given.field(rule.string("content")?)?;
    let holder = named(given, rule, "holder");
    let held = holder.at("arguments");
    let names = named(rules.at("states"), rule, "states");
    let state = read(named(held, rule, "state"), names);
    let current = state.now.or(state.first).or_else(|| names.string("half"));
    let mut args = without(
        given,
        &[key(rule, "content"), key(rule, "holder"), key(rule, "peek")],
    );
    let extra = without(held, &[key(rule, "state")]);
    if !extra.pairs().is_empty() {
        args.put(key(rule, "holder"), with_args(holder, extra))
    }
    if current == names.string("closed") {
        return Some(with_args(item, args));
    }
    let mut inner = F::object([]);
    for (k, target) in rule.at("gives").pairs() {
        if let Some(v) = args.field(k) {
            inner.put(target.text()?, v.clone());
            args.assign(k, None)
        }
    }
    inner.put("content", content.clone());
    let mut sheet = node(name(rule), inner);
    sheet.put("isWindow", F::Bool(true));
    let mut kept = with_args(item, args);
    if current == names.string("half") {
        let Some(height) = given
            .field(key(rule, "peek"))
            .map_or_else(|| rule.at("usual").number(), |v| v.at("value").number())
        else {
            kept.put(
                "unknown",
                text(&format!(
                    "The height {} of {} is not a length in dp",
                    key(rule, "peek"),
                    name(item)
                )),
            );
            return Some(kept);
        };
        sheet = lowered(sheet, length(height, "px"), true)
    }
    pushed(&mut kept, "children", placement::layer("bottom", &[sheet]));
    Some(kept)
}

fn dimmed(rules: &F, item: &F, theme: &F) -> Option<F> {
    let rule = rules.at("scrims").field(last(name(item)))?;
    let names = named(rules.at("states"), rule, "states");
    let given = item.at("arguments");
    let state = named(given, rule, "state");
    let before = read(state, names);
    if before.now.or(before.first) != names.string("whole") {
        return None;
    }
    let mut layer = placement::layer("screen", &[]);
    layer.put("type", text("scrim"));
    let content = rule.string("content")?;
    let key_state = rule.string("state")?;
    let mut others = without(given, &[content, key_state]);
    let dim = rule.at("scrim");
    if let Some(shade) = scrim(
        dim,
        given,
        theme,
        item.at("scrimShare").number().unwrap_or(1.),
    ) {
        others.assign(key(dim, "argument"), None);
        pushed(&mut layer, "declares", background(shade))
    }
    let mut children = given
        .field(content)
        .filter(|v| **v != F::Null)
        .map(list)
        .unwrap_or_default()
        .to_vec();
    children.push(layer);
    let opened = with_args(
        state,
        F::object([(names.string("begin")?, names.at("whole").clone())]),
    );
    let args = F::object([(content, F::List(children)), (key_state, opened)]);
    Some(with_args(item, merge(&args, &others)))
}

fn ordered(rules: &F, item: &F) -> Option<F> {
    let names = rules.at("buttonOrder").field(last(name(item)))?;
    let given = item.at("arguments");
    let order = names
        .items()
        .iter()
        .filter_map(F::text)
        .filter(|k| given.has(k))
        .collect::<Vec<_>>();
    if order.is_empty() {
        return None;
    }
    let mut args = without(given, &order);
    for k in order {
        args.put(k, given.at(k).clone())
    }
    Some(with_args(item, args))
}

fn over(rules: &F, v: &F) -> bool {
    let Some(rule) = rule_of(rules, v) else {
        return false;
    };
    let names = named(rules.at("states"), rule, "states");
    rule.string("over") == Some("bar")
        && v.at("isPlaced") != &F::Bool(true)
        && rest(named(v.at("arguments"), rule, "state"), names) != names.string("closed")
}

fn menu(rules: &F, v: &F, parent: &F) -> bool {
    rule_of(rules, v).is_some_and(|r| r.has("while") && open(r, v, parent) == &F::Bool(true))
}

fn opener(view: &F, anchor: &F, bar: bool) -> F {
    let mut style = vec![pair("anchorName", anchor.clone())];
    let mut inner = view.clone();
    if bar && view.has("declares") {
        style.extend_from_slice(view.at("declares").items());
        inner.put(
            "declares",
            F::List(vec![wide(), pair("minWidth", F::numeric(0.))]),
        )
    }
    boxed("opener", style, vec![inner])
}

fn arrange(rules: &F, item: &F, bar: bool, control: bool) -> Option<F> {
    let given = item.at("arguments");
    let matches = |v: &F| {
        if bar {
            over(rules, v)
        } else {
            menu(rules, v, item)
        }
    };
    if !given
        .pairs()
        .iter()
        .flat_map(|(_, v)| list(v))
        .chain(item.at("children").items())
        .any(matches)
    {
        return None;
    }
    let anchor = rules.at(if bar { "bar" } else { "anchor" });
    let mut out = item.clone();
    if !bar && !control {
        pushed(&mut out, "declares", pair("anchorName", anchor.clone()))
    } else {
        let change = |values: &F| {
            let entries = values.items();
            if !entries.iter().any(matches) {
                return values.clone();
            }
            let candidate = |v: &F| {
                if bar {
                    rules.at("bars").has(last(name(v)))
                } else {
                    !matches(v)
                }
            };
            let unique = entries.iter().filter(|v| candidate(v)).count() == 1;
            let map = |v: &F| {
                if matches(v) {
                    let mut changed = v.clone();
                    if bar {
                        changed.put("isPlaced", F::Bool(true))
                    }
                    if !unique {
                        changed.put("unplaced", F::Bool(true))
                    }
                    return changed;
                }
                if !unique || !candidate(v) {
                    return v.clone();
                }
                let args = v.at("arguments");
                if bar
                    && let Some(k) = rules.at("bars").string(last(name(v)))
                    && let Some(child) = args.field(k)
                {
                    return with_args(
                        v,
                        merge(args, &F::object([(k, opener(child, anchor, true))])),
                    );
                }
                opener(v, anchor, bar)
            };
            F::List(entries.iter().map(map).collect())
        };
        out.put(
            "arguments",
            F::Record(
                given
                    .pairs()
                    .iter()
                    .map(|(k, v)| (k.clone(), change(v)))
                    .collect(),
            ),
        );
        if let Some(children) = item.field("children") {
            out.put("children", change(children))
        }
    }
    pushed(&mut out, "declares", pair("anchorScope", anchor.clone()));
    Some(out)
}

impl Tree<'_> {
    pub(super) fn anchor(&self, mut item: F, theme: &F) -> F {
        if let Some(v) = self.model_rows(&item) {
            item = v
        }
        if let Some(v) = self.carousel(&item) {
            item = v
        }
        if let Some(v) = self.drawer(&item, item.at("environment").at("density").number()) {
            item = v
        }
        if let Some(v) = self.overflow(&item) {
            item = v
        }
        let Some(rules) = self.rules.field("windows") else {
            return item;
        };
        if let Some(v) = ordered(rules, &item) {
            item = v
        }
        if let Some(v) = peeking(rules, &item) {
            item = v
        }
        if let Some(v) = dimmed(rules, &item, theme) {
            item = v
        }
        let class = name(&item);
        let control = item.at("control").has("kind")
            || self
                .lookup(self.rules.at("types"), class)
                .at("$control")
                .has("kind")
            || self.kind(class).is_some();
        for bar in [true, false] {
            if let Some(v) = arrange(rules, &item, bar, control) {
                item = v
            }
        }
        item
    }
}
