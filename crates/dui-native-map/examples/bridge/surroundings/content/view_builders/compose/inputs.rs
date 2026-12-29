//! The text fields of the `compose` look: their colors, and the places of the label. An empty
//! field shows its label where the text goes, unless it has the focus or the application keeps
//! the label small (`TextFieldLabelPosition`), and only then its placeholder.
use super::shapes::caret;
use super::*;

const PLAIN: &str = "text-field-compose";
const FRAMED: &str = "text-field.outlined-compose";
const OUTLINED: &str = "variant:outlined";
const FILLED: &str = "!variant:outlined";

/// When the label is small. A part shows while all its conditions hold, so there is one copy
/// of a part for each line.
const SMALL: [&[&str]; 3] = [
    &["slot:text"],
    &["!slot:text", "focused"],
    &["!slot:text", "!focused", "is:label-minimized=1"],
];

fn texts_of(words: &[&str]) -> Js {
    list(&words.iter().map(|one| text(one)).collect::<Vec<_>>())
}
/// A copy of a part that shows under `only` and one of `whens`.
fn copies(out: Js, one: Js, only: &[&str], whens: &[&[&str]]) -> Result<(), Js> {
    for when in whens {
        let copy = clone_value(one)?;
        put(copy, "only", js!([..texts_of(only), ..texts_of(when)]));
        append(out, copy)
    }
    Ok(())
}
fn placeholders(root: Js) -> Outcome {
    let parts = named(root, "texts")?.need("parts");
    Ok(kept(parts, |one| is_named(one, "placeholder")))
}
/// Whether a rule has these conditions and no other.
fn only_when(rule: Js, conditions: &str) -> bool {
    let all: Vec<_> = each(rule.need("if"), "join").map(string_value).collect();
    all.join(",") == conditions
}
fn rule_of(rules: Js, conditions: &str) -> Js {
    found(rules, |one| only_when(one, conditions))
}
/// The conditions of a rule without the one for an outlined field.
fn others(rule: Js) -> Js {
    kept(rule.need("if"), |one| !equal(one, text(OUTLINED)))
}

/// The outline of a field with a small label, in place of the container's own border: the
/// label interrupts its upper side, whatever stands behind the field.
fn broken_outline(container: Js, label: Js, start: f64, gap: Js) -> Outcome {
    let rules = kept(container.need("when"), |rule| {
        when_has(rule, OUTLINED) && {
            let style = rule.need("style");
            truth(style.need("border")) || truth(style.need("borderColor"))
        }
    });
    let radius = rule_of(container.need("when"), OUTLINED)
        .need("style")
        .need("borderRadius");
    let side = |name: &str, sides: [bool; 4], style: Js, parts: Js| {
        let when = array();
        for one in entries(rules) {
            let (from, style) = (one.need("style"), fresh());
            let border = from.need("border");
            if truth(border) {
                let shown = sides.map(|shown| if shown { border } else { numeric(0.) });
                put(style, "border", list(&shown))
            }
            if truth(from.need("borderColor")) {
                put(style, "borderColor", from.need("borderColor"))
            }
            append(when, rule(others(one), style))
        }
        put(style, "height", text("fill"));
        let out = js!({ name: name, style: style, when: when });
        if parts != NONE {
            put(out, "parts", parts)
        }
        out
    };
    let style = label.need("style");
    // What puts the label over the border. A label in the gap of the border needs none of it.
    let words = without(style, &["position", "top", "left", "background"]);
    let inner = js!({
        ..clone_value(without(label, &["only"]))?,
        style: { ..words, paddingX: 0, marginTop: -number(style, "height") / 2. },
    });
    let when = array();
    for one in entries(rules) {
        let border = one.need("style").need("border");
        if truth(border) {
            append(when, rule(others(one), js!({ inset: -as_number(border) })))
        }
    }
    Ok(js!({
        name: "outline",
        style: { inset: 0 },
        // The outline covers the border the container keeps for its room.
        when: when,
        parts: [
            side(
                "start",
                [true, false, true, true],
                js!({
                    width: start,
                    borderTopLeftRadius: radius,
                    borderBottomLeftRadius: radius,
                }),
                NONE,
            ),
            side("gap", [false, false, true, false], js!({ paddingX: gap }), js!([inner])),
            side(
                "end",
                [true, true, true, false],
                js!({ grow: 1, borderTopRightRadius: radius, borderBottomRightRadius: radius }),
                NONE,
            ),
        ],
    }))
}

