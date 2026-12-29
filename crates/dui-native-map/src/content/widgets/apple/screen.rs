//! Collect toolbar entries before grouping neighbors. Equal placement ranks
//! preserve source order, including explicit spacers between buttons.
use super::super::{name, node, pair, placement, word};
use super::{
    F, args, class, content, flag, items, mobile, patch, present, search, slots, table, text,
    without,
};

fn symbol(a: &F) -> Option<F> {
    a.field("systemImage")
        .map(|s| node("SwiftUICore.Image", F::object([("systemName", s.clone())])))
        .or_else(|| a.field("image").cloned())
}

fn title(a: &F) -> Option<&F> {
    a.field("_")
        .filter(|v| present(v))
        .or_else(|| a.field("label"))
}

fn tool(v: &F, placement: &str, edit: &F) -> F {
    let a = args(v);
    if class(v) == "EditButton" {
        let mode = a
            .field("editMode")
            .or_else(|| v.at("environment").field("editMode"))
            .unwrap_or(edit);
        let k = if matches!(word(mode), "" | "inactive") {
            "edit"
        } else {
            "done"
        };
        return node(mobile::ITEM, F::object([("systemItem", text(k))]));
    }
    if !matches!(class(v), "Button" | "Menu") {
        return node(mobile::ITEM, F::object([("customView", v.clone())]));
    }
    let icon = symbol(a);
    let has_image = icon.as_ref().is_some_and(present);
    let mut values = F::object([]);
    if !has_image {
        values.assign("title", title(a))
    }
    values.assign("image", icon.as_ref());
    if icon.is_none() && title(a).is_none() {
        match word(a.at("role")) {
            "confirm" => values.put("systemItem", text("done")),
            "cancel" | "close" => values.put("systemItem", text("close")),
            _ => {}
        }
    }
    if matches!(
        word(a.at("buttonStyle")),
        "borderedProminent" | "glassProminent"
    ) {
        values.put("style", text("prominent"))
    }
    for k in ["tint", "disabled", "badge"] {
        values.assign(k, a.field(k))
    }
    let mut out = node(mobile::ITEM, values);
    if placement == "confirmationAction" && !has_image {
        out.put(
            "declares",
            F::List(vec![pair("fontWeight", F::numeric(600.))]),
        )
    }
    out
}

struct Entry {
    place: &'static str,
    rank: u8,
    item: F,
    more: bool,
}

fn collect(given: &F) -> Vec<Entry> {
    let mut entries = vec![];
    for v in items(given.at("tools"))
        .iter()
        .filter(|v| v.string("type").is_some() && !flag(args(v), "isHidden"))
    {
        let holder = matches!(
            class(v),
            "ToolbarItem" | "ToolbarItemGroup" | "ToolbarSpacer"
        );
        let label = if holder && args(v).has("placement") {
            word(args(v).at("placement"))
        } else {
            "automatic"
        };
        if class(v) == "ToolbarTitleMenu" {
            entries.push(Entry {
                place: "menu",
                rank: 0,
                item: F::Null,
                more: false,
            });
            continue;
        }
        let [end, turn] = table().at("ends").at(label).items() else {
            continue;
        };
        let place = end.text().unwrap_or_default();
        let rank = turn.number().unwrap_or_default() as u8;
        if class(v) == "ToolbarSpacer" {
            let spacing = if word(args(v).at("_")) == "fixed" {
                "fixedSpace"
            } else {
                "flexibleSpace"
            };
            entries.push(Entry {
                place,
                rank,
                item: F::object([("type", text(spacing))]),
                more: false,
            });
            continue;
        }
        if label == "secondaryAction" {
            let image = node(
                "SwiftUICore.Image",
                F::object([("systemName", text("ellipsis"))]),
            );
            entries.push(Entry {
                place,
                rank,
                item: node(mobile::ITEM, F::object([("image", image)])),
                more: true,
            });
            continue;
        }
        let views = if holder {
            items(args(v).at("content"))
        } else {
            std::slice::from_ref(v)
        };
        let bare = word(args(v).at("sharedBackgroundVisibility")) == "hidden";
        for view in views {
            let item = if matches!(place, "title" | "subtitle" | "largeTitle" | "largeSubtitle") {
                view.clone()
            } else {
                let button = tool(view, label, given.at("editMode"));
                if bare {
                    patch(
                        &button,
                        &F::object([("hidesSharedBackground", F::Bool(true))]),
                    )
                } else {
                    button
                }
            };
            entries.push(Entry {
                place,
                rank,
                item,
                more: false,
            })
        }
    }
    entries
}

fn end(entries: &[Entry], place: &str) -> Vec<F> {
    let mut mine = entries
        .iter()
        .filter(|v| v.place == place)
        .collect::<Vec<_>>();
    mine.sort_by_key(|v| v.rank);
    let mut more = false;
    let values = mine
        .into_iter()
        .filter(|v| !v.more || !std::mem::replace(&mut more, true))
        .map(|v| v.item.clone())
        .collect::<Vec<_>>();
    mobile::join(&values, |v| {
        mobile::space(v).is_none()
            && !mobile::prominent(v)
            && mobile::system(v) != "close"
            && !flag(args(v), "hidesSharedBackground")
    })
}

