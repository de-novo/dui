//! Checkboxes, radio buttons, switches, chips and groups of buttons.
use super::*;

/// What the finger or the focus is about to change to colors the highlight: a mark that is not
/// checked gets the accent color under the finger and the text color with the focus, and one
/// that is checked the other way round.
fn highlights(root: Js, facts: Facts, id: &str) -> Result<(), Js> {
    let (ink, accent) = ("$onSurface/0.1", "$primary/0.1");
    let states = ["checked", "mixed"];
    let press = named(root, "press")?;
    put(press.need("style"), "background", text(accent));
    let when = list(&states.map(|state| on!([state], { background: ink })));
    put(press, "when", when);
    let focus = named(root, "focus")?;
    let plain = facts.paint(&format!("{id}-focused"), "halo", ink)?;
    put(focus.need("style"), "background", plain);
    let when = array();
    for state in states {
        let color = facts.paint(&format!("{id}-checked-focused"), "halo", accent)?;
        append(when, on!([state], { background: color }))
    }
    put(focus, "when", when);
    Ok(())
}

/// The text of a mark stands 32dp from the start of the view, the mark in the middle of that.
fn labelled(root: Js, facts: Facts, id: &str, only: Option<&str>) -> Result<(), Js> {
    let at = number(facts.frame(&format!("{id}-label"), 0)?, "x");
    let touch = named(root, "touch")?;
    let words = named(root, "label")?;
    put(words, "type", text("bodyMedium"));
    restyled(words, js!({ color: "$onSurface" }));
    restyled(root, js!({ justifyContent: "start" }));
    let square = number(touch.need("style"), "square");
    let start = at / 2. - square / 2.;
    let style = js!({ marginStart: start, marginEnd: at - start - square });
    if let Some(only) = only {
        append(change(touch, "when"), rule(js!([only]), style))
    } else {
        restyled(touch, style)
    }
    Ok(())
}

pub(super) fn checkbox(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("checkbox"), |_, root| {
        highlights(root, facts, "checkbox")?;
        labelled(root, facts, "checkbox", Some("slot:label"))?;
        let bare = on!(["!slot:label"], { justifyContent: "center" });
        put(root, "when", js!([..listed(root.need("when")), bare]));
        put(named(root, "mark")?, "glyph", text("materialCheck"));
        put(named(root, "dash")?, "glyph", text("materialDash"));
        Ok(())
    })
}

/// A radio button without a text stands where one with a text does, not in the middle.
pub(super) fn radio_button(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("radio-button"), |_, root| {
        highlights(root, facts, "radio-button")?;
        labelled(root, facts, "radio-button", None)
    })
}

/// The knob keeps its size under the finger and gets a highlight, which lies below the track.
pub(super) fn switch(from: Js) -> Outcome {
    extended(from.need("base").need("switch"), |_, root| {
        put(named(root, "label")?, "type", text("bodyMedium"));
        let (track, handle) = (named(root, "track")?, named(root, "handle")?);
        let when = js!([
            ..kept(handle.need("when"), |one| !when_has(one, "pressed")),
            on!(["pressed", "!checked", "!disabled"], { background: "$onSurfaceVariant" }),
            on!(["pressed", "checked", "!disabled"], { background: "$primaryContainer" }),
        ]);
        put(handle, "when", when);
        let parts = array();
        for (name, state, token) in [
            ("press", "pressed", "Pressed"),
            ("focus", "focused", "Focused"),
        ] {
            for (checked, color, x) in [
                ("!checked", format!("$switch{token}"), 16),
                ("checked", format!("$switchChecked{token}"), 36),
            ] {
                let only = js!([state, "!disabled", checked]);
                let place = js!({ left: x - 20, top: -4 });
                append(
                    parts,
                    helper("halo", text(name), only, text(&color), place)?,
                )
            }
        }
        let style = track.need("style");
        append(parts, js!({ ..track, name: "track", style: { ..style } }));
        let shape = js!({
            name: "box",
            style: { width: style.need("width"), height: style.need("height") },
            parts: parts,
        });
        assign(track, shape);
        drop_member(track, "when");
        Ok(())
    })
}

