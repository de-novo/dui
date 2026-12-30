//! Buttons, icon buttons and floating ones.
use super::*;

/// The buttons in a toolbar have no ground. One without a style of its own keeps the sides of a
/// filled button.
const IN_BARS: &str = "toolbar|toolbar-vibrant";
/// The color of the pictures that the host puts into buttons.
const PICTURE: &str = "#3366cc";
const PICTURES: [&str; 2] = ["icon", "content"];

/// A button is at least 88dp wide, one in the row of a dialog 64dp. With the focus an outlined
/// one keeps the color of its line.
pub(super) fn button(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("button"), |_, root| {
        let cancel = facts.view("alert-dialog", "MaterialButton", 0)?;
        let ok = facts.view("alert-dialog", "MaterialButton", 1)?;
        let least = facts.size("button.text")?.need("width");
        put(root.need("style"), "minWidth", least);
        let when = kept(root.need("when"), |one| {
            !(when_has(one, "focused") && when_has(one, "variant:outlined"))
        });
        put(root, "when", when);
        for one in entries(when) {
            let conditions = array();
            for condition in each(one.need("if"), "map") {
                let words = string_value(condition);
                let is_text = words.starts_with("variant:text")
                    || (words.starts_with("!variant:") && words.contains("text"));
                append(
                    conditions,
                    if is_text {
                        text(&format!("{words}|button-bar|{IN_BARS}"))
                    } else {
                        condition
                    },
                )
            }
            put(one, "if", conditions)
        }
        let vibrant = "toolbar.docked-vibrant";
        for (variant, id, color) in [
            ("toolbar", "toolbar.docked", "$onSurfaceVariant"),
            ("toolbar-vibrant", vibrant, "$onPrimaryContainer"),
        ] {
            facts.ink(&format!("{id}-filled"), color, 0)?;
            let ink = facts.ink(&format!("{id}-text"), color, 0)?;
            append(
                when,
                on!([format!("variant:{variant}"), "!disabled"], { color: ink }),
            )
        }
        let filled = format!("{vibrant}-filled");
        let button = facts.view(&filled, "MaterialButton", 0)?;
        let side = number(facts.frame(&filled, 0)?, "x") - number(button, "x");
        append(
            when,
            on!([format!("variant:{IN_BARS}")], { paddingX: side.floor() }),
        );
        let side = number(facts.frame("alert-dialog", 2)?, "x") - number(cancel, "x");
        append(
            when,
            on!(["variant:button-bar"], { minWidth: ok.need("width"), paddingX: side }),
        );
        Ok(())
    })
}

/// The runs of a sampled line in the color of a picture.
fn pictures(row: Js) -> Result<Vec<Js>, Js> {
    let mut out = Vec::new();
    for run in each(row, "filter") {
        if equal(taken(run, 2)?, text(PICTURE)) {
            out.push(run)
        }
    }
    Ok(out)
}
/// How wide the first picture of a sampled line is.
fn picture(row: Js) -> Outcome {
    for run in each(row, "find") {
        if equal(taken(run, 2)?, text(PICTURE)) {
            return taken(run, 1);
        }
    }
    taken(NONE, 1)
}

pub(super) fn icon_button(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("icon-button"), |_, root| {
        let square = picture(facts.probe("icon-button", "row")?)?;
        for name in PICTURES {
            put(style_of(root, name)?, "square", square)
        }
        // A toolbar has its own style for the buttons in it, with a larger picture.
        let larger = picture(facts.probe("toolbar.floating", "row")?)?;
        for name in PICTURES {
            append(
                change(named(root, name)?, "when"),
                on!(["variant:toolbar"], { square: larger }),
            )
        }
        Ok(())
    })
}

/// Color of a floating button to its ground and what stands on it.
const FLOATING: [(&str, &str, &str); 3] = [
    ("secondary", "$secondaryContainer", "$onSecondaryContainer"),
    ("tertiary", "$tertiaryContainer", "$onTertiaryContainer"),
    ("surface", "$surfaceContainerHigh", "$primary"),
];

