//! The buttons of the `compose` look: common and toggle buttons, a split button and its halves,
//! and a group of buttons. Sizes and colors are those the host measured.
use super::*;

const BUTTONS: [(&str, &str); 4] = [
    ("tonal", "button.tonal"),
    ("elevated", "button.elevated"),
    ("outlined", "button.outlined"),
    ("text", "button.text"),
];
/// A toggle button of a group has the variant `toggle-grouped`: a toggle button with the
/// padding of a common one.
const TOGGLES: [(&str, &str); 4] = [
    ("toggle|toggle-grouped", "button.toggle"),
    ("toggle-tonal", "button.toggle-tonal"),
    ("toggle-elevated", "button.toggle-elevated"),
    ("toggle-outlined", "button.toggle-outlined"),
];
const TOGGLE: &str = "variant:toggle|toggle-grouped|toggle-tonal|toggle-elevated|toggle-outlined";

fn ending(disabled: bool) -> (&'static str, &'static str) {
    if disabled {
        ("-disabled", "disabled")
    } else {
        ("", "!disabled")
    }
}

/// What `ButtonDefaults` answers for a case: the fill, the content and, if there is one, the
/// border.
fn filled(look: Look, at: &str) -> Outcome {
    let style = js!({
        background: look.paint(at, &["background"])?,
        color: look.paint(at, &["foreground"])?,
    });
    if truth(look.light(at).need("side")) {
        put(style, "borderColor", look.paint(at, &["side", "color"])?)
    }
    Ok(style)
}

/// A common button's colors per variant, enabled and disabled. The filled button is the one
/// without a variant.
fn common(root: Js, look: Look) -> Result<(), Js> {
    let names = BUTTONS.map(|(name, _)| name).join("|");
    let plain = (format!("!variant:{names}"), "button");
    let others = BUTTONS.map(|(name, id)| (format!("variant:{name}"), id));
    for (variant, id) in std::iter::once(plain).chain(others) {
        for disabled in [false, true] {
            let (ending, state) = ending(disabled);
            let style = filled(look, &format!("{id}-compose{ending}"))?;
            push(root, "when", &[rule(js!([variant.as_str(), state]), style)]);
        }
    }
    Ok(())
}

/// A toggle button: less padding than a common one, a corner that says whether it is selected
/// or pressed, and the colors of the four states.
fn toggled(root: Js, look: Look) -> Result<(), Js> {
    let id = "button.toggle-compose";
    let label = look.label(id, 0).need("frame");
    let corner = |name: &str| look.size(id, &["corners", name]);
    let inside = label.need("x");
    push(
        root,
        "when",
        &[
            on!(["variant:toggle|toggle-tonal|toggle-elevated|toggle-outlined"], {
                paddingX: inside,
            }),
            on!([TOGGLE, "selected"], { borderRadius: corner("checked")? }),
            on!([TOGGLE, "pressed"], { borderRadius: corner("pressed")? }),
            on!(["variant:toggle-elevated", "!disabled"], { elevation: 1 }),
        ],
    );
    for (variant, id) in TOGGLES {
        let id = &format!("{id}-compose");
        for (states, container, content) in [
            (js!(["!selected", "!disabled"]), "container", "content"),
            (
                js!(["selected", "!disabled"]),
                "checkedContainer",
                "checkedContent",
            ),
            (js!(["disabled"]), "disabledContainer", "disabledContent"),
        ] {
            let colors = js!({
                background: look.color(id, container)?,
                color: look.color(id, content)?,
            });
            push(
                root,
                "when",
                &[rule(js!([format!("variant:{variant}"), ..states]), colors)],
            )
        }
    }
    for disabled in [false, true] {
        let (ending, state) = ending(disabled);
        let id = &format!("button.toggle-outlined-compose{ending}");
        let width = look.light(id).need("border").need("width");
        // The padding runs from the border's inner edge, as the look's boxes count it.
        let style = js!({
            border: width,
            borderColor: look.paint(id, &["border", "color"])?,
            paddingX: as_number(inside) - as_number(width),
        });
        push(
            root,
            "when",
            &[rule(
                js!(["variant:toggle-outlined", "!selected", state]),
                style,
            )],
        )
    }
    Ok(())
}

pub(super) fn button(look: Look) -> Outcome {
    extended(look.entry, |_, root| {
        let width = look.size("button-compose", &["minimumSize", "width"])?;
        put(root.need("style"), "minWidth", width);
        common(root, look)?;
        toggled(root, look)?;
        layers::follow(root)
    })
}

