//! The list items, the grouped menus and the icon buttons of the `compose` look.
use super::shapes::corners;
use super::*;

const FILLED: [&str; 2] = ["filled", "tonal"];
const BARE: &str = "!variant:filled|tonal";

/// A circle that fills its box, in the current color.
pub(super) fn disc() -> Js {
    js!({ viewBox: "0 0 2 2", d: "M1 0A1 1 0 0 1 1 2A1 1 0 0 1 1 0Z", source: "measured" })
}

/// A plain icon button and an outlined one draw in the content color around them
/// (`LocalContentColor`), so what lies over the container is drawn in the current color too,
/// and what is disabled fades.
pub(super) fn icon_button(look: Look) -> Outcome {
    extended(look.entry, |_, root| {
        let container = named(root, "container")?;
        drop_member(container.need("style"), "color");
        let disabled = look.size("icon-button-compose", &["colors", "disabledContent"])?;
        let faded = rounded(tokens::faded(disabled)?, 100.);
        let line = look
            .size("icon-button.outlined-compose", &["border"])?
            .need("width");
        let when = kept(container.need("when"), |rule| when_has(rule, "selected"));
        append(when, on!([BARE, "disabled"], { opacity: faded }));
        for variant in FILLED {
            let id = &format!("icon-button.{variant}-compose");
            append(
                when,
                on!([format!("variant:{variant}")], {
                    background: look.color(id, "container")?,
                    color: look.color(id, "content")?,
                }),
            );
            append(
                when,
                on!([format!("variant:{variant}"), "disabled"], {
                    background: look.color(id, "disabledContainer")?,
                    color: look.color(id, "disabledContent")?,
                }),
            );
        }
        put(container, "when", when);
        let parts = array();
        for one in each(container.need("parts"), "map") {
            one.need("name");
            append(
                parts,
                if layers::is_layer(one) {
                    js!({
                        name: one.need("name"),
                        only: one.need("only"),
                        style: { inset: 0, opacity: layers::opacity(one)? },
                        glyph: "composeDisc",
                    })
                } else {
                    one
                },
            )
        }
        let outer = container.need("style").need("square");
        append(
            parts,
            js!({
                name: "outline",
                only: ["variant:outlined"],
                style: { inset: 0 },
                arc: { size: outer, stroke: line, from: 0, to: 1 },
            }),
        );
        put(container, "parts", parts);
        Ok(())
    })
}

/// A `ListItem`: the row in the color of the surface, whose lines decide how high it is. The
/// highest one holds its content at the top.
const PLAIN: &str = "list-row-compose";
const UNLESS: &str = "!variant:segmented";
/// The segmented rows almost touch. Their corners say where in the list they are, and round
/// off while a row is chosen or touched.
const ROW: &str = "list-row.segmented-compose";
const IS: &str = "variant:segmented";
const TEXTS: [(&str, &str); 4] = [
    ("leading", "leading"),
    ("overline", "overline"),
    ("supporting-text", "supporting"),
    ("trailing", "trailing"),
];

fn plain(root: Js, look: Look) -> Result<(), Js> {
    let height = |form: &str| look.whole(&format!("{PLAIN}-{form}")).need("height");
    let top = look.frame(&format!("{PLAIN}-full"), "leading")?.need("y");
    push(
        root,
        "when",
        &[
            on!([UNLESS], { background: look.color(PLAIN, "container")? }),
            on!([UNLESS, "slot:overline"], { minHeight: height("overline") }),
            on!([UNLESS, "slot:overline", "slot:supporting-text"], {
                minHeight: height("full"),
                paddingY: top,
                alignItems: "start",
            }),
        ],
    );
    for (name, fact) in TEXTS {
        restyled(named(root, name)?, js!({ color: look.color(PLAIN, fact)? }))
    }
    Ok(())
}

/// The heights and the gaps of the rows the host laid out.
fn geometry(look: Look, out: Js) -> Result<(), Js> {
    let height = |form: &str| look.whole(&format!("{ROW}{form}")).need("height");
    let full = &format!("{ROW}-full");
    let leading = look.frame(full, "leading")?;
    let title = each(look.labels(full), "at").next_back().unwrap_or(NONE);
    let title = title.need("frame");
    let gap = number(title, "x") - number(leading, "x") - number(leading, "width");
    let rules = js!([
        on!([IS], {
            minHeight: height(""),
            paddingX: leading.need("x"),
            paddingY: leading.need("y"),
            gap: gap,
        }),
        on!([IS, "slot:supporting-text"], { minHeight: height("-supporting") }),
        on!([IS, "slot:overline"], { minHeight: height("-overline") }),
        // The tallest rows hold their content at the top.
        on!([IS, "slot:overline", "slot:supporting-text"], {
            minHeight: height("-full"),
            alignItems: "start",
        }),
    ]);
    spill(out, rules);
    Ok(())
}

