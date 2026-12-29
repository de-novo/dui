//! Measured row spacing, selection indicators, tab underlines and labels.
use super::*;
use buttons::{background, centered, slot, when};
use facts::call;
fn column() -> Js {
    object([("direction", text("column"))])
}
fn color(value: Js) -> Js {
    object([("color", value)])
}
fn divider(f: Js) -> Outcome {
    let h = call(f, "size", &[text("divider")])?.field("height");
    let style = object([
        ("height", h),
        ("width", text("fill")),
        ("background", text("$divider")),
    ]);
    let vertical = when(
        ["variant:vertical"],
        object([("width", h), ("height", text("fill"))]),
    );
    Ok(object([
        ("name", text("line")),
        ("style", style),
        ("when", list(&[vertical])),
    ]))
}
fn rows(f: Js) -> Outcome {
    let read = |i| call(f, "view", &[text("list"), text("TextView"), numeric(i)]);
    let first = read(0.)?;
    let second = read(1.)?;
    let line = as_number(second.field("y"))
        - as_number(first.field("y"))
        - as_number(first.field("height"));
    let item = slot("item", column())?;
    let style = object([("height", numeric(line)), ("background", text("$divider"))]);
    let separator = object([
        ("name", text("line")),
        ("only", list(&[text("!last")])),
        ("style", style),
    ]);
    let row = object([
        ("name", text("row")),
        ("style", column()),
        ("repeat", text("slot:content")),
        ("parts", list(&[item, separator])),
    ]);
    let style = column();
    put(style, "width", text("fill"));
    Ok(object([
        ("name", text("list")),
        ("style", style),
        ("parts", list(&[row])),
    ]))
}
fn indicators() -> [Js; 3] {
    let multi = text("variant:multiple-choice");
    let checked = text("checked");
    let mark = object([
        ("name", text("mark")),
        (
            "only",
            list(&[
                checked,
                text("!slot:trailing"),
                text("!variant:choice|multiple-choice|checked-text"),
            ]),
        ),
        (
            "style",
            object([("square", numeric(18.)), ("color", text("$accent"))]),
        ),
        ("glyph", text("check")),
    ]);
    let box_style = || object([("square", numeric(18.)), ("marginEnd", numeric(7.))]);
    let filled = box_style();
    put(filled, "color", text("$accent"));
    let check = object([
        ("name", text("checked-box")),
        ("only", list(&[multi, checked])),
        ("style", filled),
        ("glyph", text("checkedBox")),
    ]);
    let border = spread(
        box_style(),
        object([
            ("borderRadius", numeric(2.)),
            ("border", numeric(2.)),
            ("borderColor", text("$control")),
        ]),
    );
    let empty = object([
        ("name", text("empty-box")),
        ("only", list(&[multi, text("!checked")])),
        ("style", border),
    ]);
    [mark, check, empty]
}
fn labels(f: Js) -> Outcome {
    let id = text("list-row-two-lines");
    let y = call(f, "label", &[id])?.field("frame").field("y");
    let top = when(
        ["slot:supporting-text"],
        object([("alignSelf", text("start")), ("marginTop", y)]),
    );
    let title = |name: &str| -> Outcome {
        let item = views::apply("view-text", text(name), text("subhead"), NONE)?;
        let size = |n| object([("fontSize", numeric(n))]);
        put(
            item,
            "when",
            list(&[
                when(["variant:choice"], size(18.)),
                when(["variant:multiple-choice|checked-text"], size(14.)),
            ]),
        );
        Ok(item)
    };
    let tone = call(f, "textColor", &[id, text("$textPrimary"), numeric(1.)])?;
    let supporting = views::apply(
        "view-text",
        text("supporting-text"),
        text("body1"),
        color(tone),
    )?;
    let style = spread(
        column(),
        object([("grow", numeric(1.)), ("shrink", numeric(1.))]),
    );
    Ok(object([
        ("name", text("texts")),
        ("style", style),
        ("when", list(&[top])),
        (
            "parts",
            list(&[title("title")?, title("content")?, supporting]),
        ),
    ]))
}
fn row(f: Js) -> Outcome {
    let height = |id| call(f, "size", &[text(id)]).map(|v| v.field("height"));
    let left = |id| call(f, "label", &[text(id)]).map(|v| v.field("frame").field("x"));
    let plain = height("list-row")?;
    let double = height("list-row-two-lines")?;
    let side = left("list-row")?;
    let tone = call(f, "textColor", &[text("list-row"), text("$textPrimary")])?;
    let choice = height("list-row.choice")?;
    let words = left("list-row.choice")?;
    let mark = height("radio-button")?;
    let inset = numeric((as_number(words) - as_number(mark)) / 2.);
    let style = object([
        ("alignItems", text("center")),
        ("minHeight", plain),
        ("width", text("fill")),
        ("paddingX", side),
        ("gap", numeric(16.)),
        ("color", tone),
    ]);
    let multiple = object([
        ("paddingX", numeric(0.)),
        ("gap", numeric(7.)),
        ("minHeight", numeric(0.)),
    ]);
    let single = object([
        ("minHeight", choice),
        ("paddingStart", inset),
        ("gap", inset),
        (
            "color",
            call(f, "textColor", &[text("list-row.choice"), text("$choice")])?,
        ),
    ]);
    let states = list(&[
        when(["variant:multiple-choice|checked-text"], multiple),
        when(["slot:supporting-text"], object([("minHeight", double)])),
        when(["selected"], background(text("$highlight"))),
        when(["disabled"], color(text("$disabled"))),
        when(["variant:choice"], single),
    ]);
    let radio = object([
        ("kind", text("radio-button")),
        ("inherit", list(&[text("checked"), text("disabled")])),
    ]);
    let child = object([("name", text("radio")), ("use", radio)]);
    let choice = object([
        ("name", text("choice")),
        ("only", list(&[text("variant:choice")])),
        ("style", object([("square", mark)])),
        ("parts", list(&[child])),
    ]);
    let icon = slot(
        "icon",
        object([("square", numeric(24.)), ("color", text("$control"))]),
    )?;
    let [mark, check, empty] = indicators();
    let parts = list(&[
        choice,
        icon,
        slot("leading", NONE)?,
        labels(f)?,
        slot("trailing", NONE)?,
        mark,
        check,
        empty,
    ]);
    Ok(object([
        ("name", text("row")),
        ("style", style),
        ("when", states),
        ("parts", parts),
    ]))
}
fn strip() -> Js {
    let style = object([
        ("grow", numeric(1.)),
        ("shrink", numeric(1.)),
        ("flexBasis", numeric(0.)),
        ("minWidth", numeric(80.)),
        ("direction", text("column")),
    ]);
    let tab = object([
        ("name", text("tab")),
        ("style", style),
        ("repeat", text("slot:content")),
        ("slot", text("item")),
    ]);
    object([
        ("name", text("strip")),
        ("style", object([("width", text("fill"))])),
        ("parts", list(&[tab])),
    ])
}
fn tab(f: Js) -> Outcome {
    let id = text("tab-strip");
    let line = call(f, "run", &[id, text("column"), text("$accent")])?;
    let h = call(f, "size", &[id])?.field("height");
    let normal = call(f, "textColor", &[id, text("$textSecondary"), numeric(1.)])?;
    let selected = call(f, "textColor", &[id, text("$textPrimary")])?;
    let style = spread(
        centered()?,
        object([
            ("height", h),
            ("width", text("fill")),
            ("paddingX", numeric(16.)),
            ("color", normal),
        ]),
    );
    let icon = slot("icon", object([("square", numeric(24.))]))?;
    let words = |name| {
        slot(
            name,
            object([("maxWidth", numeric(180.)), ("textAlign", text("start"))]),
        )
    };
    let stroke = object([
        ("position", text("absolute")),
        ("left", numeric(0.)),
        ("right", numeric(0.)),
        ("bottom", numeric(0.)),
        ("height", line.field("length")),
        ("background", text("$accent")),
    ]);
    let marker = object([
        ("name", text("line")),
        ("only", list(&[text("selected")])),
        ("style", stroke),
    ]);
    Ok(object([
        ("name", text("tab")),
        ("type", text("button")),
        ("style", style),
        ("when", list(&[when(["selected"], color(selected))])),
        (
            "parts",
            list(&[icon, words("label")?, words("content")?, marker]),
        ),
    ]))
}
fn label(f: Js) -> Outcome {
    let tone = call(f, "textColor", &[text("text-label"), text("$textTertiary")])?;
    let primary = call(
        f,
        "textColor",
        &[text("text-label.primary"), text("$textPrimary")],
    )?;
    let style = object([
        ("display", text("block")),
        ("overflowX", text("clip")),
        ("overflowClipBox", text("content-box")),
        ("color", tone),
    ]);
    let states = list(&[
        when(["variant:primary"], color(primary)),
        when(
            ["given:textShadow"],
            object([("overflowX", text("visible"))]),
        ),
    ]);
    let words = |name| slot(name, object([("display", text("contents"))]));
    Ok(object([
        ("name", text("text")),
        ("type", text("body1")),
        ("style", style),
        ("when", states),
        ("parts", list(&[words("content")?, words("text")?])),
    ]))
}
fn tooltip(f: Js) -> Outcome {
    let id = text("tooltip");
    let bounds = call(f, "view", &[id, text("TextView")])?;
    let frame = call(f, "label", &[id])?.field("frame");
    let delta = |key| numeric(as_number(frame.field(key)) - as_number(bounds.field(key)));
    let x = delta("x");
    let y = delta("y");
    let style = object([
        ("maxWidth", numeric(256.)),
        ("padding", list(&[y, x, y, x])),
        ("margin", bounds.field("x")),
        ("borderRadius", call(f, "corner", &[id])?),
        ("background", text("$tooltip")),
        ("color", text("$onTooltip")),
    ]);
    let caption = |name| views::apply("view-text", text(name), text("caption"), NONE);
    Ok(object([
        ("name", id),
        ("style", style),
        ("parts", list(&[caption("text")?, caption("content")?])),
    ]))
}
pub(super) fn apply(op: &str, f: Js) -> Outcome {
    let root = match op {
        "list-divider" => divider(f)?,
        "list-rows" => rows(f)?,
        "list-row" => row(f)?,
        "list-strip" => strip(),
        "list-tab" => tab(f)?,
        "list-label" => label(f)?,
        "list-tooltip" => tooltip(f)?,
        _ => unreachable!(),
    };
    views::apply("view-look", root, NONE, NONE)
}
