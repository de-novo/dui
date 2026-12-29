use super::super::{boxed, node, word};
use super::{
    F, args, class, content, flag, items, joined, merge, patch, present, search, slots, table,
    text, with_args, without,
};

const TOOL: &str = "AppKit.NSToolbarItem";

fn icon(v: &F) -> bool {
    let a = args(v);
    class(v) == "NSToolbarItem"
        && a.has("image")
        && !["title", "label", "view", "badge", "style"]
            .iter()
            .any(|key| a.has(key))
}

fn role(v: &F, key: &str) -> F {
    patch(v, &F::object([("toolbarRole", text(key))]))
}

fn group_icons(values: &[F]) -> Vec<F> {
    let mut out = vec![];
    for group in values.chunk_by(|a, b| icon(a) && icon(b)) {
        if group.len() > 1 {
            out.push(joined(group.iter().map(|v| role(v, "joined")).collect()))
        } else {
            out.extend_from_slice(group)
        }
    }
    out
}

fn space(key: &str) -> F {
    let spaces = table().at("spaces");
    F::object([
        ("type", text("space")),
        (
            "declares",
            F::List(vec![
                spaces.field(key).unwrap_or(spaces.at("flexible")).clone(),
            ]),
        ),
    ])
}

fn spacing(v: &F) -> Option<&'static str> {
    if class(v) != "NSToolbarItem" {
        return None;
    }
    table()
        .at("spaceItems")
        .string(word(args(v).at("itemIdentifier")))
}

fn shown(v: &F, mode: &F) -> F {
    if let Some(key) = spacing(v) {
        return space(key);
    }
    if class(v) == "NSToolbarItem"
        && let Some(k) = table().at("unseen").string(word(mode))
    {
        return with_args(v, without(args(v), &[k]));
    }
    v.clone()
}

pub(super) fn toolbar(filled: &F, given: &F) -> F {
    let items = filled
        .at("content")
        .items()
        .iter()
        .map(|v| shown(v, given.at("displayMode")))
        .collect::<Vec<_>>();
    let chosen = given.at("selectedItemIdentifier");
    if !present(chosen) {
        return content(filled, group_icons(&items));
    }
    let marked = items
        .into_iter()
        .map(|v| {
            if class(&v) != "NSToolbarItem" {
                return v;
            }
            let selected = F::Bool(args(&v).at("itemIdentifier") == chosen);
            role(
                &patch(&v, &F::object([("isSelected", selected)])),
                "selectable",
            )
        })
        .collect();
    content(filled, marked)
}

fn tool(view: &F, style: &str) -> F {
    if class(view) != "Button" {
        return node(TOOL, F::object([("view", view.clone())]));
    }
    let values = args(view);
    let title = values
        .field("_")
        .filter(|v| present(v))
        .or_else(|| values.field("label"));
    let mut rest = without(values, &["_", "label", "systemImage"]);
    if let Some(s) = values.field("systemImage") {
        if style != "titleOnly" {
            rest.put(
                "image",
                node("SwiftUICore.Image", F::object([("systemName", s.clone())])),
            )
        }
        if matches!(style, "titleOnly" | "titleAndIcon") {
            rest.assign("label", title)
        }
    } else {
        rest.assign("title", title)
    }
    let mut out = with_args(view, rest);
    out.put("type", text(TOOL));
    out
}

fn scopes(filled: &F, given: &F) -> Vec<F> {
    let zero = F::numeric(0.);
    let selected = given
        .field("searchScope")
        .filter(|v| present(v))
        .unwrap_or(&zero);
    filled
        .at("scopes")
        .items()
        .iter()
        .enumerate()
        .map(|(i, scope)| {
            let index = F::numeric(i as f64);
            let tag = scope
                .field("tag")
                .or_else(|| args(scope).field("tag"))
                .unwrap_or(&index);
            node(
                TOOL,
                F::object([
                    ("title", scope.clone()),
                    ("toolbarRole", text("scope")),
                    ("isSelected", F::Bool(tag == selected)),
                ]),
            )
        })
        .collect()
}