pub(super) fn chip(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("chip"), |_, root| {
        let words = facts.frame("chip.filter-selected", 0)?;
        let closed = facts.frame("chip.input", 0)?;
        let (x, width) = (number(closed, "x"), number(closed, "width"));
        let end = number(facts.size("chip.input")?, "width") - x - width;
        let room = helper(
            "paddingOf",
            facts.label("chip.assist", 0)?,
            NONE,
            NONE,
            NONE,
        )?;
        for name in ["label", "content"] {
            // The host draws the text of a chip itself.
            restyled(
                named(root, name)?,
                js!({ fontExtentPadding: room, pixelSnapping: "auto" }),
            )
        }
        let check = named(root, "check")?;
        let icon = number(check.need("style"), "square");
        put(check, "glyph", text("materialChipCheck"));
        let when = kept(root.need("when"), |one| {
            !(when_has(one, "disabled") && when_has(one, "selected"))
        });
        put(root, "when", when);
        // The line of the chip counts to its padding.
        let filter = found(when, |one| {
            when_has(one, "variant:filter") && when_has(one, "selected")
        });
        put(filter.need("style"), "paddingStart", numeric(7.));
        let gap = agrees(6, number(words, "x") - 8. - icon, "the gap after the check")?;
        let after = agrees(7, end - icon - 8. - 1., "the room after the close mark")?;
        let added = js!([
            on!(["variant:filter", "selected"], { gap: gap }),
            on!(["variant:input"], { paddingStart: x - 1., paddingEnd: after }),
            on!(["focused", "!disabled"], { borderColor: "$onSurfaceVariant" }),
            on!(["disabled", "selected"], {
                background: "#00000000",
                borderColor: "$onSurface/0.12",
            }),
        ]);
        extend_array(when, added);
        Ok(())
    })
}

/// Two buttons next to each other share a line, and the chosen one has no mark.
pub(super) fn segment(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("segment"), |_, root| {
        let button = facts.view("segmented-control", "MaterialButton", 0)?;
        let words = facts.frame("segmented-control", 1)?;
        put(
            root,
            "parts",
            kept(root.need("parts"), |one| !is_named(one, "check")),
        );
        let side = facts.frame("button", 0)?.need("x");
        restyled(
            root,
            js!({ minWidth: button.need("width"), paddingX: side, grow: 1 }),
        );
        let when = array();
        for one in each(root.need("when"), "map") {
            let style = without(one.need("style"), &["paddingEnd"]);
            if length(keys(style)) > 0 {
                append(when, js!({ ..one, style: style }))
            }
        }
        put(root, "when", when);
        if number(words, "width") > number(button, "width") {
            fail("a button of the group is narrower than its text")?;
        }
        Ok(())
    })
}

pub(super) fn segmented_control(from: Js) -> Outcome {
    extended(from.need("base").need("segmented-control"), |_, root| {
        let grid = ["display", "gridAutoFlow", "gridAutoColumns"];
        let style = root.need("style");
        style.need(grid[0]);
        if !grid.iter().all(|name| style.yes(name)) {
            fail("the group is no longer a grid")?;
        }
        put(root, "style", without(style, &grid));
        // A button lies over the outline of the one before it, and its own outline is all of the line.
        let item = named(root, "item")?;
        drop_member(item, "slot");
        put(item, "when", js!([on!(["!first"], { marginStart: -1 })]));
        let parts = js!([
            { name: "segment", slot: "item", style: { grow: 1 } },
            {
                name: "line",
                only: ["!first"],
                style: {
                    position: "absolute",
                    left: 0,
                    top: 0,
                    bottom: 0,
                    width: 1,
                    background: "$outline",
                },
                when: [on!(["disabled"], { background: "$onSurface/0.12" })],
            },
        ]);
        put(item, "parts", parts);
        Ok(())
    })
}
