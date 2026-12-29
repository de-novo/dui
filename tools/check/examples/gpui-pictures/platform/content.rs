//! What an application puts into a control, as nodes of the model. The hosts record it as a list
//! of pieces that name their slot (`content`), or as the pieces of each slot (`slots`).
use super::json::{Json, obj};

pub fn location() -> Json {
    obj! { "file" => "host", "line" => 1, "column" => 1, "start" => 0, "end" => 1 }
}
/// Where a value comes from whose text is this one.
pub fn from(text: impl Into<Json>) -> Json {
    obj! { "syntax" => "inline", "text" => text, "location" => location() }
}
pub fn declare(property: &str, value: impl Into<Json>) -> Json {
    obj! { "property" => property, "value" => value, "from" => from("host") }
}
pub fn length(value: impl Into<Json>, unit: &str) -> Json {
    obj! { "kind" => "length", "value" => value, "unit" => unit }
}
pub fn px(value: impl Into<Json>) -> Json {
    length(value, "px")
}
pub fn literal(value: impl Into<Json>) -> Json {
    obj! { "kind" => "literal", "value" => value }
}
pub fn keyword(value: impl Into<Json>) -> Json {
    obj! { "kind" => "keyword", "value" => value }
}
pub fn number(value: impl Into<Json>) -> Json {
    obj! { "kind" => "number", "value" => value }
}
pub fn color(value: impl Into<Json>) -> Json {
    obj! { "kind" => "color", "value" => value }
}

/// An element without children.
pub fn element(id: impl Into<Json>, tag: &str, style: Vec<Json>) -> Json {
    obj! {
        "kind" => "element", "id" => id, "tag" => tag, "location" => location(), "style" => style,
    }
}

/// A size as the model writes it: `extraLarge` is `extra-large`.
pub fn size_name(size: &str) -> String {
    let mut name = String::new();
    for letter in size.chars() {
        if letter.is_ascii_uppercase() {
            name.push('-');
        }
        name.push(letter.to_ascii_lowercase());
    }
    name
}

/// The size the app gives a control, as a container gives one, and how far below and beside the
/// edges of the picture it starts: the app's layout, not the look.
const GIVEN_SIDES: [(&str, &str); 7] = [
    ("width", "width"),
    ("height", "height"),
    ("top", "marginTop"),
    ("start", "marginStart"),
    ("elevation", "elevation"),
    ("rowDividerInsetCapStart", "rowDividerInsetCapStart"),
    ("rowDividerInsetCapEnd", "rowDividerInsetCapEnd"),
];
pub fn given_style(given: &Json) -> Vec<Json> {
    let sides = GIVEN_SIDES
        .iter()
        .filter(|(name, _)| !given[*name].is_none());
    let mut style: Vec<Json> = sides
        .map(|(name, property)| declare(property, px(&given[*name])))
        .collect();
    if given["rowDividerColor"].truthy() {
        style.push(declare("rowDividerColor", color(&given["rowDividerColor"])));
    }
    style
}

/// The text of a control, as the application wrote it.
pub fn text_node(text: impl Into<Json>, id: impl Into<Json>) -> Json {
    obj! {
        "kind" => "text", "id" => id, "location" => location(), "parts" => [literal(text)],
    }
}

/// The control around a piece, and the content color of its window by the scheme.
#[derive(Clone, Copy)]
pub struct Parent<'a> {
    pub control: &'a Json,
    pub on_surface: &'a Json,
}

/// A solid block in the content color that stands for a picture, as a vector: a background has
/// no such color.
fn block_of(width: &Json, height: &Json, id: &str) -> Json {
    let (wide, high) = (width.shown(), height.shown());
    let fill = vec![declare("fillPaint", keyword("currentcolor"))];
    let shape = obj! { "d" => literal(format!("M0 0H{wide}V{high}H0Z")) };
    let path = element(format!("{id}/shape"), "path", fill).with("props", shape);
    let style = vec![
        declare("display", keyword("block")),
        declare("width", px(width)),
        declare("height", px(height)),
        declare("shrink", number(0)),
    ];
    let props = obj! {
        "viewBox" => literal(format!("0 0 {wide} {high}")),
        "width" => literal(wide), "height" => literal(high),
    };
    element(id, "svg", style)
        .with("props", props)
        .with("children", [path])
}