fn place_labels(root: Js, look: Look) -> Result<(), Js> {
    let container = named(root, "container")?;
    let texts = named(root, "texts")?;
    let outlined = named(texts, "outline-label")?;
    let filled = named(texts, "small-label")?;
    let placeholder = named(texts, "placeholder")?;
    let line = look
        .label("text-field-compose-label", 0)
        .need("frame")
        .need("height");
    let parts = array();
    for one in each(texts.need("parts"), "flatMap") {
        if equal(one, outlined) {
            continue;
        }
        if equal(one, filled) {
            copies(parts, one, &[FILLED], &SMALL)?
        } else if equal(one, placeholder) {
            let whens: [&[&str]; 3] = [
                &["!slot:text", "!slot:label"],
                &["!slot:text", "focused", "slot:label"],
                &[
                    "!slot:text",
                    "!focused",
                    "is:label-minimized=1",
                    "slot:label",
                ],
            ];
            copies(parts, one, &[], &whens)?
        } else {
            append(parts, one)
        }
    }
    // An empty line keeps its room under a small label.
    let empty = js!({ name: "line", style: { height: line } });
    copies(
        parts,
        empty,
        &["slot:label", "!slot:placeholder"],
        &SMALL[1..],
    )?;
    put(texts, "parts", parts);
    // The label on the outline of a field stands half above it, in room of the field's own.
    let label = look
        .label("text-field.outlined-compose-label", 0)
        .need("frame");
    let own = number(look.whole(FRAMED), "height");
    let room = number(label, "y") - (own - as_number(line)) / 2.;
    append(
        change(root, "when"),
        on!([OUTLINED, "slot:label"], { paddingTop: room }),
    );
    let gap = outlined.need("style").need("paddingX");
    let label = js!({
        ..clone_value(outlined)?,
        style: { ..outlined.need("style"), height: room * 2. },
    });
    let inside = number(container.need("style"), "paddingX");
    let broken = broken_outline(container, label, inside - as_number(gap), gap)?;
    let parts = array();
    copies(parts, broken, &[OUTLINED, "slot:label"], &SMALL)?;
    spill(parts, container.need("parts"));
    put(container, "parts", parts);
    for when in SMALL {
        push(
            container,
            "when",
            &[on!([OUTLINED, "slot:label", ..texts_of(when)], { borderColor: "#00000000" })],
        )
    }
    // The outline lies in the room beside the text, and the text keeps its place in any width.
    let rules: Vec<_> = entries(container.need("when")).collect();
    for one in &rules {
        if !(when_has(*one, OUTLINED) && truth(one.need("style").need("border"))) {
            continue;
        }
        let (when, border) = (one.need("if"), number(one.need("style"), "border"));
        push(
            container,
            "when",
            &[rule(when, js!({ paddingX: inside - border }))],
        );
        for side in &rules {
            let style = side.need("style");
            if !(truth(style.need("paddingStart")) || truth(style.need("paddingEnd"))) {
                continue;
            }
            let narrower = fresh();
            for key in entries(keys(style)) {
                set(narrower, key, numeric(as_number(get(style, key)) - border))
            }
            push(
                container,
                "when",
                &[rule(js!([..when, ..side.need("if")]), narrower)],
            )
        }
    }
    // The focused line is a stroke thicker, and the text keeps its place.
    let focused = rule_of(container.need("when"), "focused").need("style");
    let thicker =
        number(focused, "borderBottomWidth") - number(container.need("style"), "borderBottomWidth");
    push(
        container,
        "when",
        &[on!(["focused", FILLED], { paddingTop: thicker })],
    );
    Ok(())
}

/// The caret stands after the text, or where the text will be. The line of the text runs on
/// into it, so it follows the last word of a text of more lines.
fn place_caret(root: Js, look: Look) -> Result<(), Js> {
    let texts = named(root, "texts")?;
    let height = look
        .label("text-field-compose-label", 0)
        .need("frame")
        .need("height");
    let color = look.color("text-field-compose-focused", "cursor")?;
    let words = named(texts, "text")?;
    let after = caret(color, height, 0., js!(["focused", "!is:selecting=1"]));
    restyled(
        after,
        js!({ display: "inline-block", verticalAlign: "top" }),
    );
    let typed = js!({
        name: "typed",
        only: ["slot:text"],
        style: { display: "block" },
        parts: [
            { ..clone_value(words)?, style: { ..words.need("style"), display: "inline" } },
            after,
        ],
    });
    let before = caret(color, height, 0., js!(["focused", "!slot:text"]));
    let line = js!({
        name: "line",
        only: ["focused", "!slot:text", "!slot:label", "!slot:placeholder"],
        style: { height: height },
    });
    let all: Vec<_> = each(texts.need("parts"), "findIndex").collect();
    let first = all.iter().position(|&one| {
        ["placeholder", "content", "line"]
            .iter()
            .any(|name| is_named(one, name))
    });
    let first = first.unwrap_or(all.len().saturating_sub(1));
    let parts = array();
    for (at, &one) in all.iter().enumerate() {
        if at == first {
            append(parts, before);
            append(parts, line)
        }
        append(parts, if equal(one, words) { typed } else { one })
    }
    put(texts, "parts", parts);
    Ok(())
}

