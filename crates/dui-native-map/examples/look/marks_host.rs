use super::*;
use crate::marks::{self, Mark};
use dui_native_map::foundation::number::js_text;

// The optional lookup in Js::field deliberately tolerates absent measurements.
// For a missing mark itself (or a missing question-mark run), use Node's
// required property access so callers still see its TypeError.
fn required_field(object: Js, key: &'static str) -> Js {
    required(object, Js::literal(key))
}

fn draw(name: Js, m: Js, source: Js, param: Js) -> Reply {
    let name = name.text();
    let mut runs = [[0.; 2]; 2];
    if name == "question" {
        let rows = param;
        for row in rows.items() {
            required_field(row, "start");
            required_field(row, "end");
        }
        let dot = rows.at(Js::num(2.));
        required_field(dot, "end");
        for (index, run) in runs.iter_mut().enumerate() {
            let one = rows.at(Js::num((index + 1) as f64));
            *run = ["start", "end"]
                .map(|key| required_field(one, key).n() - required_field(m, "y").n());
        }
    }
    if unsafe { equal(m, Js::UNDEFINED) || equal(m, Js::NULL) } {
        let dir = param.text();
        let first = match name.as_str() {
            "check" | "cross" | "star" => "area",
            "minus" => "height",
            "bubbleArrow" if !matches!(dir.as_str(), "top" | "bottom") => "height",
            "chevron" if dir == "down" => "bottomX",
            "chevron" | "sideChevron" if dir == "right" => "rightY",
            "chevron" if dir == "left" => "leftY",
            "sideChevron" => "leftY",
            "chevron" | "magnifier" => "topX",
            _ => "width",
        };
        required_field(m, first);
    }
    let n = |key| m.field(key).n();
    let mark = Mark {
        width: n("width"),
        height: n("height"),
        area: n("area"),
        left: n("leftY") - n("y"),
        right: n("rightY") - n("y"),
        top: n("topX") - n("x"),
        bottom: n("bottomX") - n("x"),
    };
    let mut side = String::new();
    let mut arg = 0.;
    match name.as_str() {
        "magnifier" | "apartArrows" | "star" => arg = param.n(),
        "chevron" | "sideChevron" | "triangle" | "bubbleArrow" => side = param.text(),
        _ => {}
    }
    let glyph = mark.draw(&name, &side, arg, runs)?;
    let out = Js::object();
    out.write("viewBox", Js::str(&glyph.view));
    out.write("d", Js::str(&glyph.path));
    out.write("source", source);
    if let Some(s) = glyph.stroke {
        out.write("stroke", Js::num(s))
    }
    Ok(out)
}
operation!(plain_shape, |name, m, source, param| draw(
    name, m, source, param
));

