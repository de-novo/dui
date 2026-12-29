//! Android menu order, action-view substitution and overflow placement.
use super::*;
fn flags(value: Js) -> Vec<String> {
    string_value(js_string(value))
        .split('|')
        .map(|s| s.trim().rsplit('.').next().unwrap_or_default().to_owned())
        .collect()
}
fn entry(item: Js, names: Js, action: Js, shown: bool) -> Js {
    let args = or(item.field("arguments"), fresh());
    let value = |key: &str| lookup(args, names.field(key));
    let views = names.field("views");
    let mut skip = vec![
        names.field("place"),
        names.field("condensed"),
        names.field(if shown { "title" } else { "icon" }),
        names.field("roomForText"),
        names.field("order"),
    ];
    skip.extend(items(views));
    if !shown {
        return spread(item, object([("arguments", omit(args, &skip))]));
    }
    let tags = flags(get(args, names.field("place")));
    if let Some(view) = items(views)
        .map(|k| lookup(args, k))
        .find(|&v| !absent(v))
        .filter(|_| !tags.iter().any(|s| s == "collapseActionView"))
    {
        let result = apply_one(Js(5).field("returned"), view);
        if is_string(result.field("type")) {
            return spread(
                result,
                object([(
                    "location",
                    or(result.field("location"), item.field("location")),
                )]),
            );
        }
        return object([
            ("type", item.field("type")),
            ("location", item.field("location")),
            (
                "unknown",
                text(&format!(
                    "The view of {} is not among the facts",
                    string_value(item.field("type"))
                )),
            ),
        ]);
    }
    let icon = value("icon") != NONE;
    let label = icon && tags.iter().any(|s| s == "withText");
    let room = get(args, names.field("roomForText"));
    let title = or(value("condensed"), value("title"));
    let rest = omit(args, &skip);
    if (!icon || label && equal(room, boolean(true))) && title != NONE {
        set(rest, names.field("title"), title)
    }
    let result = spread(item, object([("type", action), ("arguments", rest)]));
    if label && room == NONE {
        put(
            result,
            "unknown",
            text(&format!(
                "Whether the bar has room for the text of {} is not known",
                string_value(item.field("type"))
            )),
        )
    }
    result
}
pub(super) fn apply(rules: Js, node: Js) -> Js {
    let kind = node.field("type");
    let bar = lookup(rules.field("bars"), last_name(kind));
    if !truth(bar) {
        return node;
    }
    let args = or(node.field("arguments"), fresh());
    let menu = or(
        lookup(args, bar.field("menu")),
        if bar.yes("fromChildren") {
            node.field("children")
        } else {
            NONE
        },
    );
    let menu = if !is_array(menu) && valid_node(menu) {
        menu.field("children")
    } else {
        menu
    };
    let names = rules.field("names");
    let field = |item: Js, key: &str| lookup(item.field("arguments"), names.field(key));
    let mut rows = items(menu)
        .filter(|v| is_string(v.field("type")))
        .collect::<Vec<_>>();
    if !rows
        .iter()
        .any(|v| equal(last_name(v.field("type")), rules.field("itemClass")))
    {
        return node;
    }
    rows.retain(|&v| !equal(field(v, "visible"), boolean(false)));
    let order = |v| as_number(or(field(v, "order"), numeric(0.)));
    rows.sort_by(|&a, &b| {
        order(a)
            .partial_cmp(&order(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let rest = omit(
        args,
        &[
            bar.field("menu"),
            rules.field("count"),
            rules.field("isOpen"),
        ],
    );
    let result = spread(node, object([("arguments", rest)]));
    if bar.yes("fromChildren") {
        put(result, "children", array())
    }
    let count = lookup(args, rules.field("count"));
    let mut asking = 0.;
    let mut chosen = Vec::new();
    for &item in &rows {
        let tags = flags(field(item, "place"));
        if tags.iter().any(|s| s == "always") {
            chosen.push(item)
        } else if tags.iter().any(|s| s == "ifRoom") {
            if !integer(count) || as_number(count) < 0. {
                put(
                    result,
                    "unknown",
                    text(&format!(
                        "How many items {} has room for is not known ({})",
                        string_value(kind),
                        string_value(rules.field("count"))
                    )),
                );
                return result;
            }
            if asking < as_number(count) {
                chosen.push(item)
            }
            asking += 1.;
        }
    }
    let (shown, hidden) = (array(), array());
    for item in rows {
        let picked = chosen.iter().any(|&v| equal(v, item));
        append(
            if picked { shown } else { hidden },
            entry(item, names, rules.field("action"), picked),
        )
    }
    if length(hidden) > 0 {
        let more = fresh();
        set(more, rules.field("entries"), hidden);
        let open = rules.field("isOpen");
        if equal(get(args, open), boolean(true)) {
            set(more, open, boolean(true))
        }
        append(
            shown,
            object([
                ("type", rules.field("more")),
                ("location", node.field("location")),
                ("arguments", more),
            ]),
        )
    }
    if bar.yes("fromChildren") {
        put(result, "children", shown)
    } else {
        set(rest, bar.field("gives"), shown)
    }
    result
}