pub(super) fn page(filled: &F, given: &F) -> F {
    if flag(given, "isFullScreen")
        && !flag(given, "isMenuBarVisible")
        && word(given.at("fullScreenVisibility")) == "onHover"
    {
        let mut rest = F::object([]);
        rest.assign("content", filled.field("content"));
        return F::object([
            ("slots", rest),
            ("numbers", F::object([("frameless", F::numeric(1.))])),
        ]);
    }
    let mut leading = filled.at("leading").items().to_vec();
    let mut center = filled.at("center").items().to_vec();
    let mut trailing = vec![];
    for entry in items(given.at("tools"))
        .iter()
        .filter(|v| !flag(args(v), "isHidden"))
    {
        let holder = matches!(class(entry), "ToolbarItem" | "ToolbarItemGroup");
        let spacer = class(entry) == "ToolbarSpacer";
        let place = (holder || spacer)
            .then(|| {
                table()
                    .at("places")
                    .string(word(args(entry).at("placement")))
            })
            .flatten();
        let end = match place {
            Some("leading") => &mut leading,
            Some("center") => &mut center,
            _ => &mut trailing,
        };
        if spacer {
            end.push(space(word(args(entry).at("_"))));
            continue;
        }
        let views = if holder {
            items(args(entry).at("content"))
        } else {
            std::slice::from_ref(entry)
        };
        end.extend(
            views
                .iter()
                .map(|v| tool(v, word(given.at("toolbarLabelStyle")))),
        )
    }
    let scopes = scopes(filled, given);
    let search = search(filled.at("trailing").items(), &["toolbar"]);
    center.extend(
        search
            .at("center")
            .items()
            .iter()
            .map(|field| patch(field, &F::object([("isInMiddle", F::Bool(true))]))),
    );
    let mut end = group_icons(&trailing);
    end.extend_from_slice(search.at("others").items());
    let mut out = without(filled, &["trailing", "leading", "center", "scopes"]);
    out.put("leading", F::List(group_icons(&leading)));
    out.put("center", F::List(center));
    out.put("trailing", F::List(end));
    out.put("scopes", F::List(scopes));
    if args(given.at("windowToolbarStyle")).at("showsTitle") == &F::Bool(false)
        || word(given.at("windowStyle")) == "hiddenTitleBar"
    {
        out = without(&out, &["title", "subtitle"])
    }
    slots(F::Record(
        out.pairs()
            .iter()
            .filter(|(_, v)| !v.items().is_empty())
            .cloned()
            .collect(),
    ))
}

fn arranged(filled: &mut F) {
    let [bar] = items(filled.at("toolbar")) else {
        return;
    };
    let a = args(bar);
    let (leading, rest): (Vec<_>, Vec<_>) = items(a.at("items"))
        .iter()
        .cloned()
        .partition(|v| class(v) == "NSToolbarItem" && flag(args(v), "isNavigational"));
    let ids = items(a.at("centeredItemIdentifiers"))
        .iter()
        .chain(items(a.at("centeredItemIdentifier")))
        .map(word)
        .collect::<Vec<_>>();
    let centered =
        |v: &F| class(v) == "NSToolbarItem" && ids.contains(&word(args(v).at("itemIdentifier")));
    let first = rest.iter().position(centered);
    if first.is_none() && leading.is_empty() {
        return;
    }
    let mut placed = F::object([]);
    let mut put = |k: &str, group: &[F]| {
        if group.is_empty() {
            return;
        }
        let views = group
            .iter()
            .map(|v| {
                let item = if class(v) == "NSToolbarItem" {
                    with_args(v, without(args(v), &["isNavigational"]))
                } else {
                    v.clone()
                };
                shown(&item, a.at("displayMode"))
            })
            .collect::<Vec<_>>();
        placed.put(k, F::List(group_icons(&views)))
    };
    put("leading", &leading);
    let mut remaining = rest.as_slice();
    if let Some(first) = first {
        let last = rest.iter().rposition(centered).unwrap_or(first);
        put("preceding", &rest[..first]);
        put("center", &rest[first..=last]);
        let after = &rest[last + 1..];
        let free = after
            .iter()
            .position(|item| spacing(item) == Some("flexible"));
        put("following", &after[..free.unwrap_or(after.len())]);
        remaining = free.map_or(&[][..], |i| &after[i + 1..])
    }
    let mut values = without(
        a,
        &["centeredItemIdentifiers", "centeredItemIdentifier", "items"],
    );
    values.put("items", F::List(remaining.to_vec()));
    placed.put("toolbar", F::List(vec![with_args(bar, values)]));
    *filled = merge(filled, &placed)
}

