//! Measured popup edge pixels, scroll thumb geometry and surface adornments.
use super::*;
use buttons::{centered, slot, when};
use facts::call;
pub(super) fn js_round(v: f64) -> f64 {
    if v.fract() == -0.5 {
        v.ceil()
    } else {
        v.round()
    }
}
fn position() -> Js {
    object([("position", text("absolute"))])
}
fn part(name: &str, style: Js) -> Js {
    object([("name", text(name)), ("style", style)])
}
fn content() -> Js {
    let horizontal = when(["variant:horizontal"], object([("height", text("fill"))]));
    object([
        ("name", text("content")),
        ("style", object([("direction", text("column"))])),
        ("when", list(&[horizontal])),
        ("slot", text("content")),
    ])
}
fn avatar(f: Js) -> Outcome {
    let id = text("avatar-empty");
    let bounds = call(f, "probe", &[id, text("corner")])?;
    call(f, "paint", &[id, text("edge"), text("$badgeEdge")])?;
    call(f, "paint", &[id, text("inner"), text("$badgeCorner")])?;
    let edge = as_number(bounds.field("edge"));
    if edge > 16. || as_number(bounds.field("corner")) > edge {
        return fail("the corner of a badge is larger than its drawing");
    }
    let leg = |tone, name| {
        let style = spread(
            position(),
            object([
                ("right", numeric(0.)),
                ("bottom", numeric(0.)),
                ("square", numeric(16.)),
                ("color", text(tone)),
            ]),
        );
        object([
            ("name", text(name)),
            ("only", list(&[text("!disabled")])),
            ("style", style),
            ("glyph", text(name)),
        ])
    };
    let parts = list(&[
        slot("content", NONE)?,
        leg("$badgeEdge", "badgeEdge"),
        leg("$badgeCorner", "badgeCorner"),
    ]);
    Ok(object([
        ("name", text("badge")),
        ("style", object([("overflow", text("hidden"))])),
        ("parts", parts),
    ]))
}
fn along(runs: Js, angle: f64, from: f64, length: f64) -> Js {
    let stops = array();
    for run in entries(runs) {
        let x = as_number(at(run, 0));
        let start = x.max(from);
        let size = (x + as_number(at(run, 1))).min(from + length) - start;
        if size <= 0. || size.is_nan() {
            continue;
        }
        let stop = |offset| {
            let value = js_round(((offset + 0.25 - from) / length) * 1e4) / 100.;
            let percent = object([("value", numeric(value)), ("unit", text("percent"))]);
            append(stops, object([("color", at(run, 2)), ("start", percent)]))
        };
        stop(start);
        let last = start + size - 0.5;
        if last != start {
            stop(last)
        }
    }
    let paint = object([
        ("kind", text("linearGradient")),
        ("angle", numeric(angle)),
        ("stops", stops),
    ]);
    object([
        ("kind", text("fillLayers")),
        ("layers", list(&[object([("paint", paint)])])),
    ])
}
fn popover(f: Js) -> Outcome {
    let id = text("popover-larger");
    let large = call(f, "view", &[id, text("View")])?;
    let size = call(f, "size", &[id])?;
    let small = call(f, "view", &[text("popover"), text("View")])?;
    let plain = call(f, "size", &[text("popover")])?;
    let remaining = |dimension, offset| {
        numeric(
            as_number(plain.field(dimension))
                - as_number(small.field(offset))
                - as_number(small.field(dimension)),
        )
    };
    let right = remaining("width", "x");
    let bottom = remaining("height", "y");
    let x = large.field("x");
    let y = large.field("y");
    let row = call(f, "probe", &[id, text("row")])?;
    let column = call(f, "probe", &[id, text("column")])?;
    let face = call(f, "probe", &[id, text("fill")])?;
    call(f, "paint", &[id, text("fill"), face])?;
    let style = object([
        ("direction", text("column")),
        ("padding", list(&[y, right, bottom, x])),
        ("color", text("$textPrimary")),
    ]);
    let bounds = spread(
        position(),
        object([
            ("left", x),
            ("right", right),
            ("top", y),
            ("bottom", bottom),
            ("background", face),
        ]),
    );
    let side = |name, place, runs, angle, from, length| {
        let style = spread(position(), place);
        put(
            style,
            "fillLayers",
            along(runs, angle, from, as_number(length)),
        );
        part(name, style)
    };
    let vertical = |key, width| {
        object([
            (key, numeric(0.)),
            ("width", width),
            ("top", y),
            ("bottom", bottom),
        ])
    };
    let horizontal = |key, height| {
        object([
            ("left", numeric(1.)),
            ("right", numeric(1.)),
            (key, numeric(0.)),
            ("height", height),
        ])
    };
    let parts = list(&[
        part("face", bounds),
        side("left", vertical("left", x), row, 90., 0., x),
        side(
            "right",
            vertical("right", right),
            row,
            90.,
            as_number(size.field("width")) - as_number(right),
            right,
        ),
        side("top", horizontal("top", y), column, 180., 0., y),
        side(
            "bottom",
            horizontal("bottom", bottom),
            column,
            180.,
            as_number(size.field("height")) - as_number(bottom),
            bottom,
        ),
        content(),
    ]);
    Ok(object([
        ("name", text("surface")),
        ("style", style),
        ("parts", parts),
    ]))
}
fn toast(f: Js) -> Outcome {
    let id = text("toast");
    let full_id = text("toast-icon");
    let plain = call(f, "label", &[id])?.field("frame");
    let full = call(f, "label", &[full_id])?.field("frame");
    let icon = call(f, "view", &[full_id, text("ImageView")])?;
    let style = object([
        ("alignItems", text("center")),
        ("minHeight", call(f, "size", &[id])?.field("height")),
        ("paddingX", plain.field("x")),
        ("borderRadius", call(f, "corner", &[id])?),
        (
            "background",
            call(f, "paint", &[id, text("fill"), text("$background")])?,
        ),
        ("color", call(f, "textColor", &[id, text("$textPrimary")])?),
        ("elevation", call(f, "elevation", &[id])?),
        ("maxWidth", numeric(300.)),
    ]);
    let gap =
        as_number(full.field("x")) - as_number(icon.field("x")) - as_number(icon.field("width"));
    let image = slot(
        "icon",
        object([
            ("square", icon.field("width")),
            ("marginY", icon.field("y")),
            ("marginEnd", numeric(gap)),
        ]),
    )?;
    let word = |name| {
        views::apply(
            "view-text",
            text(name),
            text("body1"),
            object([("paddingY", plain.field("y"))]),
        )
    };
    Ok(object([
        ("name", id),
        ("style", style),
        ("parts", list(&[image, word("text")?, word("content")?])),
    ]))
}
fn link(f: Js) -> Outcome {
    call(f, "textColor", &[text("link"), text("$textTertiary")])?;
    let style = object([
        ("color", text("$accent")),
        ("textDecorationLine", text("underline")),
    ]);
    Ok(object([
        ("name", text("text")),
        ("type", text("body1")),
        ("style", style),
        (
            "parts",
            list(&[slot("content", NONE)?, slot("label", NONE)?]),
        ),
    ]))
}
fn separator(f: Js) -> Outcome {
    let id = text("menu-separator");
    let size = call(f, "size", &[id])?;
    if absent(size) {
        let reason = format!(
            "Cannot destructure property 'height' of 'facts.size(...)' as it is {}.",
            string_value(js_string(size))
        );
        return Err(single(port("typeError"), text(&reason))?);
    }
    let height = size.field("height");
    let line = call(f, "view", &[id, text("ImageView")])?;
    let style = object([
        ("height", height),
        ("width", text("fill")),
        ("paddingTop", line.field("y")),
    ]);
    let paint = call(f, "paint", &[id, text("line"), text("$divider")])?;
    let stroke = part(
        "line",
        object([
            ("height", line.field("height")),
            ("width", text("fill")),
            ("background", paint),
        ]),
    );
    Ok(object([
        ("name", text("room")),
        ("style", style),
        ("parts", list(&[stroke])),
    ]))
}
fn scrollbar(f: Js) -> Outcome {
    let size = |id| -> Outcome {
        let run = call(f, "run", &[text(id), text("across"), text("$scrollThumb")])?;
        Ok(at(strict_get(run.field("parts"), numeric(0.)), 1))
    };
    let w = size("scrollbar")?;
    let h = size("scrollbar.horizontal")?;
    let style = object([
        ("width", text("fill")),
        ("height", text("fill")),
        ("overflow", text("auto")),
        ("scrollbarColor", text("$scrollThumb #00000000")),
        ("direction", text("column")),
    ]);
    let shown = "!given:scrollbarWidth=none";
    let horizontal = "variant:horizontal";
    let vertical = "!variant:horizontal";
    let auto = |variant, value| {
        when(
            ["!has:extent", "!given:scrollbarThickness", shown, variant],
            object([("scrollbarThickness", value)]),
        )
    };
    let stable = when(
        [
            "!has:extent",
            "given:scrollbarGutter=stable",
            horizontal,
            shown,
        ],
        object([("overflowX", text("scroll")), ("overflowY", text("hidden"))]),
    );
    let states = list(&[
        when(["has:extent"], object([("overflow", text("hidden"))])),
        stable,
        auto(vertical, w),
        auto(horizontal, h),
    ]);
    let extent = object([("times", text("extent")), ("percent", numeric(100.))]);
    let thickness = |value| object([("author", text("scrollbarThickness")), ("else", value)]);
    let thumb = |name, variant, extra| {
        let style = position();
        put(style, "background", text("$scrollThumb"));
        object([
            ("name", text(name)),
            (
                "only",
                list(&[text("has:extent"), text(shown), text(variant)]),
            ),
            ("style", spread(style, extra)),
        ])
    };
    let upright = thumb(
        "thumb",
        vertical,
        object([
            ("right", numeric(0.)),
            ("top", numeric(0.)),
            ("width", thickness(w)),
            ("height", extent),
        ]),
    );
    let lying = thumb(
        "lying",
        horizontal,
        object([
            ("left", numeric(0.)),
            ("bottom", numeric(0.)),
            ("height", thickness(h)),
            ("width", extent),
        ]),
    );
    let root = object([
        ("name", text("box")),
        ("style", style),
        ("when", states),
        ("parts", list(&[content(), upright, lying])),
    ]);
    let gap = object([
        ("if", list(&[text(shown)])),
        (
            "what",
            text(
                "Where the thumb stands follows the scroll position; the thumb fades away when nothing scrolls",
            ),
        ),
    ]);
    views::apply("view-look", root, list(&[gap]), NONE)
}
fn carousel(f: Js) -> Outcome {
    let id = text("carousel");
    let read = |index| call(f, "view", &[id, text("View"), numeric(index)]);
    let first = read(0.)?;
    let second = read(1.)?;
    let overlap = (as_number(add(first.field("x"), first.field("width")))
        - as_number(second.field("x")))
        / 2.;
    let faint = js_round(as_number(call(f, "opacity", &[id, text("beside")])?) * 100.) / 100.;
    let style = spread(
        centered()?,
        object([("width", text("fill")), ("overflow", text("hidden"))]),
    );
    let current = when(
        ["current"],
        object([("opacity", numeric(1.)), ("zIndex", numeric(1.))]),
    );
    let item = object([
        ("name", text("item")),
        (
            "style",
            object([("opacity", numeric(faint)), ("marginX", numeric(-overlap))]),
        ),
        ("when", list(&[current])),
        ("repeat", text("slot:content")),
        ("slot", text("item")),
    ]);
    let root = object([
        ("name", text("row")),
        ("style", style),
        ("parts", list(&[item])),
    ]);
    views::apply(
        "view-look",
        root,
        list(&[text("Where the items stand follows the scroll position")]),
        NONE,
    )
}
pub(super) fn apply(op: &str, f: Js) -> Outcome {
    let root = match op {
        "surface-avatar" => avatar(f)?,
        "surface-popover" => popover(f)?,
        "surface-toast" => toast(f)?,
        "surface-link" => link(f)?,
        "surface-separator" => separator(f)?,
        "surface-scrollbar" => return scrollbar(f),
        "surface-carousel" => return carousel(f),
        _ => unreachable!(),
    };
    views::apply("view-look", root, NONE, NONE)
}
