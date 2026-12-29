use super::{F, boxed, has, list, name, pair, placement, pushed, text, with_args, without, word};

pub fn search(node: &mut F, said: &mut Vec<F>, rule: &F) {
    let Some(at) = said.iter().position(|v| {
        let field = v.at("arguments").at("search");
        !name(field).is_empty()
            && Some(word(field.at("arguments").at("placement"))) == rule.string("placement")
    }) else {
        return;
    };
    let Some(key) = rule.string("into") else {
        return;
    };
    let mut args = node.at("arguments").clone();
    let view = args.at(key);
    if name(view).is_empty() {
        return;
    }
    let mut found = said.remove(at);
    let field = found.at("arguments").at("search");
    let given = without(field.at("arguments"), &["placement", "toolbarRole"]);
    let field = with_args(field, super::merge(&given, rule.at("makes")));
    args.put(key, placement::between(view, &[field], &[], rule));
    node.put("arguments", args);
    let rest = without(found.at("arguments"), &["search"]);
    if !rest.pairs().is_empty() {
        found.put("arguments", rest);
        said.push(found)
    }
}

pub fn panes(items: &F, rule: &F) -> Option<F> {
    let F::List(entries) = items else { return None };
    let [behavior, places] = rule.at("behavior").items() else {
        return None;
    };
    let mut slots = F::object([]);
    for item in entries {
        item.string("type")?;
        let given = item.at("arguments");
        if given.at(rule.string("closed")?) == &F::Bool(true) {
            continue;
        }
        let (arg, usual) = rule
            .at("panes")
            .pairs()
            .iter()
            .find(|(k, _)| given.at(k).string("type").is_some())?;
        let slot = places
            .string(word(given.at(behavior.text()?)))
            .or_else(|| usual.text())?;
        let mut view = given.at(arg).clone();
        let bars = |side| {
            given
                .at(rule.at("bars").string(side).unwrap_or_default())
                .items()
        };
        let (top, bottom) = (bars("top"), bars("bottom"));
        if !top.is_empty() || !bottom.is_empty() {
            view = placement::between(&view, top, bottom, rule)
        }
        let mut style = vec![];
        for (key, property) in rule.at("sizes").pairs() {
            if given.at(key).number().is_some_and(|n| n > 0.) {
                style.push(pair(property.text()?, given.at(key).clone()))
            }
        }
        if !style.is_empty() {
            style.extend([
                pair("display", text("flex")),
                pair("direction", text("column")),
                pair("alignSelf", text("stretch")),
                pair("grow", F::numeric(1.)),
            ]);
            view = boxed("pane", style, vec![view])
        }
        pushed(&mut slots, slot, view)
    }
    Some(slots)
}

pub fn column(width: &F, rule: &F, args: &F) -> Option<F> {
    if word(width) != "compact" {
        return Some(F::object([]));
    }
    let key = word(args.at(rule.string("column")?));
    let view = rule
        .string("instead")
        .and_then(|k| args.field(k))
        .filter(|v| **v != F::Null)
        .or_else(|| {
            has(rule.at("among"), key)
                .then(|| args.field(key))
                .flatten()
        })?;
    if rule.string("beside").is_some_and(|k| args.has(k)) {
        return None;
    }
    Some(F::object([("content", F::List(list(view).to_vec()))]))
}
