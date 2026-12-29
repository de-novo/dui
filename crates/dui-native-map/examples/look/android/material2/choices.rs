//! Checkboxes, radio buttons, switches and chips.
use super::*;

/// Nothing was drawn under a pointer.
fn open(entry: Js) {
    let gap = js!({
        if: ["hovered"],
        what: "The highlight under a pointer was not drawn by the host",
    });
    put(entry, "open", js!([gap]))
}

/// The highlight of a mark: gray, and in the second color once it is checked.
fn touches() -> [(&'static str, Js, &'static str, &'static str); 2] {
    [
        (
            "press",
            js!(["pressed", "!disabled"]),
            "$pressed",
            "$checkedPressed",
        ),
        (
            "focus",
            js!(["focused", "!disabled", "!pressed"]),
            "$focused",
            "$secondary/0.12",
        ),
    ]
}
fn highlighted(target: Js) {
    let parts = array();
    for (name, only, plain, checked) in touches() {
        let one = js!({
            name: name,
            only: only,
            style: { inset: 0, borderRadius: ROUND, background: plain },
            when: [(on!(["checked"], { background: checked }))],
        });
        append(parts, one)
    }
    let known = target.need("parts");
    known.need("filter");
    for one in entries(known) {
        let name = one.need("name");
        if !["hover", "press", "focus"]
            .iter()
            .any(|layer| equal(name, text(layer)))
        {
            append(parts, one)
        }
    }
    put(target, "parts", parts)
}

/// The line of a mark lets nothing through: it is mixed with the color of the page.
fn lined(facts: Facts, id: &str, x: f64) -> Result<(), Js> {
    for (state, color) in [
        ("", "$mark"),
        ("-disabled", "$markDisabled"),
        ("-checked", "$secondary"),
        ("-checked-disabled", "$markDisabled"),
    ] {
        let case = format!("{id}{state}");
        for scheme in ["light", "dark"].map(text) {
            let row = facts.ask("probe", &[text(&case), text("row"), scheme])?;
            row.need("find");
            let mut paint = None;
            for run in entries(row) {
                let start = as_number(taken(run, 0)?);
                if start <= x && x < start + as_number(at(run, 1)) {
                    paint = Some(at(run, 2));
                    break;
                }
            }
            let paint = match paint {
                Some(paint) => paint,
                None => taken(NONE, 2)?,
            };
            if !truth(facts.ask("shows", &[text(color), paint, scheme])?) {
                fail(&format!("{case} is not {color}"))?;
            }
        }
    }
    Ok(())
}

/// The box is one picture with a hole where the mark is, and a mixed one looks as if nothing
/// was chosen.
pub(super) fn checkbox(from: Js, facts: Facts) -> Outcome {
    lined(facts, "checkbox", 15.5)?;
    extended(from.need("newer").need("checkbox"), |entry, root| {
        highlighted(named(root, "touch")?);
        let mark = named(root, "box")?;
        let style = js!({
            alignItems: "center",
            justifyContent: "center",
            square: 18,
            borderRadius: 2,
        });
        put(mark, "style", style);
        drop_member(mark, "when");
        let ring = js!({
            name: "ring",
            only: ["!checked"],
            style: { inset: 0, borderRadius: 2, border: 2, borderColor: "$mark" },
            when: [(on!(["disabled"], { borderColor: "$markDisabled" }))],
        });
        let fill = js!({
            name: "fill",
            only: ["checked"],
            style: { inset: 0, color: "$secondary" },
            when: [(on!(["disabled"], { color: "$markDisabled" }))],
            glyph: "checkedBox",
        });
        put(mark, "parts", js!([ring, fill]));
        open(entry);
        Ok(())
    })
}

pub(super) fn radio_button(from: Js, facts: Facts) -> Outcome {
    lined(facts, "radio-button", 7.)?;
    extended(from.need("newer").need("radio-button"), |entry, root| {
        highlighted(named(root, "touch")?);
        let (ring, dot) = (named(root, "ring")?, named(root, "dot")?);
        put(ring.need("style"), "borderColor", text("$mark"));
        let when = js!([
            (on!(["checked"], { borderColor: "$secondary" })),
            (on!(["disabled"], { borderColor: "$markDisabled" })),
        ]);
        put(ring, "when", when);
        put(dot.need("style"), "background", text("$secondary"));
        let disabled = on!(["disabled"], { background: "$markDisabled" });
        put(dot, "when", js!([disabled]));
        open(entry);
        Ok(())
    })
}

/// The switch of appcompat in the colors of the library: a knob over a lower track.
pub(super) fn switch(from: Js, facts: Facts) -> Outcome {
    let size = facts.size("switch")?;
    let width = need(size, "width");
    facts.paint("switch-disabled", "thumb", "$switchThumb")?;
    let entry = clone_value(from.need("views").need("switch"));
    let root = entry.need("root");
    let style = js!({
        minHeight: (need(size, "height")),
        minWidth: width,
        color: "$onSurface",
    });
    assign(root.need("style"), style);
    let when = js!([
        (on!(["!slot:label|content"], { justifyContent: "end" })),
        (on!(["disabled"], { color: "$onSurface/0.38" })),
    ]);
    put(root, "when", when);
    for name in ["label", "content"] {
        put(named(root, name)?, "type", text("bodyMedium"))
    }
    put(style_of(root, "label")?, "letterSpacing", numeric(0.));
    let (mark, track, thumb) = (
        named(root, "box")?,
        named(root, "track")?,
        named(root, "thumb")?,
    );
    let whole = number(facts.size("switch-label")?, "width");
    let room = whole - number(facts.frame("switch-label", 0)?, "width");
    put(mark, "style", js!({ width: room, height: 20 }));
    restyled(
        track,
        js!({ left: 4, width: 32, top: 3, background: "$switchTrack" }),
    );
    let when = js!([
        (on!(["checked"], { background: "$switchTrackChecked" })),
        (on!(["disabled"], { background: "$switchTrackDisabled" })),
        (on!(["disabled", "checked"], { background: "$switchTrackCheckedDisabled" })),
    ]);
    put(track, "when", when);
    restyled(thumb, js!({ left: 0, top: 0, background: "$switchThumb" }));
    let when = js!([
        (on!(["checked"], { left: 20, background: "$switchThumbChecked" })),
        (on!(["disabled", "checked"], { background: "$switchThumbCheckedDisabled" })),
    ]);
    put(thumb, "when", when);
    let parts = array();
    for (name, only, plain, checked) in touches() {
        for (state, color, left) in [("!checked", plain, -10), ("checked", checked, 10)] {
            let only = one_list(&[only, js!([state])]);
            let place = js!({ left: left, top: (-10) });
            append(parts, helper("halo", text(name), only, text(color), place)?)
        }
    }
    append(parts, track);
    append(parts, thumb);
    put(mark, "parts", parts);
    open(entry);
    Ok(entry)
}

/// The mark of a chosen chip: a plain check, or one in a gray circle on a chip of the user's.
fn marks() -> Js {
    let only = |variant: &str| js!([variant, "selected", "!slot:icon|avatar"]);
    js!([
        {
            name: "check",
            only: (only("variant:filter")),
            style: { square: 24, color: "#000000" },
            glyph: "chipCheck",
        },
        {
            name: "check",
            only: (only("!variant:filter|choice")),
            style: { square: 24, borderRadius: ROUND, background: "#19191980", color: "#ffffff" },
            parts: [{ name: "mark", style: { square: 24 }, glyph: "chipCircledCheck" }],
        },
    ])
}

pub(super) fn chip(facts: Facts) -> Outcome {
    let id = "chip.assist";
    let side = need(facts.frame(id, 0)?, "x");
    let chosen = facts.frame("chip.filter-selected", 0)?;
    // A chip is opaque and round, so its layers do not take the corner of what holds them.
    let shares = js!({ hovered: 0.04, pressed: 0.1, focused: 0.12 });
    let states = layers("$onSurface", shares, js!({ borderRadius: ROUND }))?;
    for (case, color) in [
        ("chip.assist-focused", "$onSurface/0.12 over $chip"),
        ("chip.assist-pressed", "$onSurface/0.1 over $chip"),
        ("chip.filter-selected-disabled", "$chipDisabled"),
        ("chip.input-selected", "$chipSelected"),
    ] {
        facts.paint(case, "fill", color)?;
    }
    let style = js!({
        alignItems: "center",
        justifyContent: "center",
        height: 32,
        minInteractiveSize: (need(facts.size(id)?, "height")),
        paddingX: side,
        gap: 8,
        borderRadius: ROUND,
        background: "$chip",
        color: (facts.ink(id, "$onChip", 0)?),
    });
    let when = js!([
        (on!(["slot:icon|avatar"], { paddingStart: 4 })),
        (on!(["selected", "!variant:choice"], {
            background: "$chipSelected",
            paddingStart: (number(chosen, "x") - 24. - 8.),
        })),
        (on!(["selected", "variant:choice"], {
            background: "$chipChosen",
            color: (facts.ink("chip.choice-selected", "$primary", 0)?),
        })),
        (on!(["variant:input"], { paddingEnd: 8 })),
        (on!(["pressed"], {
            elevation: (need(facts.node("chip.assist-pressed", "Chip")?, "elevation")),
        })),
        (on!(["disabled"], {
            background: "$chipDisabled",
            color: (facts.ink("chip.assist-disabled", "$onChipDisabled", 0)?),
            elevation: 0,
        })),
    ]);
    let words = |name| {
        let own = helper("self", NONE, NONE, NONE, NONE)?;
        label(
            name,
            "bodyMedium",
            spread(js!({ fontExtentPadding: "none" }), own),
        )
    };
    let avatar = js!({
        name: "avatar",
        slot: "avatar",
        style: { square: 24, borderRadius: ROUND, overflow: "hidden" },
    });
    let remove = js!({
        name: "remove",
        only: ["variant:input", "!slot:trailing-icon"],
        style: { square: 18, color: "$onChip" },
        when: [
            (on!(["pressed"], { color: "$onSurface" })),
            (on!(["focused"], { color: "$onSurface" })),
            (on!(["hovered"], { color: "$onSurface" })),
            (on!(["disabled"], { color: "$onSurface/0.21" })),
        ],
        glyph: "chipClose",
    });
    let parts = one_list(&[
        states,
        js!([avatar, { name: "icon", slot: "icon", style: { square: 24 } }]),
        marks(),
        js!([
            (words("content")?),
            (words("label")?),
            { name: "trailing-icon", slot: "trailing-icon", style: { square: 18 } },
            remove,
        ]),
    ]);
    Ok(
        js!({ root: { name: "container", type: "bodyMedium", style: style, when: when, parts: parts } }),
    )
}