/// The colors of a floating button and of the layers that its states put over it.
fn colored(root: Js, facts: Facts) -> Result<(), Js> {
    for (name, ground, content) in FLOATING {
        let variants = || js!([format!("variant:{name}|extended-{name}")]);
        facts.paint(&format!("floating-action-button.{name}"), "fill", ground)?;
        facts.ink(
            &format!("floating-action-button.extended-{name}"),
            content,
            0,
        )?;
        append(
            root.need("when"),
            rule(variants(), js!({ background: ground, color: content })),
        );
        for layer in ["hover", "press", "focus"] {
            let layer = named(root, layer)?;
            let share = share_of(layer);
            append(
                change(layer, "when"),
                rule(
                    variants(),
                    js!({ background: format!("{content}/{share}") }),
                ),
            )
        }
    }
    Ok(())
}

/// The newer sizes, which Compose has too.
fn sized(root: Js, facts: Facts, compose: Js) -> Result<(), Js> {
    let added = |one: Js| {
        let conditions = one.need("if");
        length(conditions) == 1
            && matches!(
                string_value(at(conditions, 0)).as_str(),
                "size:medium"
                    | "size:small-extended"
                    | "size:medium-extended"
                    | "size:large-extended"
            )
    };
    let newer = compose.need("floating-action-button").need("root");
    extend_array(root.need("when"), kept(newer.need("when"), added));
    let picture = facts.image("floating-action-button-medium", "FloatingActionButton")?;
    let width = picture.need("width");
    for name in PICTURES {
        append(
            named(root, name)?.need("when"),
            on!(["size:medium"], { square: width }),
        )
    }
    // The text style alone: the letter spacing is the library's own.
    let when = array();
    for one in entries(kept(named(newer, "label")?.need("when"), added)) {
        append(when, js!({ ..one, style: {} }))
    }
    put(named(root, "label")?, "when", when);
    Ok(())
}

pub(super) fn floating(from: Js, facts: Facts) -> Outcome {
    extended(
        from.need("base").need("floating-action-button"),
        |_, root| {
            let picture = facts.image("floating-action-button-large", "FloatingActionButton")?;
            let width = picture.need("width");
            for name in PICTURES {
                append(
                    change(named(root, name)?, "when"),
                    on!(["size:large"], { square: width }),
                )
            }
            let labelled = found(root.need("when"), |one| when_has(one, "slot:label"));
            let least = facts.size("floating-action-button.extended")?.need("width");
            put(labelled.need("style"), "minWidth", least);
            append(
                root.need("when"),
                on!(["slot:label", "!slot:icon"], { paddingStart: 20 }),
            );
            sized(root, facts, from.need("compose"))?;
            colored(root, facts)
        },
    )
}

/// The two halves are 40dp high in views of 48dp, and the group has 10dp above and below them.
pub(super) fn split(from: Js, facts: Facts) -> Outcome {
    extended(from.need("compose").need("split-button"), |_, root| {
        let id = "split-button.filled";
        let first = facts.view(id, "MaterialButton", 0)?;
        let second = facts.view(id, "MaterialButton", 1)?;
        let style = root.need("style");
        drop_member(style, "minInteractiveSize");
        put(style, "paddingY", first.need("y"));
        let gap = number(second, "x") - number(first, "width");
        put(style, "gap", numeric(gap));
        Ok(())
    })
}

pub(super) fn split_leading(from: Js) -> Outcome {
    extended(from.need("compose").need("split-button-leading"), |_, _| {
        Ok(())
    })
}

/// Compose moves the picture to where it looks centred between the two corners; here it stands
/// in the middle.
pub(super) fn split_trailing(from: Js, facts: Facts) -> Outcome {
    extended(
        from.need("compose").need("split-button-trailing"),
        |_, root| {
            let id = "split-button.filled";
            let width = number(facts.view(id, "MaterialButton", 1)?, "width");
            let shown = pictures(facts.probe(id, "middle")?)?;
            let icon = taken(shown.first().copied().unwrap_or(NONE), 1)?;
            let side = numeric((width - as_number(icon)) / 2.);
            // What it opens changes its corners alone.
            put(
                root,
                "parts",
                kept(root.need("parts"), |one| !is_named(one, "checked")),
            );
            let all = js!([root, ..root.need("when")]);
            for one in entries(all) {
                let style = one.need("style");
                for edge in ["paddingStart", "paddingEnd"] {
                    style.need(edge);
                    if own(style, text(edge)) {
                        put(style, edge, side)
                    }
                }
            }
            Ok(())
        },
    )
}