fn bottom(entries: &[Entry]) -> Option<F> {
    let mut items = end(entries, "bottom");
    let status = end(entries, "status");
    if items.is_empty() && status.is_empty() {
        return None;
    }
    let space = node("UIKit.UIBarButtonItem.flexibleSpace", F::object([]));
    for item in &mut items {
        if mobile::space(item) == Some("flexibleSpace") {
            *item = space.clone()
        }
    }
    if !status.is_empty() && !items.is_empty() {
        let mut between = vec![space.clone()];
        between.extend(status);
        between.push(space);
        items.splice(1..1, between);
    } else {
        items.extend(status)
    }
    Some(node(
        "UIKit.UIToolbar",
        F::object([("items", F::List(items))]),
    ))
}

pub(super) fn screen(filled: &F, given: &F) -> F {
    let entries = collect(given);
    let inline = word(given.at("displayMode")) == "inline";
    let mut out = without(filled, &["leading", "trailing", "content"]);
    let text_at = |place: &str| {
        entries
            .iter()
            .find(|e| e.place == place)
            .map(|e| e.item.clone())
    };
    for (key, large) in [("title", "largeTitle"), ("subtitle", "largeSubtitle")] {
        if let Some(v) = text_at(if inline { key } else { large }) {
            out.put(key, F::List(vec![v]))
        }
    }
    let search = search(filled.at("content").items(), &[]);
    let mut center = vec![];
    if !inline && let Some(title) = text_at("title") {
        center.push(title)
    }
    center.extend_from_slice(search.at("center").items());
    out.put("center", F::List(center));
    for k in ["leading", "trailing"] {
        let own = filled.at(k).items();
        let mut tools = end(&entries, k);
        tools.retain(|v| mobile::space(v).is_none());
        out.put(
            k,
            F::List(if k == "leading" {
                [own, &tools].concat()
            } else {
                [tools.as_slice(), own].concat()
            }),
        )
    }
    let mut page = search.at("others").items().to_vec();
    let hidden = word(given.at("barVisibility")) == "hidden"
        && items(given.at("visibleBar"))
            .iter()
            .any(|v| word(v) == "bottomBar");
    if !hidden
        && !page.is_empty()
        && let Some(bar) = bottom(&entries)
    {
        let view = if page.len() > 1 {
            F::object([("type", text("page")), ("children", F::List(page))])
        } else {
            page.remove(0)
        };
        page = placement::beside(&view, &[bar], "bottom", "fill", &F::numeric(0.))
            .into_iter()
            .collect()
    }
    out.put("content", F::List(page));
    let mut numbers = F::object([]);
    if entries.iter().any(|entry| entry.place == "menu") {
        numbers.put("menu", F::numeric(1.))
    }
    F::object([("numbers", numbers), ("slots", mobile::nonempty(&out))])
}

fn segment(view: &F) -> F {
    if class(view) != "Button" {
        return view.clone();
    }
    let given = args(view);
    let mut control = F::object([("kind", text("segment"))]);
    if flag(given, "disabled") {
        control.put("numbers", F::object([("off", F::numeric(1.))]))
    }
    let filled = if let Some(icon) = symbol(given).filter(present) {
        F::object([("icon", F::List(vec![icon]))])
    } else {
        F::object([(
            "label",
            F::List(title(given).map(items).unwrap_or_default().to_vec()),
        )])
    };
    F::object([
        ("type", text(name(view))),
        ("control", control),
        ("slots", filled),
    ])
}

pub(super) fn segments(filled: &F, given: &F) -> F {
    if !matches!(
        word(given.at("controlGroupStyle")),
        "" | "automatic" | "navigation"
    ) {
        return slots(without(filled, &["content"]));
    }
    content(
        &without(filled, &["label"]),
        filled.at("content").items().iter().map(segment).collect(),
    )
}

pub(super) fn controls(filled: &F, given: &F) -> F {
    let views = filled.at("content").items();
    match word(given.at("controlGroupStyle")) {
        "" | "automatic" => segments(filled, given),
        "navigation" => content(filled, views.to_vec()),
        _ => {
            let mut out = without(filled, &["content"]);
            out.put("menu", F::List(views.to_vec()));
            slots(out)
        }
    }
}

pub(super) fn files(filled: &F) -> F {
    let leading = mobile::spaced(mobile::join(
        &mobile::members(filled.at("leading").items()),
        mobile::picture,
    ));
    let trailing = filled
        .at("trailing")
        .items()
        .iter()
        .map(mobile::shared)
        .collect::<Vec<_>>();
    let mut out = without(filled, &["leading", "trailing"]);
    for (k, end) in [("leading", leading), ("trailing", trailing)] {
        if !end.is_empty() {
            out.put(k, F::List(end))
        }
    }
    slots(out)
}
