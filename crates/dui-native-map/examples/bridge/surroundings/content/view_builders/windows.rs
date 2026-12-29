//! Menus and dialogs share their measured window surface. Content, choices
//! and buttons reserve space from the actual SDK panels.
use super::*;
use buttons::{centered, slot, when};
use facts::call;
const ALERT: &str = "alert-dialog";
const FIELD: &str = "alert-dialog.field";
const CHOICES: &str = "alert-dialog.choices-spinner";
fn column() -> Js {
    object([("direction", text("column"))])
}
fn frame(f: Js, id: &str) -> Outcome {
    Ok(call(f, "label", &[text(id)])?.field("frame"))
}
fn tone(f: Js, id: &str, key: &str) -> Outcome {
    call(f, "textColor", &[text(id), text(key)])
}
fn view(f: Js, id: &str, name: &str) -> Outcome {
    call(f, "view", &[text(id), text(name)])
}
fn surface(f: Js, id: &str, width: Js) -> Outcome {
    let corner = call(f, "corner", &[text(id)])?;
    let paint = call(f, "paint", &[text(id), text("fill"), text("$background")])?;
    let color = if id == ALERT {
        tone(f, id, "$textPrimary")?
    } else {
        text("$textPrimary")
    };
    let elevation = call(f, "elevation", &[text(id)])?;
    Ok(object([
        ("direction", text("column")),
        ("minWidth", width),
        ("borderRadius", corner),
        ("background", paint),
        ("color", color),
        ("elevation", elevation),
    ]))
}
fn menu(f: Js) -> Outcome {
    let width = call(f, "size", &[text("menu")])?.field("width");
    let style = surface(f, "menu", width)?;
    let shrink = |key| when([key], object([("minWidth", numeric(0.))]));
    let states = list(&[shrink("variant:spinner"), shrink("variant:completion")]);
    let items = object([
        ("name", text("items")),
        ("style", column()),
        ("slot", text("content")),
    ]);
    let id = text("menu.completion");
    let side = call(f, "label", &[id, numeric(2.)])?
        .field("frame")
        .field("x");
    let color = call(f, "textColor", &[id, text("$textPrimary"), numeric(2.)])?;
    let hint = views::apply(
        "view-text",
        text("hint"),
        text("subhead"),
        object([("paddingX", side), ("color", color)]),
    )?;
    Ok(object([
        ("name", text("menu")),
        ("style", style),
        ("when", states),
        ("parts", list(&[items, hint])),
    ]))
}
fn plain(f: Js, variant: &str, token: &str) -> Outcome {
    let id = format!("menu-item.{variant}");
    let height = call(f, "size", &[text(&id)])?.field("height");
    let side = frame(f, &id)?.field("x");
    let style = object([
        ("height", height),
        ("paddingX", side),
        ("color", tone(f, &id, token)?),
    ]);
    Ok(when([&format!("variant:{variant}")], style))
}
fn words() -> Outcome {
    let word = |name: &str| {
        let style = object([("whiteSpace", text("nowrap"))]);
        if name == "shortcut" {
            put(style, "color", text("$textSecondary"))
        }
        views::apply("view-text", text(name), text("menu"), style)
    };
    let style = object([
        ("direction", text("column")),
        ("grow", numeric(1.)),
        ("shrink", numeric(1.)),
    ]);
    Ok(object([
        ("name", text("texts")),
        ("style", style),
        (
            "parts",
            list(&[word("label")?, word("content")?, word("shortcut")?]),
        ),
    ]))
}
fn n(value: Js, key: &str) -> f64 {
    as_number(value.field(key))
}
fn end(bounds: Js, item: Js) -> Js {
    numeric(n(bounds, "width") - n(item, "x") - n(item, "width"))
}
fn item(f: Js) -> Outcome {
    let size = call(f, "size", &[text("menu-item")])?;
    let check = view(f, "menu-item-checked", "CheckBox")?;
    let side = frame(f, "menu-item")?.field("x");
    tone(f, "menu-item-disabled", "$textPrimary")?;
    let style = object([
        ("alignItems", text("center")),
        ("height", size.field("height")),
        ("width", text("fill")),
        ("paddingStart", side),
        ("paddingEnd", end(size, check)),
        ("gap", numeric(16.)),
        ("color", tone(f, "menu-item", "$textPrimary")?),
    ]);
    let header = when(["variant:header"], object([("color", text("$accent"))]));
    let states = list(&[
        header,
        plain(f, "spinner", "$label")?,
        plain(f, "completion", "$textPrimary")?,
    ]);
    let icon = slot("icon", object([("square", numeric(24.))]))?;
    let mark = object([
        ("name", text("mark")),
        ("style", object([("square", numeric(18.))])),
        ("glyph", text("checkedBox")),
    ]);
    let bounds = spread(
        centered()?,
        object([("square", check.field("width")), ("color", text("$accent"))]),
    );
    let indicator = object([
        ("name", text("box")),
        ("only", list(&[text("checked")])),
        ("style", bounds),
        ("parts", list(&[mark])),
    ]);
    Ok(object([
        ("name", text("item")),
        ("style", style),
        ("when", states),
        ("parts", list(&[icon, words()?, indicator])),
    ]))
}
fn panel(f: Js, id: &str, key: &str) -> Outcome {
    let nodes = strict_get(call(f, "case", &[text(id)])?.field("parts"), text("nodes"));
    let node = entries(nodes)
        .find(|&node| equal(strict_get(node, text("id")), text(key)))
        .unwrap_or(NONE);
    Ok(strict_get(node, text("frame")))
}
fn content(f: Js) -> Result<[Js; 2], Js> {
    let message = call(f, "label", &[text(ALERT), numeric(1.)])?.field("frame");
    let note = call(f, "label", &[text(FIELD), numeric(1.)])?.field("frame");
    let bounds = panel(f, FIELD, "edittext_container")?;
    let field = view(f, FIELD, "EditText")?;
    let bare = call(f, "size", &[text(CHOICES)])?.field("height");
    let lists = view(f, CHOICES, "RecycleListView")?;
    let rows = call(
        f,
        "view",
        &[text(CHOICES), text("CheckedTextView"), numeric(1.)],
    )?;
    let spacer = frame(f, ALERT)?.field("y");
    let inset = n(field, "x") - n(bounds, "x");
    let end = numeric(as_number(bare) - n(rows, "y") - n(rows, "height"));
    if !equal(add(lists.field("y"), lists.field("height")), bare) {
        return Err(single(
            port("error"),
            text("the list does not end with its dialog"),
        )?);
    }
    let style = object([
        ("paddingX", message.field("x")),
        (
            "minHeight",
            panel(f, ALERT, "contentPanel")?.field("height"),
        ),
    ]);
    let body = views::apply("view-text", text("text"), text("subhead"), style)?;
    let field_style = object([
        ("paddingX", numeric(n(note, "x") - n(bounds, "x"))),
        ("paddingTop", numeric(n(note, "y") - n(bounds, "y"))),
        (
            "paddingBottom",
            numeric(n(field, "y") - n(note, "y") - n(note, "height") - inset),
        ),
        ("minHeight", numeric(0.)),
        (
            "color",
            call(
                f,
                "textColor",
                &[text(FIELD), text("$textSecondary"), numeric(1.)],
            )?,
        ),
        ("fontSize", numeric(14.)),
    ]);
    let top = |value| object([("paddingTop", value)]);
    let bottom = |value| object([("paddingBottom", value)]);
    put(
        body,
        "when",
        list(&[
            when(["!slot:title"], top(spacer)),
            when(["!slot:actions"], bottom(spacer)),
            when(["variant:field"], field_style),
        ]),
    );
    let states = list(&[
        when(["variant:field"], object([("padding", numeric(inset))])),
        when(["variant:choices", "!slot:title"], top(end)),
        when(["variant:choices", "!slot:actions"], bottom(end)),
    ]);
    let content = object([
        ("name", text("content")),
        ("style", column()),
        ("when", states),
        ("slot", text("content")),
    ]);
    Ok([body, content])
}
fn heading(f: Js, title: Js, icon: Js) -> Outcome {
    let style = object([
        ("alignItems", text("center")),
        ("paddingTop", title.field("y")),
        ("paddingX", title.field("x")),
    ]);
    let space = |key| -> Outcome {
        let height = view(f, ALERT, "Space")?.field("height");
        Ok(when(
            [key, "!variant:field"],
            object([("paddingBottom", height)]),
        ))
    };
    let states = list(&[space("slot:text")?, space("variant:choices")?]);
    let gap = n(frame(f, FIELD)?, "x") - n(icon, "x") - n(icon, "width");
    let image = slot(
        "icon",
        object([("square", icon.field("width")), ("marginEnd", numeric(gap))]),
    )?;
    let label = views::apply("view-text", text("title"), text("title"), NONE)?;
    Ok(object([
        ("name", text("title-row")),
        ("only", list(&[text("slot:title")])),
        ("style", style),
        ("when", states),
        ("parts", list(&[image, label])),
    ]))
}
fn dialog(f: Js) -> Outcome {
    let title = frame(f, ALERT)?;
    let icon = view(f, FIELD, "ImageView")?;
    let bar = panel(f, ALERT, "buttonPanel")?;
    let first = view(f, ALERT, "Button")?;
    let last = call(f, "view", &[text(ALERT), text("Button"), numeric(1.)])?;
    let above = numeric(n(first, "y") - n(bar, "y"));
    let side = end(bar, last);
    let style = surface(f, ALERT, numeric(280.))?;
    let row = heading(f, title, icon)?;
    let [body, items] = content(f)?;
    let actions = object([
        ("justifyContent", text("end")),
        ("padding", list(&[above, side, above, side])),
    ]);
    let buttons = object([
        ("name", text("buttons")),
        ("style", actions),
        ("slot", text("actions")),
    ]);
    Ok(object([
        ("name", text("surface")),
        ("style", style),
        ("parts", list(&[row, body, items, buttons])),
    ]))
}
pub(super) fn apply(op: &str, f: Js) -> Outcome {
    let root = match op {
        "window-menu" => menu(f)?,
        "window-item" => item(f)?,
        "window-dialog" => dialog(f)?,
        _ => unreachable!(),
    };
    views::apply("view-look", root, NONE, NONE)
}
