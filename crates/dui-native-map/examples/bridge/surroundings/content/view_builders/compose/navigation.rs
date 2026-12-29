//! The expressive navigation of the `compose` look: the short bar, whose items have their icon
//! above or beside the label, the wide rail, collapsed and expanded.
use super::shapes::corners;
use super::*;

struct Item<'a> {
    id: &'a str,
    name: &'a str,
    only: Js,
    beside: bool,
}

/// The indicator behind an icon above its label, in the pictures of a selected item
/// (tab-bar-item.short-compose-selected-light@2x, rows and columns through the icon).
const INDICATOR: (f64, f64) = (56., 32.);

/// Where the indicator of an expanded rail's item starts: the rail's own inset, which a bar
/// does not have (navigation-rail-item.wide-compose-expanded-selected-light@2x, row 60).
fn indicator_start(id: &str) -> f64 {
    if id.starts_with("navigation-rail-item") {
        20.
    } else {
        0.
    }
}

/// What a floating bar's item shares with the one it is drawn from.
struct Drawn {
    item: Js,
    when: Js,
    parts: Js,
}

/// One item, drawn while `only` holds: its icon in an indicator, and its label below it or in
/// the indicator too. A label beside its icon lies on the indicator, so it takes another color
/// than one below it.
fn item(look: Look, item: Item) -> Result<Drawn, Js> {
    let Item {
        id,
        name,
        only,
        beside,
    } = item;
    let color = |name: &str| look.color(id, name);
    let state = |selected: &str, disabled: &str| -> Outcome {
        Ok(js!([
            on!(["selected"], { color: color(selected)? }),
            on!(["disabled"], { color: color(disabled)? }),
        ]))
    };
    let icon_color = color("icon")?;
    let icon_when = state("selectedIcon", "disabledIcon")?;
    let label_color = color("label")?;
    let chosen_label = if beside {
        "selectedLabelStart"
    } else {
        "selectedLabelTop"
    };
    let label_when = state(chosen_label, "disabledLabel")?;
    let indicator = color("selectedIndicator")?;
    let (whole, own) = (look.whole(id), look.own_or_whole(id));
    let mark = look.frame(id, "block")?;
    let words = look.label(id, 0).need("frame");
    let kind = look.typed(id)?.kind;
    let parts = array();
    for slot in ["icon", "content"] {
        append(
            parts,
            js!({
                name: slot,
                style: { square: mark.need("width"), color: icon_color },
                when: clone_value(icon_when)?,
                slot: slot,
            }),
        )
    }
    let label = js!({
        name: "label",
        type: kind,
        style: { whiteSpace: "nowrap", color: label_color },
        when: label_when,
        slot: "label",
    });
    let when = js!([on!(["selected"], { background: indicator })]);
    let layers = layers::colored(look.base, "$onSurface")?;
    if beside {
        let start = indicator_start(id);
        append(parts, label);
        spill(parts, layers);
        let gap = number(words, "x") - number(mark, "x") - number(mark, "width");
        let item = js!({
            name: name,
            only: only,
            style: { paddingStart: start },
            parts: [{
                name: "indicator",
                style: {
                    alignItems: "center",
                    borderRadius: ROUND,
                    height: own.need("height"),
                    paddingX: number(mark, "x") - start,
                    gap: gap,
                },
                when: when,
                parts: parts,
            }],
        });
        return Ok(Drawn { item, when, parts });
    }
    // The label stands at the pixel before the half that the middle leaves: 35 wide, it is at 10
    // in 56 (tab-bar-item.short-compose) and at 30 in 96 (navigation-rail.wide-compose).
    // The indicator is as high as the room between the item's edge and the label, less the gap.
    let (width, height) = INDICATOR;
    let top = number(mark, "y") - (height - number(mark, "height")) / 2.;
    spill(parts, layers);
    restyled(label, js!({ pixelSnapping: "round-half-down" }));
    let item = js!({
        name: name,
        only: only,
        style: {
            direction: "column",
            alignItems: "center",
            paddingTop: top,
            gap: number(words, "y") - top - height,
            minHeight: whole.need("height"),
            minWidth: whole.need("width"),
        },
        parts: [
            {
                name: "indicator",
                style: {
                    alignItems: "center",
                    borderRadius: ROUND,
                    justifyContent: "center",
                    width: width,
                    height: height,
                },
                when: when,
                parts: parts,
            },
            label,
        ],
    });
    Ok(Drawn { item, when, parts })
}

/// An item of a floating bar: its icon and label share one round indicator. Desktop Compose
/// 1.13 does not have it, so the sizes are the published ones of FloatingNavigationBarItem
/// (`floatingBar` of the look's sources) and the colors those of the short bar's item, which
/// it names too.
fn floating_items(look: Look, out: Js) -> Result<(), Js> {
    let from = item(
        look,
        Item {
            id: "tab-bar-item.short-start-compose",
            name: "floating",
            only: NONE,
            beside: true,
        },
    )?;
    for (name, direction, padding, gap) in [
        ("floating", "column", 16, 0),
        ("floating-start", "row", 20, 4),
    ] {
        append(
            out,
            js!({
                name: name,
                source: "floatingBar",
                only: [format!("variant:{name}")],
                style: {
                    direction: direction,
                    paddingX: padding,
                    gap: gap,
                    alignItems: "center",
                    justifyContent: "center",
                    minWidth: 72,
                    minHeight: 56,
                    paddingY: 4,
                    borderRadius: ROUND,
                },
                when: clone_value(from.when)?,
                parts: clone_value(from.parts)?,
            }),
        )
    }
    Ok(())
}