/// A block in a color of its own. A side without a length fills the place it is in, as an image
/// does that the toolkit scales.
fn box_of(block: &Json, id: &str) -> Json {
    let side = |name: &str| {
        let side = if block.has(name) {
            px(&block[name])
        } else {
            length(100, "percent")
        };
        declare(name, side)
    };
    let style = vec![
        side("width"),
        side("height"),
        declare("background", color(&block["color"])),
    ];
    element(id, "div", style)
}

/// A box that covers the room it gets, in a color.
fn cover_of(paint: &Json, id: &str) -> Json {
    let style = vec![
        declare("width", keyword("fill")),
        declare("height", keyword("fill")),
        declare("background", color(paint)),
    ];
    element(id, "div", style).with("children", Json::Arr(Vec::new()))
}

fn span(style: Vec<Json>, text: &Json, id: &str) -> Json {
    element(id, "span", style).with("children", [text_node(text, format!("{id}.text"))])
}

/// A text that the host fades, such as the placeholder in a cell of a table, or draws in a color
/// of its own.
fn styled_of(piece: &Json, id: &str) -> Json {
    let mut style = Vec::new();
    if piece["opacity"].truthy() {
        style.push(declare("opacity", number(&piece["opacity"])));
    }
    if piece["color"].truthy() {
        style.push(declare("color", color(&piece["color"])));
    }
    span(style, &piece["text"], id)
}

/// A text in a font of its own, such as a name in a list of fonts.
fn faced_of(piece: &Json, id: &str) -> Json {
    let face = &piece["face"];
    let family = format!("\"{}\"", face["family"].shown());
    let mut style = vec![
        declare("fontFamily", keyword(family)),
        declare("fontWeight", number(&face["weight"])),
    ];
    if face["slant"].truthy() {
        style.push(declare("fontStyle", keyword(&face["slant"])));
    }
    span(style, &piece["text"], id)
}

/// A piece as a host may shorten it: a text alone.
fn whole(piece: &Json) -> Json {
    if piece.str().is_some() {
        obj! { "text" => piece }
    } else {
        piece.clone()
    }
}

/// A place that the app made `width` wide, such as the cell of a column or a pane, and what it
/// holds.
fn place_of(pieces: &[Json], width: &Json, id: &str, parent: Parent<'_>) -> Json {
    let numbered = pieces.iter().enumerate();
    let children: Vec<Json> = numbered
        .map(|(at, piece)| piece_of(&whole(piece), &format!("{id}.{at}"), parent))
        .collect();
    element(id, "div", vec![declare("width", px(width))]).with("children", children)
}

/// The colors that the application gives a control.
fn own_color(given: &Json) -> impl Iterator<Item = Json> {
    let names = ["accentColor", "background"].into_iter();
    names
        .filter(|name| given[*name].truthy())
        .map(|name| declare(name, color(&given[name])))
}

/// Another control with content of its own, in the look, scheme and window of its parent.
fn control_of(piece: &Json, id: &str, parent: Parent<'_>) -> Json {
    let mut control = obj! {
        "kind" => &piece["kind"],
        "look" => &parent.control["look"], "scheme" => &parent.control["scheme"],
    };
    control.set("variant", piece["variant"].told().map(Json::from));
    control.set(
        "size",
        piece["size"].told().and_then(Json::str).map(size_name),
    );
    control.set("numbers", piece["numbers"].told().map(Json::from));
    let state = if piece.has("state") {
        &piece["state"]
    } else {
        &piece["states"]
    };
    let window = parent.control["state"].items().iter();
    let window = window.filter(|one| one.is("inactive"));
    let all: Vec<&Json> = state.items().iter().chain(window).collect();
    if !all.is_empty() {
        control.set("state", all);
    }
    let label = obj! { "slots" => obj! { "label" => [&piece["label"]] } };
    let owner = if piece.has("label") { &label } else { piece };
    let children = content_nodes(owner, id, &mut control, parent.on_surface);
    let width = &piece["width"];
    let given = if piece.has("given") {
        piece["given"].clone()
    } else if width.truthy() {
        obj! { "width" => width }
    } else {
        Json::Absent
    };
    let mut node = obj! {
        "kind" => "element", "id" => id, "tag" => "Control", "location" => location(),
        "control" => control,
    };
    if given.truthy() {
        let mut style = given_style(&given);
        style.extend(own_color(&given));
        node.set("style", style);
    }
    if !children.is_empty() {
        node.set("children", children);
    }
    node
}

