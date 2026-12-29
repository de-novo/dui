//! Buttons, groups of buttons and floating ones.
use super::*;

const LARGE: &str = "labelLarge";

/// A button is 36dp high in a view of 48dp. Its shadow grows while it is pointed at, has the
/// focus or is touched.
pub(super) fn button(facts: Facts) -> Outcome {
    let (color, surface) = (on_color()?, on_surface()?);
    for state in ["hovered", "pressed", "focused"] {
        let seen = format!("{} over $primary", wash("$onPrimary", color, state));
        facts.paint(&format!("button-{state}"), "fill", &seen)?;
    }
    facts.paint("button-disabled", "fill", "$onSurface/0.12")?;
    for state in ["hovered", "pressed", "focused"] {
        let seen = wash("$primary", surface, state);
        facts.paint(&format!("button.text-{state}"), "fill", &seen)?;
    }
    let clear = "variant:outlined|text|button-bar";
    let states = layers("$onPrimary", color, NONE)?;
    recolored(states, text(clear), "$primary", surface)?;
    // The ripple covers the line of the button too.
    for one in entries(states) {
        append(one.need("when"), on!(["variant:outlined"], { inset: (-1) }))
    }
    let style = js!({
        alignItems: "center",
        justifyContent: "center",
        height: 36,
        minWidth: (need(facts.size("button.text")?, "width")),
        minInteractiveSize: (need(facts.size("button")?, "height")),
        paddingX: (need(facts.frame("button", 0)?, "x")),
        gap: 8,
        borderRadius: 4,
        background: "$primary",
        color: (facts.ink("button", "$onPrimary", 0)?),
        elevation: (facts.elevation("button")?),
    });
    let when = js!([
        (on!(["slot:icon"], { paddingStart: 12 })),
        (on!([clear], { background: "#00000000", color: "$primary" })),
        (on!(["variant:outlined"], { border: 1, borderColor: "$onSurface/0.12", paddingX: 15 })),
        (on!(["variant:outlined", "slot:icon"], { paddingStart: 11 })),
        (on!(["variant:text|button-bar"], { paddingX: 8, gap: 4 })),
        (on!(["variant:button-bar"], {
            minWidth: (need(facts.view("alert-dialog", "MaterialButton", 1)?, "width")),
        })),
        (on!(["hovered"], { elevation: (facts.elevation("button-hovered")?) })),
        (on!(["focused"], { elevation: (facts.elevation("button-focused")?) })),
        (on!(["pressed"], { elevation: (facts.elevation("button-pressed")?) })),
        (on!(["variant:unelevated|outlined|text|button-bar"], { elevation: 0 })),
        (on!(["disabled"], {
            color: (facts.ink("button-disabled", "$onSurface/0.38", 0)?),
            elevation: 0,
        })),
        (on!(["disabled", (format!("!{clear}"))], { background: "$onSurface/0.12" })),
    ]);
    let parts = one_list(&[
        states,
        js!([
            (icon(18, "icon")?),
            (label("content", LARGE, NONE)?),
            (label("label", LARGE, NONE)?),
        ]),
    ]);
    Ok(
        js!({ root: { name: "container", type: "labelLarge", style: style, when: when, parts: parts } }),
    )
}

