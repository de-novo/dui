use super::super::{boxed, node, pair, word};
use super::{
    F, appearance, args, class, content, flag, items, merge, name, patch, present, slots, table,
    text, without,
};

pub(super) const ITEM: &str = "UIKit.UIBarButtonItem";

pub(super) fn system(v: &F) -> &str {
    word(
        args(v)
            .field("systemItem")
            .filter(|v| present(v))
            .unwrap_or(args(v).at("barButtonSystemItem")),
    )
}

pub(super) fn space(v: &F) -> Option<&str> {
    [class(v), system(v)]
        .into_iter()
        .find(|s| matches!(*s, "flexibleSpace" | "fixedSpace"))
}

pub(super) fn prominent(v: &F) -> bool {
    matches!(word(args(v).at("style")), "prominent" | "done") || system(v) == "done"
}

pub(super) fn picture(v: &F) -> bool {
    let a = args(v);
    if prominent(v)
        || flag(a, "hidesSharedBackground")
        || a.at("sharesBackground") == &F::Bool(false)
    {
        return false;
    }
    match system(v) {
        "close" | "edit" | "save" => false,
        "" => a.has("image") || a.has("customView"),
        _ => true,
    }
}

pub(super) fn shared(v: &F) -> F {
    patch(v, &F::object([("toolbarRole", text("shared"))]))
}

fn glass(items: &[F]) -> F {
    let control = F::object([("kind", text("button-group")), ("variant", text("bar"))]);
    F::object([
        ("control", control),
        ("content", F::List(items.iter().map(shared).collect())),
    ])
}

fn image(v: &F, common: &F) -> F {
    if let F::List(items) = v {
        return F::List(items.iter().map(|item| image(item, common)).collect());
    }
    let value = args(v)
        .field("backgroundImage")
        .filter(|v| present(v))
        .or_else(|| (name(v) == ITEM && present(common)).then_some(common));
    let Some(image) = value else { return v.clone() };
    let background = node("UIKit.UIImageView", F::object([("image", image.clone())]));
    patch(v, &F::object([("backgroundImage", background)]))
}

pub(super) fn join(values: &[F], shares: impl Fn(&F) -> bool) -> Vec<F> {
    let share = |item: &F| !matches!(item, F::List(_)) && shares(item);
    values
        .chunk_by(|a, b| share(a) && share(b))
        .filter_map(|run| {
            let members = if let [F::List(members)] = run {
                members.as_slice()
            } else {
                run
            };
            if members.len() < 2 {
                members.first().cloned()
            } else {
                Some(glass(members))
            }
        })
        .collect()
}

pub(super) fn members(groups: &[F]) -> Vec<F> {
    let mut out = vec![];
    for g in groups {
        if class(g) != "UIBarButtonItemGroup" {
            out.push(g.clone());
            continue;
        }
        let entries = items(args(g).at("barButtonItems"));
        if entries.len() < 2 {
            out.extend_from_slice(entries)
        } else {
            out.push(F::List(entries.to_vec()))
        }
    }
    out
}

pub(super) fn spaced(values: Vec<F>) -> Vec<F> {
    let mut room = 0.;
    let mut out = vec![];
    for item in values {
        match space(&item) {
            Some("fixedSpace") => {
                room += args(&item)
                    .at("_")
                    .number()
                    .or_else(|| args(&item).at("width").number())
                    .unwrap_or_default()
            }
            Some(_) => out.push(F::object([
                ("type", text("space")),
                ("declares", F::List(vec![pair("grow", F::numeric(1.))])),
            ])),
            None => {
                out.push(if room != 0. {
                    boxed(
                        "space",
                        vec![pair("marginStart", F::numeric(room))],
                        vec![item],
                    )
                } else {
                    item
                });
                room = 0.
            }
        }
    }
    out
}

fn back(given: &F, leading: &[F], arrow: &F) -> Option<F> {
    let action = given.at("backAction");
    if flag(given, "hidesBackButton")
        || (!leading.is_empty() && !flag(given, "leftItemsSupplementBackButton"))
        || (!present(action) && !given.has("previousItem"))
    {
        return None;
    }
    let mut button = F::object([("control", F::object([("kind", text("back-button"))]))]);
    let mut slots = F::object([]);
    if !given.has("previousItem")
        && action.has("type")
        && let Some(title) = args(action).field("title").filter(|v| present(v))
    {
        slots.put("label", F::List(vec![title.clone()]))
    } else {
        let values = args(args(given.at("previousItem")).at("backBarButtonItem"));
        if !present(values.at("image")) && present(values.at("title")) {
            slots.put("label", F::List(vec![values.at("title").clone()]))
        }
        let icon = values
            .field("image")
            .filter(|v| present(v))
            .unwrap_or(arrow);
        if present(icon) {
            slots.put("icon", F::List(vec![icon.clone()]))
        }
        if let Some(bg) =
            appearance::stretched(values.at("backgroundImage"), values.at("backgroundOffset"))
        {
            slots.put("background", F::List(vec![bg]))
        }
        button.put("content", F::List(vec![]))
    }
    button.put("slots", slots);
    Some(button)
}

