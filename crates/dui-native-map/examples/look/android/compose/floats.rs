//! The floating action buttons of the `compose` look: every size, the ones of a floating
//! toolbar, the one that toggles a menu, and the menu. Each size takes the paddings, the gap,
//! the corner and the text style of the button the host laid out.
use super::*;

const FAB: &str = "floating-action-button";
const TOGGLE: &str = "floating-action-button.toggle-compose";
const MENU: &str = "floating-action-button-menu-compose-expanded";
const EXTENDED: [&str; 3] = ["small-extended", "medium-extended", "large-extended"];

/// The rule of a size that shows an icon alone.
fn icon(look: Look, name: &str) -> Outcome {
    let id = &format!("{FAB}-compose-{name}");
    let own = look.own_or_whole(id);
    Ok(on!([format!("size:{name}")], {
        height: own.need("height"),
        minWidth: own.need("width"),
        borderRadius: look.size(id, &["corner"])?,
    }))
}

/// The rule of a size with a text beside its icon.
fn extended_size(look: Look, name: &str) -> Outcome {
    let id = &format!("{FAB}-compose-{name}");
    let whole = look.whole(id);
    let mark = look.frame(id, "block")?;
    let words = look.typed(id)?.frame;
    let height = whole.need("height");
    let gap = number(words, "x") - number(mark, "x") - number(mark, "width");
    let end = number(whole, "width") - number(words, "x") - number(words, "width");
    Ok(on!([format!("size:{name}")], {
        height: height,
        minWidth: height,
        paddingStart: mark.need("x"),
        gap: gap,
        paddingEnd: end,
        borderRadius: look.size(id, &["corner"])?,
    }))
}

/// The colors of a button that belongs to a floating toolbar. It fills the room it is given:
/// a toolbar gives it more while it is collapsed.
fn of_toolbar(look: Look, variant: &str) -> Outcome {
    let id = &format!("{FAB}.{variant}-compose");
    Ok(on!([format!("variant:{variant}")], {
        width: "fill",
        height: "fill",
        background: look.color(id, "container")?,
        color: look.color(id, "content")?,
    }))
}

/// The button that opens a menu: its corner and its colors at both ends of the animation.
fn toggle(look: Look, state: &str, end: &str, colors: [&str; 2]) -> Outcome {
    Ok(on!(["variant:toggle", state], {
        square: look.size(TOGGLE, &["size", end])?,
        borderRadius: look.size(TOGGLE, &["corner", end])?,
        background: look.color(TOGGLE, colors[0])?,
        color: look.color(TOGGLE, colors[1])?,
    }))
}

pub(super) fn button(look: Look) -> Outcome {
    extended(look.entry, |_, root| {
        let rules = array();
        for name in ["small", "medium", "large"] {
            append(rules, icon(look, name)?)
        }
        for name in EXTENDED {
            append(rules, extended_size(look, name)?)
        }
        for variant in ["standard", "vibrant"] {
            append(rules, of_toolbar(look, variant)?)
        }
        let closed = ["container", "icon"];
        append(rules, toggle(look, "!selected", "unchecked", closed)?);
        let open = ["checkedContainer", "checkedIcon"];
        append(rules, toggle(look, "selected", "checked", open)?);
        need(root.need("when"), "push");
        spill(root.need("when"), rules);
        layers::follow(root)?;
        let labels = array();
        for name in EXTENDED {
            let Typed { kind, style, .. } = look.typed(&format!("{FAB}-compose-{name}"))?;
            append(
                labels,
                js!({ if: [format!("size:{name}")], type: kind, style: style }),
            )
        }
        put(named(root, "label")?, "when", labels);
        // An icon keeps the size the app gives it: the larger buttons only recommend one, and an
        // app animates the icon of a menu's button.
        for name in ["icon", "content"] {
            let fit = |which: &str| on!([which], { square: "fit" });
            let sizes = "size:medium|large|medium-extended|large-extended";
            put(
                named(root, name)?,
                "when",
                js!([fit(sizes), fit("variant:toggle")]),
            )
        }
        Ok(())
    })
}

/// The items over the button, shown while the menu is expanded, aligned to its end
/// or to the side the app names.
pub(super) fn menu(look: Look) -> Outcome {
    let whole = look.whole(MENU);
    let (width, height) = (number(whole, "width"), number(whole, "height"));
    let first = look.frame(MENU, "itemReply")?;
    let second = look.frame(MENU, "itemForward")?;
    let button = look.frame(MENU, "button")?;
    let side = |side: &str| on!([format!("variant:{side}")], { alignItems: side });
    let sides = || js!([side("start"), side("center")]);
    let between = number(second, "y") - number(first, "y") - number(first, "height");
    let gap = number(button, "y") - number(second, "y") - number(second, "height");
    Ok(js!({
        source: "measured",
        root: {
            name: "column",
            style: {
                direction: "column",
                alignItems: "end",
                gap: gap,
                paddingX: width - number(button, "x") - number(button, "width"),
                paddingBottom: height - number(button, "y") - number(button, "height"),
            },
            when: sides(),
            parts: [
                {
                    name: "items",
                    only: ["expanded"],
                    style: { direction: "column", alignItems: "end", gap: between },
                    when: sides(),
                    slot: "content",
                },
                {
                    name: "hidden",
                    only: ["!expanded"],
                    style: { display: "none" },
                    slot: "content",
                },
                { name: "button", slot: "button" },
            ],
        },
    }))
}

/// One action of the menu.
pub(super) fn menu_item(look: Look) -> Outcome {
    let item = look.frame(MENU, "itemReply")?;
    let mark = look.frame(MENU, "blockReply")?;
    let Typed { kind, style, frame } = look.typed(MENU)?;
    let (left, start) = (number(item, "x"), number(mark, "x"));
    let (words, wide) = (number(frame, "x"), number(frame, "width"));
    Ok(js!({
        source: "measured",
        root: {
            name: "container",
            style: {
                alignItems: "center",
                height: item.need("height"),
                paddingStart: start - left,
                gap: words - start - number(mark, "width"),
                paddingEnd: left + number(item, "width") - words - wide,
                borderRadius: ROUND,
                background: look.color(TOGGLE, "container")?,
                color: look.color(TOGGLE, "icon")?,
            },
            parts: [
                { name: "icon", style: { square: mark.need("width") }, slot: "icon" },
                {
                    name: "label",
                    type: kind,
                    style: { ..style, whiteSpace: "nowrap" },
                    slot: "label",
                },
                {
                    name: "content",
                    type: kind,
                    style: { ..style, alignItems: "center" },
                    slot: "content",
                },
            ],
        },
    }))
}