/// An empty field of a date picker has a higher line than one with a date. What its line has
/// more stands above the pattern, and the caret is as high as the line.
fn place_date_pattern(root: Js, look: Look) -> Result<(), Js> {
    let height = |id: &str, words: &str| -> Result<f64, Js> {
        let found = look.described(id, |one| {
            equal(one.need("role"), text("Button")) && equal(one.need("text"), text(words))
        })?;
        Ok(number(found.need("frame"), "height"))
    };
    let filled = height("date-picker.input-compose", "01/10/2025")?;
    let more = height("date-picker.input-compose-empty", "")? - filled;
    let taller = |one: Js, name: &str, size: f64| {
        append(
            change(one, "when"),
            on!(["is:date=1", "!slot:text"], { [name]: size + more }),
        )
    };
    let container = named(root, "container")?;
    taller(
        container,
        "minHeight",
        number(container.need("style"), "minHeight"),
    );
    for one in each(named(root, "texts")?.need("parts"), "filter") {
        let only = one.need("only");
        if is_named(one, "caret-place") && only != NONE && includes(only, text("!slot:text")) {
            let caret = strict_get(one.need("parts"), numeric(0.));
            taller(caret, "height", number(caret.need("style"), "height"))
        }
    }
    for one in entries(placeholders(root)?) {
        taller(one, "marginTop", 0.);
        // Half of its letter spacing stands before the pattern
        // (date-picker.input-compose-empty-light@1x and @2x, the first letter).
        let spacing = number(look.label(FRAMED, 0).need("text"), "letterSpacing");
        push(
            one,
            "when",
            &[on!(["is:date=1", "!slot:text"], { textIndent: spacing / 2. })],
        )
    }
    Ok(())
}

/// The texts before and after what is typed, beside the lines of the text. They come and go with
/// the placeholder: an empty field that shows its label in place of the text has none of them
/// (`PrefixSuffixTextPadding` and `prefixSuffixAlphaAnimatable` of
/// <https://github.com/androidx/androidx/blob/androidx-main/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/internal/TextFieldImpl.kt>).
fn place_affixes(root: Js) -> Result<(), Js> {
    let texts = named(root, "texts")?;
    let is_label = |one: Js| is_named(one, "small-label") || is_named(one, "label");
    let affix = |name: &str, side: &str| {
        js!({
            name: name,
            type: "bodyLarge",
            only: ["!slot:label or slot:text or focused or is:label-minimized=1"],
            style: { color: "$onSurfaceVariant", whiteSpace: "nowrap", shrink: 0, [side]: 2 },
            when: [on!(["disabled"], { color: "$onSurfaceVariant/0.38" })],
            slot: name,
        })
    };
    let parts = texts.need("parts");
    let lines = js!({
        name: "lines",
        style: { direction: "column", grow: 1, shrink: 1, minWidth: 0 },
        parts: kept(parts, |one| !is_label(one)),
    });
    let row = js!({
        name: "typed-row",
        parts: [affix("prefix", "paddingEnd"), lines, affix("suffix", "paddingStart")],
    });
    put(texts, "parts", js!([..kept(parts, is_label), row]));
    Ok(())
}

/// A disabled filled field keeps its container, and a field's placeholder takes its color in
/// each state (`TextFieldDefaults.colors`, `OutlinedTextFieldDefaults.colors`).
pub(super) fn text_field(look: Look) -> Outcome {
    extended(look.entry, |_, root| {
        place_labels(root, look)?;
        place_caret(root, look)?;
        place_date_pattern(root, look)?;
        let fill = look.color("text-field-compose-disabled", "disabledContainer")?;
        push(
            named(root, "container")?,
            "when",
            &[on!(["disabled", FILLED], { background: fill })],
        );
        for (variant, id) in [(FILLED, PLAIN), (OUTLINED, FRAMED)] {
            for (state, name) in [
                ("!disabled", "unfocusedPlaceholder"),
                ("focused", "focusedPlaceholder"),
                ("disabled", "disabledPlaceholder"),
            ] {
                let color = look.color(id, name)?;
                for one in entries(placeholders(root)?) {
                    push(one, "when", &[on!([variant, state], { color: color })])
                }
            }
        }
        place_affixes(root)
    })
}