fn no_room() -> Js {
    js!({ padding: 0, paddingTop: 0, paddingBottom: 0, gap: 0 })
}

pub(super) fn tab_bar_item(look: Look) -> Outcome {
    let drawn = array();
    for (variant, name, beside) in [("short", "above", false), ("short-start", "beside", true)] {
        let one = Item {
            id: &format!("tab-bar-item.{variant}-compose"),
            name,
            only: js!([format!("variant:{variant}")]),
            beside,
        };
        append(drawn, item(look, one)?.item)
    }
    floating_items(look, drawn)?;
    let names = "short|short-start|floating|floating-start";
    variants(look.entry, names, js!({ ..no_room(), minWidth: 0 }), drawn)
}

pub(super) fn tab_bar(look: Look) -> Outcome {
    let id = "tab-bar.short-compose";
    extended(look.entry, |_, root| {
        let height = look.whole(id).need("height");
        let background = look.color(id, "container")?;
        let when = change(root, "when");
        append(
            when,
            on!(["variant:short"], {
                height: height,
                gap: 0,
                alignItems: "center",
                flexShareRounding: "device-pixel",
                background: background,
            }),
        );
        // Centered items keep a share of the bar free at both sides, less for each item up to six.
        for others in 0..=6 {
            let only = js!(["variant:short", "has:centered"]);
            if others > 0 {
                append(only, text(&format!("more:content={others}")))
            }
            let free = if others < 6 { 30 - 5 * others } else { 0 };
            append(when, rule(only, js!({ paddingX: { percent: free } })))
        }
        Ok(())
    })
}

pub(super) fn rail_item(look: Look) -> Outcome {
    let id = "navigation-rail-item.wide-compose";
    let above = Item {
        id,
        name: "above",
        only: js!(["variant:wide", "!expanded"]),
        beside: false,
    };
    let aside = Item {
        id: &format!("{id}-expanded"),
        name: "beside",
        only: js!(["variant:wide", "expanded"]),
        beside: true,
    };
    let drawn = js!([item(look, above)?.item, item(look, aside)?.item]);
    let reset = js!({ ..no_room(), minWidth: 0, alignItems: "start" });
    variants(look.entry, "wide", reset, drawn)
}

/// A rail whose width follows `expanded`. An expanded modal rail stands over the screen with a
/// scrim, and the room of the collapsed one stays in the page.
pub(super) fn rail(look: Look) -> Outcome {
    let id = "navigation-rail.wide-compose";
    let modal = "navigation-rail.wide-modal-compose-expanded";
    let color = |name: &str| look.color(modal, name);
    let narrow = look.frame(id, "rail")?.need("width");
    let wide = look.frame(&format!("{id}-expanded"), "rail")?.need("width");
    let header = look.frame(id, "header")?;
    let first = look.frame(id, "itemHome")?;
    let second = look.frame(id, "itemSearch")?;
    let over = || js!(["variant:wide-modal", "expanded"]);
    let below = number(first, "y") - number(header, "y") - number(header, "height");
    let between = number(second, "y") - number(first, "y") - number(first, "height");
    let item = js!({
        name: "item",
        style: {
            minHeight: first.need("height"),
            justifyContent: "center",
            alignItems: "center",
        },
        when: [on!(["expanded"], { minHeight: 0, justifyContent: "start" })],
        repeat: "slot:content",
        slot: "item",
    });
    let panel = js!({
        name: "panel",
        style: {
            direction: "column",
            height: "fill",
            minWidth: narrow,
            paddingTop: header.need("y"),
            background: color("container")?,
            color: color("content")?,
        },
        when: [
            on!(["expanded"], { minWidth: wide }),
            on!([..over()], {
                position: "fixed",
                top: 0,
                bottom: 0,
                left: 0,
                background: color("modalContainer")?,
                color: color("modalContent")?,
                ..corners(look.size(modal, &["corners", "modalExpanded"])?)?,
            }),
        ],
        parts: [
            { name: "header", style: { paddingBottom: below }, slot: "header" },
            {
                name: "items",
                style: { direction: "column", gap: between },
                when: [on!(["expanded"], { gap: 0 })],
                parts: [item],
            },
        ],
    });
    let scrim = js!({
        name: "scrim",
        only: over(),
        style: { position: "fixed", inset: 0, background: color("modalScrim")? },
    });
    let reset = js!({
        ..no_room(),
        alignItems: "stretch",
        width: "fit",
        minWidth: narrow,
        background: "#00000000",
    });
    variants(look.entry, "wide|wide-modal", reset, js!([scrim, panel]))
}
