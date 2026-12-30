//! The items of a menu in the bar at the top of a page: an item is an icon or its title, and the
//! last button opens the items that have no room. Both designs draw them alike in their own colors.
use super::*;

const ID: &str = "navigation-bar-actions";

/// A view of the app takes the room that the texts of the bar leave (the toolbar is the platform's
/// own: navigation-bar.toolbar-content of the `android` host).
pub(in super::super) fn with_own_view(root: Js) -> Result<(), Js> {
    append(
        named(root, "titles")?.need("when"),
        on!(["slot:content"], { grow: 0, marginEnd: 4 }),
    );
    let own = js!({
        only: ["slot:content"],
        style: { alignItems: "center", grow: 1, shrink: 1, minWidth: 0 },
    });
    assign(named(root, "content")?, own);
    Ok(())
}

/// The round highlight in the colors of the design.
fn tinted(root: Js) -> Result<(), Js> {
    for one in entries(named(root, "halo")?.need("when")) {
        let color = match string_value(at(one.need("if"), 0)).as_str() {
            "hovered" => text("$rowHovered"),
            "focused" => text("$rowFocused"),
            "pressed" => text("$rowPressed"),
            _ => NONE,
        };
        put(one.need("style"), "background", color)
    }
    Ok(())
}

/// `color`: that of a title, which stands out from the icons beside it. The theme writes titles in
/// capitals (`config_actionMenuItemAllCaps`) and without the letter spacing of a button.
pub(in super::super) fn toolbar_button(from: Js, facts: Facts, color: &str) -> Outcome {
    extended(from.need("views").need("toolbar-button"), |_, root| {
        let titled = facts.view(ID, "ActionMenuItemView", 1)?;
        put(root, "type", text("labelLarge"));
        let side = titled.need("height");
        let beside = number(facts.frame(ID, 1)?, "x") - number(titled, "x");
        assign(
            root.need("style"),
            js!({ minWidth: side, minHeight: side, paddingX: beside }),
        );
        drop_member(root.need("style"), "color");
        drop_member(style_of(root, "icon")?, "color");
        let words = named(root, "label")?;
        let font = facts.label(ID, 1)?.need("font");
        let (size, spacing) = (number(font, "size"), font.need("letterSpacing"));
        let spacing = if spacing == NONE {
            0.
        } else {
            as_number(spacing)
        };
        restyled(
            words,
            js!({
                color: facts.ink(ID, color, 1)?,
                textTransform: "uppercase",
                letterSpacing: size * spacing,
            }),
        );
        let when = js!([
            on!(["variant:primary"], { color: "$onPrimary" }),
            on!(["variant:primary-surface", "!scheme:dark"], { color: "$onPrimary" }),
        ]);
        put(words, "when", when);
        tinted(root)
    })
}

/// It has the color of the icons beside it, which the bar gives.
pub(in super::super) fn menu_button(from: Js, facts: Facts) -> Outcome {
    extended(from.need("views").need("menu-button"), |_, root| {
        let frame = facts.view(ID, "OverflowMenuButton", 0)?;
        let picture = facts.image(ID, "OverflowMenuButton")?;
        let start = number(picture, "x") - number(frame, "x");
        assign(
            root.need("style"),
            js!({ width: frame.need("width"), height: frame.need("height"), paddingStart: start }),
        );
        drop_member(root.need("style"), "color");
        tinted(root)
    })
}
