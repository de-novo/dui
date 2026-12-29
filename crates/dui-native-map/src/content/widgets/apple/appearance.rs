//! Appearance precedence, background slots and the tint of a row icon.
use super::super::{
    layout::present, merge, name, node, pair, placement, text, with_args, without, word,
};
use super::{F, args, table};

pub fn tint(value: &F) -> Option<F> {
    let color = if value.has("type") {
        args(value).string("_")?
    } else {
        value.text()?
    };
    let digits = color.strip_prefix('#')?;
    if !(6..=8).contains(&digits.len()) || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(F::object([
        ("kind", text("color")),
        ("value", text(&color.to_ascii_lowercase())),
    ]))
}

pub fn label(view: &F, rule: &F, color: &F) -> F {
    let given = args(view);
    let class = name(rule);
    let mut rest = without(given, &["systemImage"]);
    let image = given
        .field("systemImage")
        .map(|s| node(class, F::object([("systemName", s.clone())])))
        .or_else(|| given.field("icon").filter(|v| present(v)).cloned());
    let Some(mut icon) = image else {
        return F::object([
            ("label", view.clone()),
            ("hasIcon", F::Bool(given.has("image"))),
        ]);
    };
    if name(&icon) == class && args(&icon).has("systemName") {
        let mut style = rule
            .at("style")
            .pairs()
            .iter()
            .map(|(k, v)| pair(k, v.clone()))
            .collect::<Vec<_>>();
        if present(color) {
            style.push(pair("color", color.clone()))
        }
        style.extend_from_slice(icon.at("declares").items());
        icon.put("declares", F::List(style))
    }
    rest.put("icon", icon);
    F::object([("label", with_args(view, rest)), ("hasIcon", F::Bool(true))])
}

fn full() -> Vec<F> {
    vec![pair("width", text("100%")), pair("height", text("100%"))]
}

pub fn ground(value: &F, alignment: &F) -> Option<F> {
    let view = if let Some(color) = tint(value) {
        let mut style = full();
        style.push(pair("background", color));
        F::object([
            ("type", text("SwiftUICore.Color")),
            ("declares", F::List(style)),
        ])
    } else {
        value.string("type")?;
        value.clone()
    };
    if let Some(place) = alignment.text() {
        placement::aligned(&[view], super::super::last(place), false, &F::Null)
    } else {
        Some(view)
    }
}

fn picture(image: &F, style: Vec<F>) -> F {
    let mut view = node("UIKit.UIImageView", F::object([("image", image.clone())]));
    view.put("declares", F::List(style));
    view
}

pub fn stretched(image: &F, offset: &F) -> Option<F> {
    let height = args(image).at("size").at("height");
    height.number()?;
    let mut style = vec![
        pair("width", text("100%")),
        pair("height", height.clone()),
        pair("replacedContentFit", text("fill")),
    ];
    if present(offset) && offset.number() != Some(0.) {
        style.extend([
            pair("position", text("relative")),
            pair("top", offset.clone()),
        ])
    }
    Some(picture(
        &with_args(image, without(args(image), &["size"])),
        style,
    ))
}

const SOURCES: [&str; 2] = ["scrollEdgeAppearance", "standardAppearance"];

pub fn appearances(values: &F) -> F {
    let mut out = F::object([]);
    for k in SOURCES {
        out.assign(k, values.field(k).filter(|v| present(v)))
    }
    out
}

pub fn numbers(bar: &F) -> F {
    let first = SOURCES
        .iter()
        .map(|k| bar.at(k))
        .find(|v| v.has("type"))
        .unwrap_or(&F::Null);
    let style = word(args(args(first).at("stackedLayoutAppearance")).at("style"));
    table()
        .at("items")
        .string(style)
        .map_or_else(|| F::object([]), |k| F::object([(k, F::numeric(1.))]))
}

fn visible(bar: &F) -> F {
    let edge = bar.at(SOURCES[0]);
    if edge.has("type") {
        return merge(args(edge), &F::Null);
    }
    let base = args(bar.at(SOURCES[1]));
    let mut out = F::object([]);
    for k in ["backIndicatorImage", "buttonAppearance"] {
        out.assign(k, base.field(k).filter(|v| present(v)))
    }
    out
}

fn backdrop(item: &F, values: &F) -> Option<F> {
    let mode = values
        .field("backgroundImageContentMode")
        .map(word)
        .unwrap_or("scaleToFill");
    let fit = table().at("fits").field(mode)?;
    let mut style = full();
    style.push(pair("replacedContentFit", fit.clone()));
    Some(picture(item, style))
}

pub fn bar(values: &F) -> F {
    let shown = visible(values);
    let mut slots = F::object([]);
    let mut numbers = F::object([]);
    let mut unread = vec![];
    let mut slot = |name: &str, item: Option<F>| {
        if let Some(v) = item {
            slots.put(name, F::List(vec![v]))
        }
    };
    if let Some(image) = shown.field("backgroundImage").filter(|v| present(v)) {
        let behind = backdrop(image, &shown);
        if behind.is_none() {
            unread.push(text("backgroundImageContentMode"))
        }
        slot("background", behind)
    } else {
        slot("background", ground(shown.at("backgroundColor"), &F::Null))
    }
    let shadow = shown.at("shadowImage");
    if present(shadow) {
        let under = stretched(shadow, &F::Null);
        if under.is_none() {
            unread.push(text("shadowImage"))
        }
        slot("shadow", under)
    } else {
        slot("line", ground(shown.at("shadowColor"), &F::Null))
    }
    if shown.at("isOpaque") == &F::Bool(true) {
        numbers.put("opaque", F::numeric(1.));
        if !shown.has("shadowColor") && !present(shadow) {
            numbers.put("line", F::numeric(1.))
        }
    }
    let extra = without(
        &shown,
        &[
            "backgroundColor",
            "backgroundImage",
            "backgroundImageContentMode",
            "shadowColor",
            "shadowImage",
            "isOpaque",
            "backIndicatorImage",
            "buttonAppearance",
        ],
    );
    unread.extend(extra.pairs().iter().map(|(k, _)| text(k)));
    let mut out = F::object([("slots", slots), ("numbers", numbers)]);
    out.assign(
        "behindButtons",
        args(args(shown.at("buttonAppearance")).at("normal")).field("backgroundImage"),
    );
    if let Some(image) = shown.field("backIndicatorImage").filter(|v| present(v)) {
        out.put("arrow", picture(image, vec![]))
    }
    out.put("unread", F::List(unread));
    out
}