fn cut(items: &[F], height: Option<&F>) -> Vec<F> {
    match height {
        None => items.to_vec(),
        Some(h) if h.number().is_some_and(|n| n > 0.) => items
            .iter()
            .map(|v| {
                boxed(
                    "bar",
                    vec![
                        super::super::pair("maxHeight", h.clone()),
                        super::super::pair("overflowY", text("hidden")),
                    ],
                    vec![v.clone()],
                )
            })
            .collect(),
        Some(_) => vec![],
    }
}

fn below(under: Vec<F>, bars: &[F], visible: bool) -> Vec<F> {
    let mut shown = vec![];
    for bar in bars {
        let given = args(bar);
        let height = given.field(if visible {
            "fullScreenAccessoryViewMaxHeight"
        } else {
            "fullScreenAccessoryViewMinHeight"
        });
        shown.extend(cut(items(given.at("fullScreenAccessoryView")), height))
    }
    for view in &under {
        shown.extend(cut(
            std::slice::from_ref(view),
            (!visible).then(|| args(view).at("fullScreenMinHeight")),
        ))
    }
    shown
}

pub(super) fn window(filled: &F, given: &F) -> F {
    let mut rest = without(filled, &["accessory"]);
    let styles = items(given.at("styleMask"))
        .iter()
        .map(word)
        .collect::<Vec<_>>();
    if given.has("styleMask") && !styles.contains(&"titled") {
        return slots(without(&rest, &["title", "subtitle", "toolbar", "below"]));
    }
    let (beside, under): (Vec<_>, Vec<_>) = filled
        .at("accessory")
        .items()
        .iter()
        .cloned()
        .partition(|v| matches!(word(args(v).at("layoutAttribute")), "trailing" | "right"));
    let under = if styles.contains(&"fullScreen") {
        below(
            under,
            items(rest.at("toolbar")),
            flag(given, "isMenuBarVisible"),
        )
    } else {
        under
    };
    arranged(&mut rest);
    if !beside.is_empty() {
        rest.put("accessory", F::List(beside))
    }
    if !under.is_empty() {
        rest.put("below", F::List(under))
    }
    slots(rest)
}

pub(super) fn group(filled: &F, given: &F) -> F {
    let Some(parts) = given
        .field("titles")
        .filter(|v| present(v))
        .or_else(|| given.field("images").filter(|v| present(v)))
    else {
        let views = filled.at("content").items();
        let icons = !views.is_empty() && views.iter().all(icon);
        let rows = if icons {
            views.iter().map(|v| role(v, "joined")).collect()
        } else {
            views.to_vec()
        };
        let mut out = content(filled, rows);
        out.put("variant", text(if icons { "items" } else { "apart" }));
        return out;
    };
    let field = if present(given.at("titles")) {
        "title"
    } else {
        "image"
    };
    let selected = given.at("selectedIndex").number();
    let rows = parts
        .items()
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let mut a = F::object([(field, v.clone()), ("toolbarRole", text("segment"))]);
            if selected == Some(i as f64) && word(given.at("selectionMode")) != "momentary" {
                a.put("isSelected", F::Bool(true))
            }
            node(TOOL, a)
        })
        .collect::<Vec<_>>();
    if word(given.at("controlRepresentation")) != "collapsed" {
        return content(filled, rows);
    }
    let held = rows
        .get(selected.unwrap_or_default() as usize)
        .map(|v| node(TOOL, without(args(v), &["isSelected"])))
        .into_iter()
        .collect();
    let mut out = content(filled, held);
    out.put("variant", text("collapsed"));
    out
}