/// A button of a group. The chosen one has its own line all around, over those next to it.
pub(super) fn segment(facts: Facts) -> Outcome {
    let ends = js!([
        (on!(["first"], { borderTopLeftRadius: 4, borderBottomLeftRadius: 4 })),
        (on!(["last"], { borderTopRightRadius: 4, borderBottomRightRadius: 4 })),
    ]);
    let id = "segmented-control";
    let style = js!({
        alignItems: "center",
        justifyContent: "center",
        height: 36,
        minWidth: (need(facts.view(id, "MaterialButton", 0)?, "width")),
        paddingX: 16,
        color: (facts.ink(id, "$onSurface/0.6", 0)?),
        grow: 1,
    });
    let when = js!([
        (on!(["selected"], {
            background: "$primary/0.08",
            color: (facts.ink(id, "$primary", 1)?),
        })),
        (on!(["disabled"], { color: "$onSurface/0.38" })),
    ]);
    let outline = js!({
        name: "outline",
        only: ["selected"],
        style: { position: "absolute", inset: 0, border: 1, borderColor: "$primary" },
        when: ends,
    });
    let parts = one_list(&[
        layers("$primary", on_surface()?, NONE)?,
        js!([
            outline,
            (icon(18, "selected-icon")?),
            (icon(18, "icon")?),
            (label("content", LARGE, NONE)?),
            (label("label", LARGE, NONE)?),
        ]),
    ]);
    Ok(js!({ root: {
        name: "container",
        type: "labelLarge",
        style: style,
        when: (one_list(&[when, ends])),
        parts: parts,
    } }))
}

pub(super) fn segmented_control(facts: Facts) -> Outcome {
    let id = "segmented-control";
    let first = facts.view(id, "MaterialButton", 0)?;
    let second = facts.view(id, "MaterialButton", 1)?;
    let line = "$onSurface/0.12";
    let height = need(facts.size(id)?, "height");
    let outline = js!({
        name: "outline",
        style: { position: "absolute", inset: 0, border: 1, borderColor: line, borderRadius: 4 },
    });
    let between = js!({
        name: "line",
        only: ["!last"],
        style: { position: "absolute", right: 0, top: 1, bottom: 1, width: 1, background: line },
    });
    let item = js!({
        name: "item",
        repeat: "slot:content",
        when: [(on!(["!first"], { marginStart: (number(second, "x") - number(first, "width")) }))],
        parts: [between, { name: "segment", slot: "item", style: { grow: 1 } }],
    });
    Ok(js!({ root: {
        name: "row",
        style: { height: 36, minInteractiveSize: height },
        parts: [outline, item],
    } }))
}

/// A floating button is a circle in the second color, and one with a text half round.
pub(super) fn floating(facts: Facts) -> Outcome {
    let id = "floating-action-button";
    let long = "floating-action-button.extended";
    let color = on_color()?;
    for state in ["hovered", "pressed", "focused"] {
        let seen = format!("{} over $secondary", wash("$onSecondary", color, state));
        facts.paint(&format!("{id}-{state}"), "fill", &seen)?;
    }
    let extended = facts.size(long)?;
    let picture = need(facts.image(id, "FloatingActionButton")?, "width");
    let raised = |state| facts.elevation(&format!("{id}-{state}"));
    let style = js!({
        alignItems: "center",
        justifyContent: "center",
        height: (need(facts.size(id)?, "height")),
        minWidth: (need(facts.size(id)?, "width")),
        minInteractiveSize: 48,
        gap: 12,
        borderRadius: ROUND,
        background: "$secondary",
        color: (facts.ink(long, "$onSecondary", 0)?),
        elevation: (facts.elevation(id)?),
    });
    let when = js!([
        (on!(["size:small"], { height: 40, minWidth: 40 })),
        (on!(["slot:label"], {
            height: (need(extended, "height")),
            minWidth: (need(extended, "width")),
            paddingX: 20,
        })),
        (on!(["slot:label", "slot:icon"], { paddingStart: 12 })),
        (on!(["hovered"], { elevation: (raised("hovered")?) })),
        (on!(["focused"], { elevation: (raised("focused")?) })),
        (on!(["pressed"], { elevation: (raised("pressed")?) })),
        (on!(["disabled"], {
            background: "$onSurface/0.12",
            color: "$onSurface/0.38",
            elevation: 0,
        })),
    ]);
    let parts = one_list(&[
        layers("$onSecondary", color, NONE)?,
        js!([
            (icon(picture, "icon")?),
            (icon(picture, "content")?),
            (label("label", LARGE, NONE)?),
        ]),
    ]);
    Ok(
        js!({ root: { name: "container", type: "labelLarge", style: style, when: when, parts: parts } }),
    )
}