/// The corners of a row by its place in the list, and in the states that round all of them.
fn shapes_of(look: Look, out: Js) -> Result<(), Js> {
    let at = |form: &str, name: &str| -> Outcome {
        corners(look.size(&format!("{ROW}{form}"), &["corners", name])?)
    };
    for (form, first, last) in [
        ("", "!first", "!last"),
        ("-first", "first", "!last"),
        ("-last", "!first", "last"),
        ("-only", "first", "last"),
    ] {
        append(out, rule(js!([IS, first, last]), at(form, "rest")?))
    }
    for name in ["hovered", "focused", "pressed", "selected"] {
        append(out, rule(js!([IS, name]), at("", name)?))
    }
    Ok(())
}

/// What stands before the lines takes its own width. Its letters are bolder in a segmented row.
fn leading(one: Js, look: Look, out: Js) -> Result<(), Js> {
    let color = one.need("style").need("color");
    for (id, only) in [(PLAIN, UNLESS), (ROW, IS)] {
        let labels = look.labels(&format!("{id}-words"));
        let mut words = NONE;
        for label in each(labels, "find") {
            let start = look.frame(&format!("{PLAIN}-full"), "leading")?.need("x");
            if equal(label.need("frame").need("x"), start) {
                words = label;
                break;
            }
        }
        let kind = look.styled(words.need("text"))?.kind;
        append(
            out,
            js!({ ..one, type: kind, only: [only], style: { color: color } }),
        )
    }
    Ok(())
}

/// The name of a color in a state.
fn in_state(state: &str, name: &str) -> String {
    if state.is_empty() {
        name.to_owned()
    } else {
        format!("{state}{}", capital(name))
    }
}
pub(super) fn capital(name: &str) -> String {
    let (first, rest) = name.split_at(1);
    first.to_uppercase() + rest
}

pub(super) fn list_row(look: Look) -> Outcome {
    let states = ["", "selected", "disabled"];
    let when = |state: &str| {
        let out = js!([IS]);
        if !state.is_empty() {
            append(out, text(state))
        }
        out
    };
    let color = |state: &str, name: &str| look.color(ROW, &in_state(state, name));
    extended(look.entry, |_, root| {
        plain(root, look)?;
        let rules = array();
        geometry(look, rules)?;
        shapes_of(look, rules)?;
        for state in states {
            let style = js!({
                background: color(state, "container")?,
                color: color(state, "content")?,
            });
            append(rules, rule(when(state), style))
        }
        spill(root.need("when"), rules);
        for (name, fact) in TEXTS {
            let part = named(root, name)?;
            let rules = array();
            for state in states {
                append(
                    rules,
                    rule(when(state), js!({ color: color(state, fact)? })),
                )
            }
            put(part, "when", rules)
        }
        let parts = array();
        for one in each(root.need("parts"), "flatMap") {
            if is_named(one, "leading") {
                leading(one, look, parts)?
            } else if layers::is_layer(one) {
                // A segment's state layers have its shape and lie over the color of its content.
                let content = js!({
                    style: { color: color("", "content")? },
                    when: [on!(["selected"], { color: color("selected", "content")? })],
                });
                let only = one.need("only");
                let share = layers::opacity(one)?;
                let segment = layers::layer(content, one.need("name"), only, share, NONE);
                append(parts, js!({ ..one, only: [..only, format!("!{IS}")] }));
                put(segment, "only", js!([..segment.need("only"), IS]));
                append(parts, segment)
            } else {
                append(parts, one)
            }
        }
        put(root, "parts", parts);
        Ok(())
    })
}

const GROUP: &str = "menu-group-compose";
const ONLY: &str = "menu-group-compose-only";
const TEXT: &str = "menu.text-compose";

