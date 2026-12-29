//! Text fields: the shape is that of the newer design, in other colors and with a lower one for
//! dense forms.
use super::*;

/// The line under a filled field and the one around an outlined field, which a disabled field
/// has fainter.
#[derive(Clone, Copy)]
enum Line {
    Filled,
    Outlined,
}
impl Line {
    fn color(self, newer: &str) -> Option<&'static str> {
        match (self, newer) {
            (Line::Filled, "$outline") => Some("$onSurface/0.42"),
            (Line::Outlined, "$outline") => Some("$onSurface/0.38"),
            (Line::Outlined, "$onSurface/0.38") => Some("$onSurface/0.12"),
            _ => None,
        }
    }
}
fn is_outlined(change: Js) -> bool {
    includes(need(change, "if"), text("variant:outlined"))
}
/// The colors of the newer field to those of this one.
fn recolor(style: Js, line: Line) {
    for name in entries(keys(style)) {
        let value = get(style, name);
        if !is_string(value) {
            continue;
        }
        let value = string_value(value);
        let edge = matches!(
            string_value(name).as_str(),
            "borderColor" | "borderBottomColor"
        );
        let of_line = if edge { line.color(&value) } else { None };
        let color = of_line.or(match value.as_str() {
            "$onSurfaceVariant" => Some("$onSurface/0.6"),
            "$surfaceContainerHighest" => Some("$field"),
            _ => None,
        });
        if let Some(color) = color {
            set(style, name, text(color))
        }
    }
}
/// Colors a part and all below it; `line` is the one that it belongs to.
fn colored(one: Js, line: Line) {
    let line = if equal(one.need("name"), text("outline")) {
        Line::Outlined
    } else {
        line
    };
    if absent(one.need("style")) {
        put(one, "style", fresh())
    }
    recolor(one.need("style"), line);
    for change in entries(listed(one.need("when"))) {
        let style = change.need("style");
        let line = if is_outlined(change) {
            Line::Outlined
        } else {
            line
        };
        recolor(style, line)
    }
    for child in entries(listed(one.need("parts"))) {
        colored(child, line)
    }
}

fn checked(facts: Facts) -> Result<(), Js> {
    for (id, color) in [
        ("text-field-label", "$onSurface/0.42 over $field"),
        (
            "text-field-label-disabled",
            "$onSurface/0.38 over $fieldDisabled",
        ),
        ("text-field-label-focused", "$primary"),
        ("text-field.outlined-label", "$onSurface/0.38"),
        ("text-field.outlined-label-disabled", "$onSurface/0.12"),
    ] {
        facts.paint(id, "column.1.2", color)?;
    }
    Ok(())
}

/// A dense field is lower: what stands on its line moves up, and one in its middle stays there.
fn dense(root: Js, facts: Facts) -> Result<(), Js> {
    let id = "text-field-dense-label-text";
    let filled = need(facts.size(id)?, "height");
    let outlined = number(
        facts.size("text-field.outlined-dense-label-text")?,
        "height",
    );
    let top = number(facts.frame(id, 0)?, "y");
    let last = facts.frame(id, 1)?;
    root.need("when").need("find");
    let raised = entries(root.need("when"))
        .find(|&one| is_outlined(one))
        .unwrap_or(NONE);
    let above = number(need(raised, "style"), "paddingTop");
    let container = named(root, "container")?;
    let when = container.need("when");
    append(
        when,
        on!(["size:dense", "!variant:outlined"], { minHeight: filled }),
    );
    append(
        when,
        on!(["size:dense", "variant:outlined"], { minHeight: (outlined - above) }),
    );
    // The line under the field takes its room, as in the other fields.
    let below = as_number(filled) - number(last, "y") - number(last, "height");
    let padding = top - below + number(container.need("style"), "borderBottomWidth");
    // The label stands above the line of the text as soon as there is a text or the focus.
    let when = named(root, "texts")?.need("when");
    for raised in ["slot:text", "focused"] {
        append(
            when,
            on!(["size:dense", "!variant:outlined", "slot:label", raised], { paddingTop: padding }),
        )
    }
    Ok(())
}

pub(super) fn text_field(from: Js, facts: Facts) -> Outcome {
    checked(facts)?;
    let entry = clone_value(from.need("newer").need("text-field"))?;
    let root = entry.need("root");
    colored(root, Line::Filled);
    let container = named(root, "container")?;
    let ink = facts.ink("text-field-text", "$textPrimary", 0)?;
    put(container.need("style"), "color", ink);
    let conditions = |change: Js| string_value(change.need("if"));
    for change in entries(container.need("when")) {
        let style = change.need("style");
        if conditions(change) == "disabled,!variant:outlined" && style.yes("background") {
            put(style, "background", text("$fieldDisabled"))
        }
    }
    for change in entries(named(root, "text")?.need("when")) {
        if conditions(change) == "disabled" {
            let ink = facts.ink("text-field-label-text-disabled", "$textDisabled", 1)?;
            put(change.need("style"), "color", ink)
        }
    }
    dense(root, facts)?;
    Ok(entry)
}

pub(super) fn drop_down_list(from: Js, facts: Facts) -> Outcome {
    let field = text_field(from, facts)?;
    let colors = ["$onSurface/0.6", "$onSurface/0.38"].map(text);
    shared(
        "fields",
        "withArrow",
        &[field, facts.0, colors[0], colors[1]],
    )
}