fn side(given: &F, keys: [&str; 3], reverse: bool) -> Vec<F> {
    let Some((key, value)) = given
        .pairs()
        .iter()
        .rev()
        .find(|(k, v)| keys.contains(&k.as_str()) && present(v))
    else {
        return vec![];
    };
    let mut out = members(items(value));
    if reverse && key != keys[2] {
        out.reverse()
    }
    out
}

pub(super) fn nonempty(filled: &F) -> F {
    F::Record(
        filled
            .pairs()
            .iter()
            .filter(|(_, v)| !v.items().is_empty())
            .cloned()
            .collect(),
    )
}

pub(super) fn navigation(filled: &F, given: &F) -> F {
    let left = side(
        given,
        [
            "leftBarButtonItem",
            "leftBarButtonItems",
            "leadingItemGroups",
        ],
        false,
    );
    let mut right = side(
        given,
        [
            "rightBarButtonItem",
            "rightBarButtonItems",
            "trailingItemGroups",
        ],
        true,
    );
    right.extend(members(items(given.at("pinnedTrailingGroup"))));
    let ground = appearance::bar(given);
    let dressed = |values: &[F]| {
        let entries = values
            .iter()
            .map(|v| image(v, ground.at("behindButtons")))
            .collect::<Vec<_>>();
        spaced(join(&entries, picture))
    };
    let mut leading = back(given, &left, ground.at("arrow"))
        .into_iter()
        .collect::<Vec<_>>();
    leading.extend(dressed(&left));
    let center = members(items(given.at("centerItemGroups")))
        .into_iter()
        .map(|v| {
            if let F::List(items) = v {
                glass(&items)
            } else {
                v
            }
        })
        .collect();
    let mut ends = merge(filled, ground.at("slots"));
    ends.put("leading", F::List(leading));
    ends.put("trailing", F::List(dressed(&right)));
    ends.put("center", F::List(center));
    if present(given.at("largeVariant")) {
        for (key, names) in [
            ("title", &["largeTitle"][..]),
            (
                "subtitle",
                &[
                    "largeSubtitleView",
                    "largeAttributedSubtitle",
                    "largeSubtitle",
                ][..],
            ),
        ] {
            if let Some(v) = names.iter().map(|k| given.at(k)).find(|v| present(v)) {
                ends.put(key, F::List(vec![v.clone()]))
            }
        }
    }
    let mut out = F::object([]);
    out.assign("variant", given.field("largeVariant"));
    out.put("numbers", ground.at("numbers").clone());
    out.put("unread", ground.at("unread").clone());
    out.put("slots", nonempty(&ends));
    out
}

pub fn top(items: &[F], bar: &F) -> Option<F> {
    let (last, before) = items.split_last()?;
    let mut more = merge(
        &appearance::appearances(bar),
        &appearance::appearances(args(last)),
    );
    more.assign("previousItem", before.last());
    if flag(bar, "prefersLargeTitles") {
        let mode = items
            .iter()
            .rev()
            .map(|v| word(args(v).at("largeTitleDisplayMode")))
            .find(|v| *v == "never" || table().at("large").has(v))
            .unwrap_or("always");
        more.assign("largeVariant", table().at("large").field(mode))
    }
    Some(if more.pairs().is_empty() {
        last.clone()
    } else {
        patch(last, &more)
    })
}

pub(super) fn bar(filled: &F, given: &F) -> F {
    top(filled.at("content").items(), given).map_or_else(
        || slots(without(filled, &["content"])),
        |v| content(filled, vec![v]),
    )
}

pub(super) fn tabs(filled: &F, given: &F) -> F {
    F::object([
        ("slots", filled.clone()),
        ("numbers", appearance::numbers(given)),
    ])
}

pub(super) fn tools(filled: &F) -> F {
    let items = filled
        .at("content")
        .items()
        .iter()
        .map(|v| image(v, &F::Null))
        .collect::<Vec<_>>();
    content(
        filled,
        spaced(join(&items, |v| space(v).is_none() && picture(v))),
    )
}