/// The colors of a text's menu, under a name of their own when Material has none like it.
fn text_color(look: Look, part: &str) -> Outcome {
    let name = format!("textMenu{}", capital(part));
    look.paint_as(TEXT, &["colors", part], &name)
}
fn on_text(style: Js) -> Js {
    rule(js!(["variant:text"]), style)
}

/// A popup of groups has no container of its own. The menu of a selected text is a container
/// of Compose Foundation, which does not know Material's colors.
pub(super) fn menu(look: Look) -> Outcome {
    let said = |name: &str| look.size(TEXT, &[name]);
    let made = extended(look.entry, |_, root| {
        let when = change(root, "when");
        append(
            when,
            on!(["variant:grouped"], {
                background: "#00000000",
                elevation: 0,
                paddingY: 0,
                borderRadius: 0,
            }),
        );
        append(
            when,
            on_text(js!({
                minWidth: said("minWidth")?,
                maxWidth: said("maxWidth")?,
                elevation: said("elevation")?,
                borderRadius: said("corner")?,
                background: text_color(look, "container")?,
                color: text_color(look, "text")?,
            })),
        );
        Ok(())
    })?;
    let what = "Android takes the colors of the app's platform theme, and draws its own toolbar for a finger";
    append(
        change(made, "open"),
        js!({ if: ["variant:text"], what: what }),
    );
    Ok(made)
}

/// The line between the items of a text's menu runs from edge to edge.
pub(super) fn menu_separator(look: Look) -> Outcome {
    let said = |name: &str| look.size(TEXT, &[name]);
    extended(look.entry, |_, root| {
        append(
            change(root, "when"),
            on_text(js!({ paddingY: said("dividerRoom")? })),
        );
        append(
            change(named(root, "line")?, "when"),
            on_text(js!({
                height: said("divider")?,
                background: text_color(look, "icon")?,
            })),
        );
        Ok(())
    })
}

/// A group of items with a container of its own.
pub(super) fn menu_group(look: Look) -> Outcome {
    let popup = look.control("menu").need("root").need("style");
    let shape = |form: &str| -> Outcome {
        corners(look.size(&format!("{GROUP}{form}"), &["corners", "rest"])?)
    };
    let when = array();
    let style = js!({
        direction: "column",
        minWidth: popup.need("minWidth"),
        maxWidth: popup.need("maxWidth"),
        width: "fill",
        paddingY: look.frame(ONLY, "label")?.need("y"),
        overflow: "hidden",
        elevation: popup.need("elevation"),
        background: look.color(ONLY, "container")?,
        color: "$onSurface",
        // A group that does not say its place stands alone.
        ..shape("-only")?,
    });
    for (form, first, last) in [
        ("-first", "first", "!last"),
        ("-middle", "!first", "!last"),
        ("-last", "!first", "last"),
    ] {
        append(when, rule(js!([first, last, "has:count"]), shape(form)?))
    }
    Ok(js!({
        source: "measured",
        root: {
            name: "container",
            style: style,
            when: when,
            parts: [{ name: "items", style: { direction: "column" }, slot: "content" }],
        },
    }))
}

/// The label over a group.
pub(super) fn menu_label(look: Look) -> Outcome {
    let area = look.frame(ONLY, "label")?;
    let Typed { kind, frame, .. } = look.typed(ONLY)?;
    Ok(js!({
        source: "measured",
        root: {
            name: "label",
            type: kind,
            style: {
                alignItems: "center",
                minHeight: area.need("height"),
                minWidth: area.need("width"),
                paddingX: frame.need("x"),
                color: "$onSurface",
            },
            parts: [{ name: "text", slot: "text" }, { name: "content", slot: "content" }],
        },
    }))
}

/// A text at the end of an item takes the color of a disabled item too.
pub(super) fn menu_item(look: Look) -> Outcome {
    extended(look.entry, |_, root| {
        let color = look.color("menu-item-compose", "disabledTrailing")?;
        for name in ["icon", "shortcut", "trailing-icon"] {
            append(
                change(named(root, name)?, "when"),
                on!(["disabled"], { color: color }),
            )
        }
        for (part, rest, disabled) in [
            (root, "text", "disabledText"),
            (named(root, "icon")?, "icon", "disabledIcon"),
        ] {
            push(
                part,
                "when",
                &[
                    on_text(js!({ color: text_color(look, rest)? })),
                    on!(["variant:text", "disabled"], { color: text_color(look, disabled)? }),
                ],
            )
        }
        Ok(())
    })
}