#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn remove(object: Js, key: Js);
    safe fn required(object: Js, key: Js) -> Js;

    safe fn parse_channel(hex: Js, start: u32) -> f64;
}
fn rgb(hex: Js) -> [f64; 3] {
    [1, 3, 5].map(|start| parse_channel(hex, start))
}
operation!(brightest, |edge, fill| Ok(Js::str(&marks::brightest(
    rgb(edge),
    rgb(fill)
))));
operation!(edge_light, |facts, token, edge, fill| add_light(
    facts, token, edge, fill
));
fn add_light(facts: Js, token: Js, edge: Js, fill: Js) -> Reply {
    let entry = pair(["light", "dark"].map(|scheme| {
        Js::str(&marks::brightest(
            rgb(edge.field(scheme)),
            rgb(fill.field(scheme)),
        ))
    }));
    entry.write("source", Js::literal("measured"));
    apple::add(facts, token, entry)?;
    transfer(&builders::panels::pad::lighting(&token.text()))
}
operation!(color_byte, |value| Ok(Js::str(&marks::byte(value.n()))));
operation!(film_color, |grounds, colors| {
    let read = |pair: Js| [0., 1.].map(|i| rgb(pair.at(Js::num(i))));
    Ok(Js::str(&marks::between(read(grounds), read(colors))))
});
operation!(veil_color, |color| Ok(Js::str(&format!(
    "#000000{}",
    marks::byte(255. - parse_channel(color, 1))
))));
operation!(opacity, |color, seen, window| Ok(Js::num(marks::opacity(
    rgb(color),
    rgb(seen),
    rgb(window)
))));
operation!(corner_at, |inset, depth| {
    let (i, d) = (inset.n(), depth.n());
    Ok(Js::num(round(i + d + (2. * i * d).sqrt())))
});
operation!(size_name, |size| Ok(Js::str(&marks::size_name(
    &size.text()
))));
fn size_delta(regular: Js, own: Js) -> Js {
    let out = Js::object();
    for key in own.keys() {
        let item = own.at(key);
        if !unsafe { equal(stringify(item), stringify(regular.at(key))) } {
            out.set(key, item)
        }
    }
    out
}
fn mark_box(m: Js, end: Js) -> Js {
    let out = Js::object();
    let (x, w, h) = (m.field("x"), m.field("width"), m.field("height"));
    out.write("position", Js::literal("absolute"));
    if unsafe { equal(end, Js::UNDEFINED) } {
        out.write("left", x)
    } else {
        out.write("right", Js::num(round(end.n() - x.n() - w.n())))
    }
    out.write("top", m.field("y"));
    out.write("width", w);
    out.write("height", h);
    let radius2 = (w.n() * h.n() - m.field("area").n()) / (4. - std::f64::consts::PI);
    out.write(
        "borderRadius",
        Js::num(round(if radius2 < 0. { 0. } else { radius2.sqrt() })),
    );
    out
}
fn mark_position_of(m: Js, from: Js, end: Js, whole: bool) -> Js {
    let style = Js::object();
    style.write("position", Js::literal("absolute"));
    let w = m.field("width");
    let h = m.field("height");
    let trailing = !unsafe { equal(end, Js::UNDEFINED) };
    let x = if trailing {
        end.n() - m.field("x").n() - w.n()
    } else {
        m.field("x").n() - from.field("x").n()
    };
    let y = m.field("y").n() - from.field("y").n();
    let out = Js::object();
    if whole {
        let [x, width, before, after] = marks::whole(x, w.n());
        let [y, height, top, _] = marks::whole(y, h.n());
        let left = if trailing { after } else { before };
        let view = [-left, -top, width, height]
            .map(|n| js_text(round(n)))
            .join(" ");
        out.write("viewBox", Js::str(&view));
        style.write(if trailing { "right" } else { "left" }, Js::num(x));
        style.write("top", Js::num(y));
        style.write("width", Js::num(width));
        style.write("height", Js::num(height));
    } else {
        style.write("left", Js::num(round(x)));
        style.write("top", Js::num(round(y)));
        style.write("width", w);
        style.write("height", h);
    }
    out.write("style", style);
    out
}
fn only(size: Js, sizes: Js) -> Js {
    let size = size.text();
    let condition = if size == "regular" {
        let others = sizes
            .items()
            .map(Js::text)
            .filter(|s| s != "regular")
            .map(|s| marks::size_name(&s))
            .collect::<Vec<_>>();
        format!("!size:{}", others.join("|"))
    } else {
        format!("size:{}", marks::size_name(&size))
    };
    Js::str(&condition)
}
operation!(mark_note, |what| {
    let out = Js::object();
    out.write("what",Js::str(&format!("{} is our own drawing from plain geometry at the measured box and stroke; the symbol AppKit draws has its own curves",what.text())));
    Ok(out)
});

// Token objects are shared with the Catalyst generator. Remove the original
// before sampling so the replacement occupies the same position on failure too.
operation!(phone_glass, |f| replace_glass(f));
fn replace_glass(f: Js) -> Reply {
    let tokens = f.field("tokens");
    let original = tokens.field("barFill");
    remove(tokens, Js::literal("barFill"));
    let a = case(f, Js::literal("navigation-bar-line"))?;
    let b = case(f, Js::literal("navigation-bar-color"))?;
    let fill = |scheme: &'static str, base: f64| {
        let colors = [a, b].map(|c| {
            let glass = c
                .field("scenes")
                .field(scheme)
                .field("measured")
                .field("glass");
            let color = required_field(glass, "color");
            rgb(if color == Js::UNDEFINED { glass } else { color })
        });
        Js::str(&marks::between([[base; 3], [51., 102., 255.]], colors))
    };
    let entry = pair([fill("light", 255.), fill("dark", 0.)]);
    entry.write("source", Js::literal("measured"));
    apple::add(f, Js::literal("barFill"), entry)?;
    for key in tokens.keys() {
        if key.text() != "barFill" && tokens.at(key).same_colors(original) {
            tokens.set(key, entry.copy());
        }
    }
    let tabs = case(f, Js::literal("tab-bar"))?.field("scenes");
    for (token, name) in [
        ("tabSelected", "selected"),
        ("tabChosen", "chosen"),
        ("tabItem", "item"),
    ] {
        for scheme in ["light", "dark"] {
            tokens
                .field(token)
                .write(scheme, tabs.field(scheme).field("measured").field(name));
        }
    }
    Ok(Js::UNDEFINED)
}

operation!(mark_position, |m, from, end, whole| Ok(mark_position_of(
    m,
    from,
    end,
    whole.yes()
)));
operation!(size_only, |size, sizes| Ok(only(size, sizes)));
#[path = "paint_host.rs"]
mod paint;
#[path = "sized_host.rs"]
mod sized;

#[path = "uikit_host.rs"]
mod uikit;