/// What both halves of a split button share: a button's height and colors, and the corners
/// `SplitButtonDefaults` answers for the half's place.
struct Half<'a> {
    look: Look<'a>,
    id: String,
    root: Js,
    border: Js,
}
impl<'a> Half<'a> {
    fn new(kind: &str, look: Look<'a>) -> Result<Self, Js> {
        let id = format!("{kind}.filled-compose");
        let height = look.own(&id).need("height");
        let common = look.control("button").need("root");
        let when = array();
        for variant in ["filled", "tonal", "elevated", "outlined"] {
            for disabled in [false, true] {
                let (ending, state) = ending(disabled);
                let style = filled(look, &format!("{kind}.{variant}-compose{ending}"))?;
                append(
                    when,
                    rule(js!([format!("variant:{variant}"), state]), style),
                )
            }
        }
        append(
            when,
            on!(["variant:elevated", "!disabled"], { elevation: 1 }),
        );
        let style = common.need("style");
        let root = js!({
            name: "container",
            type: common.need("type"),
            style: {
                ..centred(),
                height: height,
                minWidth: style.need("minWidth"),
                minInteractiveSize: style.need("minInteractiveSize"),
                borderRadius: look.size(&id, &["corners", "shape"])?,
            },
            when: when,
        });
        put(root, "parts", layers::of(root, look.base)?);
        let border = look.size(&format!("{kind}.outlined-compose"), &["side", "width"])?;
        Ok(Self {
            look,
            id,
            root,
            border,
        })
    }
    fn shape(&self, name: &str) -> Outcome {
        self.look.size(&self.id, &["corners", name])
    }
    fn done(self) -> Js {
        push(
            self.root,
            "parts",
            &[js!({ name: "content", style: { alignItems: "center" }, slot: "content" })],
        );
        js!({ source: "measured", root: self.root })
    }
}

/// The action's half: round at the start, nearly square at the end, rounder there when pressed.
pub(super) fn split_leading(look: Look) -> Outcome {
    let half = Half::new("split-button-leading", look)?;
    let padding = look.size(&half.id, &["padding"])?;
    let border = as_number(half.border);
    let (left, right) = (padding.need("left"), padding.need("right"));
    assign(
        half.root.need("style"),
        js!({ paddingStart: left, paddingEnd: right }),
    );
    push(
        half.root,
        "when",
        &[
            on!(["variant:outlined"], {
                border: half.border,
                paddingStart: as_number(left) - border,
                paddingEnd: as_number(right) - border,
            }),
            on!(["pressed"], { borderRadius: half.shape("pressed")? }),
        ],
    );
    Ok(half.done())
}

/// The menu's half: the mirror of the action's, and round while its menu is open. Its icon
/// stands off the center, towards the straighter side, by as much as the corners ask for.
pub(super) fn split_trailing(look: Look) -> Outcome {
    let half = Half::new("split-button-trailing", look)?;
    let (root, border) = (half.root, as_number(half.border));
    let room = look.own(&half.id);
    let inside = |state: &str, edge: f64| -> Outcome {
        let icon = look.frame(&format!("{}{state}", half.id), "block")?;
        let start = number(icon, "x");
        let end = number(room, "width") - start - number(icon, "width");
        Ok(js!({ paddingStart: start - edge, paddingEnd: end - edge }))
    };
    assign(root.need("style"), inside("", 0.)?);
    push(
        root,
        "when",
        &[on!(["variant:outlined"], { border: half.border })],
    );
    for (states, ending, name) in [
        (&[][..], "", "shape"),
        (&["selected"][..], "-selected", "checked"),
        (&["pressed"][..], "-pressed", "pressed"),
    ] {
        // A half without a measured border keeps its whole padding.
        let line = if half.border == NONE { 0. } else { border };
        for (variant, edge) in [("!variant:outlined", 0.), ("variant:outlined", line)] {
            let conditions = js!([variant]);
            for state in states {
                append(conditions, text(state))
            }
            let style = js!({ ..inside(ending, edge)?, borderRadius: half.shape(name)? });
            push(root, "when", &[rule(conditions, style)])
        }
    }
    // The checked layer covers the minimum interactive size around the half, in its shape.
    let touched = number(root.need("style"), "minInteractiveSize");
    let around = (number(room, "height") - touched) / 2.;
    let checked = layers::layer(
        root,
        text("checked"),
        js!(["selected"]),
        layers::pressed(look.base)?,
        js!({ inset: [around, 0, around, 0] }),
    );
    for (state, name) in [("!pressed", "checked"), ("pressed", "pressed")] {
        // A corner of half the height grows with the layer, one of a fixed size does not.
        let round = array();
        for radius in each(half.shape(name)?, "map") {
            append(
                round,
                if as_number(radius) * 2. >= number(room, "height") {
                    numeric(touched / 2.)
                } else {
                    radius
                },
            )
        }
        push(checked, "when", &[on!([state], { borderRadius: round })]);
    }
    let over = around - border;
    push(
        checked,
        "when",
        &[on!(["variant:outlined"], { inset: [over, -border, over, -border] })],
    );
    push(root, "parts", &[checked]);
    Ok(half.done())
}

/// The two halves side by side, `SplitButtonDefaults.Spacing` apart.
pub(super) fn split_button(look: Look) -> Outcome {
    let gap = look.size("split-button-compose", &["spacing"])?;
    let part =
        |slot: &str| js!({ name: slot, style: { alignItems: "center", gap: gap }, slot: slot });
    Ok(js!({
        source: "measured",
        root: {
            name: "row",
            style: { alignItems: "center", gap: gap },
            parts: [part("leading"), part("trailing"), part("content")],
        },
    }))
}

/// Buttons in a row, `ButtonGroupDefaults.HorizontalArrangement` apart.
pub(super) fn button_group(look: Look) -> Outcome {
    let gap = look.size("button-group-compose", &["spacing"])?;
    Ok(js!({
        source: "measured",
        open: [{ what: "A pressed button of a group grows while its neighbours shrink" }],
        root: { name: "row", style: { alignItems: "center", gap: gap }, slot: "content" },
    }))
}
