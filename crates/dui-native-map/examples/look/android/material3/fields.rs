//! Text fields and the search bar.
use super::*;

/// Every part of an entry with its parent. A part that `act` refuses goes.
fn walk(one: Js, act: &impl Fn(Js) -> bool) {
    let parts = one.need("parts");
    if absent(parts) {
        put(one, "parts", NONE);
        return;
    }
    let parts = kept(parts, act);
    put(one, "parts", parts);
    for child in entries(parts) {
        walk(child, act)
    }
}

/// The label is drawn by the field itself, on a line without the room a text view adds.
fn line_of(frame: Js) -> Js {
    let height = frame.need("height");
    js!({ height: height, lineHeight: height, fontExtentPadding: "none" })
}

/// What has to follow a box in the middle of a field of `height` to bring it to its place `y`.
fn under(height: f64, frame: Js, y: f64) -> Js {
    js!({ paddingBottom: height - number(frame, "height") - 2. * y })
}

/// Where the texts stand in a field: they are a box in its middle, and get what they are off it.
/// The library draws the `line` under a filled field over it, where our border takes its room.
fn placed(texts: Js, facts: Facts, top: f64, line: Js) -> Result<(), Js> {
    let height = number(facts.size("text-field-text")?, "height");
    let words = facts.frame("text-field-text", 0)?;
    let small = facts.frame("text-field-label-text", 0)?;
    let y = number(words, "y");
    let below = height - y - number(words, "height");
    let above = small.need("y");
    agrees(
        as_number(above) + number(small, "height"),
        words.need("y"),
        "the text begins under its small label",
    )?;
    agrees(below, above, "a small label and its text are in the middle")?;
    let filled = facts.frame("text-field-label", 0)?;
    let outlined = facts.frame("text-field.outlined-label", 0)?;
    let resting = |variant: &str| {
        js!([
            variant,
            "slot:label",
            "!slot:text",
            "!focused",
            "!is:label-minimized=1"
        ])
    };
    let raised = js!({ paddingTop: 0, ..under(height, filled, number(filled, "y")) });
    let when = js!([
        on!(["!variant:outlined"], { paddingTop: line }),
        on!(["!variant:outlined", "!slot:label"], { paddingTop: y - below + as_number(line) }),
        rule(resting("!variant:outlined"), raised),
        rule(
            resting("variant:outlined"),
            under(height, outlined, number(outlined, "y") - top)
        ),
    ]);
    put(texts, "when", when);
    let words = found(texts.need("parts"), |one| is_named(one, "label"));
    restyled(words, line_of(filled));
    Ok(())
}

