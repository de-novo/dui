//! The tab bar of iOS 26: a glass capsule in the middle of the bar, with a capsule behind the
//! chosen item. The places of the platter, the pictures and the texts are UIKit's answers; the
//! colors and the chosen item's capsule come from the host's pictures.
use super::*;

const THREE: &str = "tab-bar";
const PAIR: &str = "tab-bar.pair";
const ABOVE: &str = "tab-bar.accessory";
const APART: &str = "tab-bar.search";

/// The capsule and the item it holds: neighbouring items overlap, so an item is wider than
/// the step from one to the next.
struct Sizes {
    platter: Rect,
    inset: f64,
    width: f64,
    step: f64,
    height: f64,
    first: Label,
}
fn sizes(f: &Facts) -> Read<Sizes> {
    let platter = f.parts(THREE)?.at("platter").rect()?;
    let first = label(f, THREE, "One")?;
    let inset = f.probe(THREE, "selected")?.n("y")? - platter.y;
    let width = round(2. * (first.frame.middle_x() - platter.x - inset));
    let step =
        round(label(f, PAIR, "Two")?.frame.middle_x() - label(f, PAIR, "One")?.frame.middle_x());
    Ok(Sizes {
        platter,
        inset,
        width,
        step,
        height: platter.height - 2. * inset,
        first,
    })
}
fn picture(f: &Facts, id: &str) -> Read<Rect> {
    f.parts(id)?.at("pictures").nth(0)?.rect()
}
fn last_picture(f: &Facts, id: &str) -> Read<Rect> {
    f.parts(id)?.at("pictures").last()?.rect()
}

/// The accessory above the bar: a capsule of glass as wide as the bar, which the application's
/// view fills. UIKit stretches that view, so its label says where the capsule is.
fn accessory(f: &Facts) -> Read<F> {
    let Rect { x, y, height, .. } = label(f, ABOVE, "Playing")?.frame;
    let bar = round(picture(f, ABOVE)?.y - picture(f, PAIR)?.y);
    let edge = glass_edge(
        f,
        "tabAccessoryLight",
        &pair(f, ABOVE, "accessoryEdge")?,
        &pair(f, ABOVE, "accessory")?,
    )?;
    let style = obj! {
        height: height, marginBottom: round(bar - y - height), marginStart: x, marginEnd: x, alignItems: "center", borderRadius: height / 2.,
        _: edge, background: f.color("tabAccessoryFill", ABOVE, "accessory")?, color: f.color_of("tabAccessoryText", ABOVE, "ink.Playing")?,
    };
    Ok(obj! { name: "accessory", only: ["slot:accessory"], style: style, slot: "accessory" })
}

pub(super) fn tab_bar(f: &Facts) -> Read<F> {
    let height = f.frame(THREE)?.height;
    let edge = glass_edge(
        f,
        "tabLight",
        &pair(f, THREE, "edge")?,
        &pair(f, THREE, "fill")?,
    )?;
    let glass = obj! { _: edge, background: f.color("tabFill", THREE, "fill")? };
    let Sizes {
        platter,
        inset,
        width,
        step,
        ..
    } = sizes(f)?;
    // The search tab stands in the middle of a circle as high as the capsule of the others.
    let apart =
        round(f.frame(APART)?.width - last_picture(f, APART)?.middle_x() - platter.height / 2.);
    let capsule = obj! { height: platter.height, padding: inset, borderRadius: platter.height / 2., _: glass };
    let item = obj! {
        name: "item",
        style: obj! { width: width, direction: "column" },
        when: [rule(["!first"], obj! { marginStart: round(step - width) })],
        repeat: "slot:content",
        slot: "item",
    };
    let tabs = obj! {
        name: "tabs",
        style: obj! { height: height, justifyContent: "center", alignItems: "start", paddingTop: platter.y },
        when: [rule(["slot:search"], obj! { paddingX: apart })],
        parts: [
            obj! { name: "platter", style: &capsule, parts: [item] },
            obj! { name: "between", only: ["slot:search"], style: obj! { grow: 1 } },
            obj! { name: "search", only: ["slot:search"], style: obj! { width: platter.height, _: capsule }, slot: "search" },
        ],
    };
    let root = obj! {
        name: "bar",
        source: "measured",
        style: obj! { width: "fill", direction: "column" },
        parts: [accessory(f)?, tabs],
    };
    Ok(obj! {
        source: "tabs",
        open: [note(GLASS), unmeasured("The width of an item when all do not fit at their own", &[])],
        root: root,
    })
}

pub(super) fn tab_bar_item(f: &Facts) -> Read<F> {
    let Sizes {
        platter,
        inset,
        height,
        first,
        ..
    } = sizes(f)?;
    let icon = picture(f, THREE)?;
    let badge = f.place(PAIR, "badge")?;
    let number = label(f, PAIR, "New")?;
    let top = f.probe(PAIR, "badgeTop")?.n("y")?;
    let tall = round(2. * (number.frame.y + number.frame.height / 2. - top));
    let other = |one: &&F| {
        one.string("text") == Some("Two")
            && one.at("color").at("light") != first.own.at("color").at("light")
    };
    let plain = f.parts(THREE)?.at("labels").items().iter().find(other);
    let plain = Label::of(plain.ok_or("tab-bar has no plain label Two")?)?;
    let glass = pair(f, THREE, "fill")?;
    let color = |token: &str, name: &str| f.color_over(token, THREE, name, &glass);
    let from = |y: f64| round(y - platter.y - inset);
    let words =
        |label: &Label| Ok::<_, String>(obj! { _: label.font()?, lineHeight: label.frame.height });
    let across = |y: f64| obj! { position: "absolute", top: from(y), left: 0, right: 0, justifyContent: "center" };
    let selected = obj! {
        background: f.color_of("tabSelected", THREE, "selected")?, color: first.own_ink(f, "tabChosen", Some("accentColor"))?,
    };
    // The badge starts at a place of the picture, which stands in the middle.
    let start = obj! { percent: 50, plus: round(badge.x - last_picture(f, PAIR)?.middle_x()) };
    let badge = obj! {
        position: "absolute", top: from(top), left: start, height: tall, minWidth: tall, paddingX: round(number.frame.x - badge.x),
        borderRadius: tall / 2., alignItems: "center", justifyContent: "center", whiteSpace: "nowrap", _: number.font()?, color: "#ffffff",
        background: f.color_of("tabBadge", PAIR, "badge")?,
    };
    let root = obj! {
        name: "item",
        source: "measured",
        style: obj! {
            direction: "column", alignItems: "center", width: "fill", height: height, borderRadius: height / 2., color: color("tabItem", "ink.Two")?,
        },
        when: [rule(["selected"], selected), rule(["disabled"], obj! { color: color("tabDisabled", "icon.281")? })],
        parts: [
            obj! {
                name: "icon",
                style: across(icon.y),
                when: [rule(["variant:search"], obj! { top: from(last_picture(f, APART)?.y) })],
                slot: "icon",
            },
            obj! {
                name: "label",
                only: ["!variant:search"],
                style: obj! { _: across(first.frame.y), whiteSpace: "nowrap", _: words(&plain)? },
                when: [rule(["selected"], words(&first)?)],
                slot: "label",
            },
            obj! { name: "badge", only: ["slot:badge"], style: badge, slot: "badge" },
            obj! { name: "content", slot: "content" },
        ],
    };
    Ok(obj! {
        source: "tabs",
        open: [obj! { if: ["!slot:icon"], what: "An item without a picture, which the UIKit host has not measured" }],
        root: root,
    })
}