/// A piece that the app put at a place of its own, by its left and its top.
fn put_at(piece: &Json, id: &str, parent: Parent<'_>) -> Json {
    let mut inner = piece.clone();
    let at = inner.take("at");
    let style = vec![
        declare("position", keyword("absolute")),
        declare("left", px(&at[0])),
        declare("top", px(&at[1])),
    ];
    element(id, "div", style).with("children", [piece_of(&inner, &format!("{id}.0"), parent)])
}

/// One piece: a text, a piece `at` a place, a place with pieces of its own, a block (`block` or
/// `box`, in the content color, one of its own, or that of the app's icon theme when it is
/// `themed`), the space that takes what is left, a box over the whole room, or a control.
fn piece_of(piece: &Json, id: &str, parent: Parent<'_>) -> Json {
    let has_text = piece.has("text");
    if piece["at"].truthy() {
        return put_at(piece, id, parent);
    }
    if piece["face"].truthy() {
        return faced_of(piece, id);
    }
    if piece["opacity"].truthy() || (has_text && piece["color"].truthy()) {
        return styled_of(piece, id);
    }
    if piece["holds"].truthy() {
        return place_of(piece["holds"].items(), &piece["width"], id, parent);
    }
    if has_text && piece["width"].truthy() {
        return place_of(&[piece["text"].clone()], &piece["width"], id, parent);
    }
    if has_text {
        return text_node(&piece["text"], id);
    }
    if piece["space"].truthy() {
        return element(id, "Spacer", vec![declare("grow", number(1))]);
    }
    let cover = &piece["cover"];
    if cover.truthy() {
        let scheme = parent.control["scheme"].str().unwrap_or_default();
        let is_ink = *cover == Json::Bool(true);
        return cover_of(
            if is_ink {
                &parent.on_surface[scheme]
            } else {
                cover
            },
            id,
        );
    }
    let block = piece["block"].or(&piece["box"]);
    let paint = &block["color"];
    if paint.truthy() && !paint.is("ink") {
        return box_of(block, id);
    }
    // One side of a square, or the width and the height.
    let (width, height) = if matches!(block, Json::Arr(_)) {
        (&block[0], &block[1])
    } else if paint.truthy() {
        (&block["width"], &block["height"])
    } else {
        (block, block)
    };
    if piece["themed"].truthy() {
        let control = obj! {
            "kind" => "theme-icon",
            "look" => &parent.control["look"], "scheme" => &parent.control["scheme"],
        };
        return block_of(width, height, id).with("control", control);
    }
    if block.truthy() {
        block_of(width, height, id)
    } else {
        control_of(piece, id, parent)
    }
}

fn pieces_of(owner: &Json) -> Vec<Json> {
    let slots = owner["slots"].entries().iter();
    let slotted = slots.flat_map(|(slot, items)| {
        items.listed().iter().map(move |item| {
            let mut piece = obj! { "slot" => slot.as_str() };
            piece.extend(&whole(item));
            piece
        })
    });
    let content = owner["content"].items().iter().map(whole);
    content.chain(slotted).collect()
}

/// The content of `owner` as nodes, with the names of their slots in `control`.
pub fn content_nodes(owner: &Json, id: &str, control: &mut Json, on_surface: &Json) -> Vec<Json> {
    let mut nodes = Vec::new();
    for (at, mut piece) in pieces_of(owner).into_iter().enumerate() {
        let slot = piece.take("slot");
        let parent = Parent {
            control,
            on_surface,
        };
        let node = piece_of(&piece, &format!("{id}.{at}"), parent);
        if let Some(slot) = slot
            .str()
            .filter(|slot| !slot.is_empty() && *slot != "content")
        {
            if !control.has("slots") {
                control.set("slots", obj! {});
            }
            if let Some(slots) = control.get_mut("slots") {
                slots.push(slot, &node["id"]);
            }
        }
        nodes.push(node);
    }
    nodes
}