pub(super) fn text_field(from: Js, facts: Facts) -> Outcome {
    let entry = clone_value(from.need("compose").need("text-field"));
    let root = entry.need("root");
    let line = facts.frame("text-field-text", 0)?.need("height");
    let size = facts.size("text-field-text")?;
    let (width, height) = (number(size, "width"), number(size, "height"));
    let labelled = number(facts.size("text-field.outlined-label")?, "height");
    let top = labelled - height;
    let floating = facts.frame("text-field.outlined-label-text", 0)?;
    // The library's own color of selected text is not measured.
    let selections = array();
    walk(root, &|one| {
        // A disabled outline is as faint as the text.
        for change in entries(listed(one.need("when"))) {
            if when_has(change, "disabled")
                && equal(
                    change.need("style").need("borderColor"),
                    text("$onSurface/0.12"),
                )
            {
                put(change.need("style"), "borderColor", text("$onSurface/0.38"))
            }
        }
        let name = string_value(one.need("name"));
        if name == "caret-place" {
            return false;
        }
        append(selections, one);
        match name.as_str() {
            // The line of the typed text begins and ends as a view of text does.
            "typed" => put(one, "type", text("bodyLarge")),
            "line" => restyled(one, js!({ height: line })),
            "outline-label" => {
                let above = number(floating, "y") - top;
                restyled(one, js!({ ..line_of(floating), marginTop: above }))
            }
            "small-label" => restyled(one, line_of(floating)),
            _ => {}
        }
        true
    });
    for one in entries(selections) {
        drop_member(one, "selection");
    }
    for name in ["outline-label", "small-label"] {
        named(root, name)?;
    }
    let raised = on!(["variant:outlined", "slot:label"], { paddingTop: top });
    put(root, "when", js!([raised]));
    let container = named(root, "container")?;
    let edge = facts.run("text-field-label", "column", "$outline")?;
    let edge = edge.need("length");
    let edge = if truth(edge) { text("$outline") } else { edge };
    restyled(
        container,
        js!({ minHeight: size.need("height"), borderBottomColor: edge }),
    );
    let mark = facts.image("text-field-label-error", "CheckableImageButton")?;
    let raised = facts.image("text-field.outlined-label-error", "CheckableImageButton")?;
    // The outline is a border, which takes its width off the room at the end.
    for (variant, border) in [("!variant:outlined", 0.), ("variant:outlined", 1.)] {
        let end = width - number(mark, "x") - number(mark, "width") - border;
        append(
            container.need("when"),
            on!(["error", "!disabled", variant], { paddingEnd: end }),
        )
    }
    // Half a pixel is left out, so the mark stands a little over the middle.
    let off = height - number(raised, "height") - 2. * (number(raised, "y") - top);
    // An error shows a mark at the end of the field.
    append(
        container.need("parts"),
        js!({
            name: "error-icon",
            only: ["error", "!disabled", "!slot:trailing-icon"],
            style: { square: 24, color: "$error" },
            glyph: "materialError",
            when: [on!(["variant:outlined", "slot:label"], { marginBottom: off })],
        }),
    );
    let border = container.need("style").need("borderBottomWidth");
    placed(named(root, "texts")?, facts, top, border)?;
    let open = js!([
        ..listed(entry.need("open")),
        { if: ["focused"], what: "The blinking line where the text goes on is motion" },
    ]);
    put(entry, "open", open);
    Ok(entry)
}

/// A field whose text is chosen from a menu: `field` with an arrow at its end, in the color
/// `quiet` or, on a disabled one, `disabled`.
pub(in super::super) fn with_arrow(
    field: Js,
    facts: Facts,
    quiet: &str,
    disabled: &str,
) -> Outcome {
    let entry = clone_value(field);
    let root = entry.need("root");
    walk(root, &|one| {
        let only = one.need("only");
        if is_named(one, "trailing-icon")
            || (!absent(only) && includes(only, text("!slot:trailing-icon")))
        {
            return false;
        }
        for change in entries(listed(one.need("when"))) {
            let conditions = kept(change.need("if"), |condition| {
                !equal(condition, text("slot:trailing-icon"))
            });
            put(change, "if", conditions)
        }
        true
    });
    let id = "drop-down-list-label";
    let width = number(facts.size(id)?, "width");
    let picture = facts.image(id, "CheckableImageButton")?;
    let room = width - number(picture, "x") - number(picture, "width");
    agrees(12, room, "the room after the arrow")?;
    append(
        named(root, "container")?.need("parts"),
        js!({
            name: "arrow",
            style: { square: 24, color: quiet },
            when: [
                on!(["focused"], { color: "$primary" }),
                on!(["error"], { color: "$error" }),
                on!(["disabled"], { color: disabled }),
            ],
            glyph: "dropDown",
        }),
    );
    drop_member(entry, "open");
    Ok(entry)
}

pub(super) fn drop_down_list(from: Js, facts: Facts) -> Outcome {
    let field = text_field(from, facts)?;
    with_arrow(field, facts, "$onSurfaceVariant", "$onSurface/0.38")
}

pub(super) fn search_field(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("search-field"), |_, root| {
        let words = facts.label("search-field-placeholder", 0)?;
        let gap = number(words.need("frame"), "x") - 16. - 24.;
        let spacing = words.need("font").need("letterSpacing");
        restyled(
            root,
            js!({ gap: gap, letterSpacing: fallback(spacing, || numeric(0.)) }),
        );
        drop_member(root.need("style"), "elevation");
        put(style_of(root, "leading-icon")?, "color", text("$onSurface"));
        for name in ["text", "placeholder"] {
            restyled(named(root, name)?, js!({ letterSpacing: 0 }))
        }
        Ok(())
    })
}
