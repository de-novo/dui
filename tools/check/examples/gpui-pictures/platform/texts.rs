//! Whether the texts of a control are drawn in both pictures of it. The two sides rasterize
//! glyphs differently, so a text is not compared pixel by pixel: its color must show at its
//! place in both pictures, and cover about as much of it.
//!
//! The place is the one the host's own layout gave the text. The ground of a place is its most
//! common color, and the ink of its text the color furthest from that. A pixel is inked when it
//! is at least halfway from the ground to the ink.
use super::{
    Result,
    json::{Json, obj},
    pixels::{
        Color, Frame, colors_in, dot, furthest, inked, least, minus, most_common, round, rows_of,
        spread,
    },
};
use crate::image::Image;

/// The colors just outside a frame. A frame that is tight around its ink may hold more ink than
/// ground, so its ground is read there.
fn around(picture: &Image, frame: &Frame) -> Vec<Color> {
    let Frame {
        x,
        y,
        width,
        height,
        ..
    } = *frame;
    let side = |x: f64, y: f64, width: f64, height: f64| {
        let side = Frame {
            x,
            y,
            width,
            height,
            ..Frame::default()
        };
        colors_in(picture, &side)
    };
    [
        side(x - 2.0, y - 2.0, width + 4.0, 1.0),
        side(x - 2.0, y + height + 1.0, width + 4.0, 1.0),
        side(x - 2.0, y, 1.0, height),
        side(x + width + 1.0, y, 1.0, height),
    ]
    .concat()
}

/// The fewest inked pixels with which a text shows: what is less, such as the last row of a wheel
/// that its edge cuts, is what two rasterizers may differ in.
const FEWEST: f64 = 4.0;
/// The part of the other picture's ink that a text needs at least. Texts that are there have
/// from 0.46 of it (a faint row of a wheel) to 1.6.
const PART: f64 = 0.25;
/// The parts of a text's ink that may be there in one picture only when its color is the same:
/// the glyphs of two rasterizers cover 0.95 to 1.06 of each other.
const SAME_COVER: f64 = 1.25;
/// The fewest rows of ink in which a color can be told: the last row of a wheel is squeezed to
/// three, and its strokes lie between the pixels.
const FEWEST_ROWS: usize = 4;
/// The smallest difference from the ground that counts as ink.
const FAINTEST: i32 = 12;

/// What one picture shows of a text: the colors of its place, and the ground among them.
struct Side {
    all: Vec<Color>,
    ground: Color,
}

/// Whether the ink of two texts at one place is of two colors. The darkest pixel of a thin glyph
/// depends on the rasterizer: a colon of AppKit is 53 in one picture and 103 in the other, with
/// the same ink in all. A color that is fainter by a factor makes all of the ink fainter by it.
/// So the inks differ when no factor makes one of the other, or when the factor explains how much
/// ink there is better than equal colors do. `inner` are the colors without the outermost columns.
fn is_recolored(own: &Side, host: &Side, inner: [&[Color]; 2], limit: i32) -> bool {
    let own_ink = furthest(inner[0], own.ground);
    let ink = furthest(inner[1], host.ground);
    // A line or an edge in the place of the text can be the strongest ink too, in one picture a
    // pixel further out than in the other.
    let shows = |colors: &[Color], one| colors.iter().any(|color| spread(*color, one) <= limit);
    if shows(&host.all, own_ink) && shows(&own.all, ink) {
        return false;
    }
    let (way, host_way) = (minus(own_ink, own.ground), minus(ink, host.ground));
    let factor = f64::from(dot(way, host_way)) / f64::from(dot(host_way, host_way));
    let apart = (0..3).map(|at| f64::from(way[at]) - f64::from(host_way[at]) * factor);
    let furthest_apart = apart.fold(0.0, |most: f64, one| {
        if one.is_nan() {
            one
        } else {
            most.max(one.abs())
        }
    });
    if furthest_apart > f64::from(limit) {
        return true;
    }
    let whole = |colors: &[Color], from: Color| -> f64 {
        let ink = colors
            .iter()
            .map(|color| dot(minus(*color, from), host_way));
        ink.map(|one| f64::from(one.max(0))).sum()
    };
    let amount = whole(inner[0], own.ground) / whole(inner[1], host.ground);
    let away = |part: f64| part.ln().abs();
    away(amount / factor) < least([away(amount), SAME_COVER.ln()])
}

/// A frame without its outermost columns, into which the edge of what stands beside the text can
/// reach.
fn within(frame: &Frame) -> Frame {
    if frame.tight || frame.width < 4.0 {
        return frame.clone();
    }
    let left = round(frame.x);
    Frame {
        x: left + 1.0,
        width: round(frame.x + frame.width) - left - 2.0,
        ..frame.clone()
    }
}

/// Why a text is not equal in both pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    NoPlace,
    NotDrawn,
    OnlyInOurs,
    AnotherColor,
}
impl Why {
    pub fn text(self) -> &'static str {
        match self {
            Why::NoPlace => "no place in the model",
            Why::NotDrawn => "not drawn",
            Why::OnlyInOurs => "only in ours",
            Why::AnotherColor => "another color",
        }
    }
}

/// What our picture lacks of the text in a frame. `limit` is the largest difference between two
/// colors that count as one.
fn lacks(ours: &Image, theirs: &Image, frame: &Frame, limit: i32) -> Result<Option<Why>> {
    let side = |picture: &Image| -> Result<Side> {
        let all = colors_in(picture, frame);
        let ground = if frame.tight {
            most_common(&around(picture, frame))
        } else {
            most_common(&all)
        };
        let ground = ground.ok_or("a text without pixels around it")?;
        Ok(Side { all, ground })
    };
    if colors_in(theirs, frame).is_empty() {
        return Ok(None);
    }
    let (own, host) = (side(ours)?, side(theirs)?);
    let ink = furthest(&host.all, host.ground);
    let own_ink = furthest(&own.all, own.ground);
    let drawn = if spread(own_ink, own.ground) > FAINTEST {
        inked(&own.all, own.ground, own_ink, 0.5) as f64
    } else {
        0.0
    };
    if spread(ink, host.ground) <= FAINTEST {
        return Ok((drawn >= FEWEST).then_some(Why::OnlyInOurs));
    }
    let needed = inked(&host.all, host.ground, ink, 0.5) as f64 * PART;
    if needed < FEWEST * PART {
        return Ok(None);
    }
    if inked(&own.all, own.ground, ink, 0.5) as f64 >= needed {
        let rows = rows_of(theirs, frame);
        let has_ink = |row: &&Vec<Color>| inked(row, host.ground, ink, 0.5) > 0;
        if rows.iter().filter(has_ink).count() < FEWEST_ROWS {
            return Ok(None);
        }
        let inner = [ours, theirs].map(|picture| colors_in(picture, &within(frame)));
        let is_other = is_recolored(&own, &host, [&inner[0], &inner[1]], limit);
        return Ok(is_other.then_some(Why::AnotherColor));
    }
    Ok(Some(if drawn >= needed {
        Why::AnotherColor
    } else {
        Why::NotDrawn
    }))
}

/// A frame of a control in the pixels of a picture that has `scale` of them for a point.
fn in_pixels(frame: Frame, margin: f64, scale: usize) -> Frame {
    let scale = scale as f64;
    Frame {
        x: (frame.x + margin) * scale,
        y: (frame.y + margin) * scale,
        width: frame.width * scale,
        height: frame.height * scale,
        ..frame
    }
}

/// Every text a host recorded that it gave to the control, at any depth.
fn given_texts(value: &Json) -> Vec<&str> {
    match value {
        Json::Str(text) => vec![text],
        Json::Arr(items) => items.iter().flat_map(given_texts).collect(),
        Json::Obj(_) => {
            let own = ["text", "label"]
                .into_iter()
                .filter_map(|name| value[name].str());
            let held = std::iter::once(&value["content"]).chain(value["slots"].values());
            let inside = held.filter(|one| one.truthy()).flat_map(given_texts);
            own.chain(inside).collect()
        }
        Json::Absent | Json::Null | Json::Bool(_) | Json::Num(_) => Vec::new(),
    }
}

fn texts_of(one: &Json) -> Vec<&str> {
    let words = one["texts"].entries().iter();
    // This is the color a picker shows, not a text it writes.
    let words = words.filter(|(name, _)| name != "color");
    let mut found: Vec<&str> = words.flat_map(|(_, value)| given_texts(value)).collect();
    for source in [&one["content"], &one["slots"], &one["given"]["slots"]] {
        found.extend(source.values().into_iter().flat_map(given_texts));
    }
    found
}

struct Named {
    name: Option<String>,
    frame: Frame,
}

/// The places in which a host's picture shows a text, in its own coordinates, with the name the
/// host gives each. A host that names every label, or describes all it draws, answers for the
/// whole control.
fn named_frames(one: &Json, margin: f64, scale: usize) -> Vec<Named> {
    let parts = &one["parts"];
    let mut found: Vec<(Option<String>, Frame)> = Vec::new();
    // AppKit has a rect for the title of every control, also of one without a title: there it is
    // the whole control, whose pixels are compared as they are.
    if !parts["labels"].truthy() && texts_of(one).iter().any(|text| !text.is_empty()) {
        let title = one["cell"]["titleRect"]
            .or(&parts["titleFrame"])
            .or(&parts["textRect"])
            .or(&parts["contentFrame"]);
        found.extend(title.told().map(|title| (None, Frame::of(title))));
    }
    // A view of several lines says where each stands, and has no label. AppKit only says how
    // large the lines are.
    let lines = parts["lines"].items().iter();
    let lines = lines.filter(|line| line["frame"].truthy());
    for label in parts["labels"].items().iter().chain(lines) {
        let name = label["text"].str().map(str::to_owned);
        found.push((name, Frame::of(&label["frame"])));
    }
    // SwiftUI has no labels to ask: the host marks the ink of each text it draws.
    for (name, mark) in one["scenes"]["light"]["measured"].entries() {
        if (name.starts_with("words.") || name.starts_with("header.")) && mark.truthy() {
            let source = obj! {
                "x" => &mark["x"], "y" => &mark["y"],
                "width" => &mark["width"], "height" => &mark["height"], "tight" => true,
            };
            found.push((Some(name.clone()), Frame::of(&source)));
        }
    }
    let inset = &one["geometry"]["alignmentRectInsets"];
    let (left, top) = (inset["left"].num(), inset["top"].num());
    let placed = |frame: Frame| {
        let moved = Frame {
            x: frame.x - left.unwrap_or(0.0),
            y: frame.y - top.unwrap_or(0.0),
            ..frame
        };
        in_pixels(moved, margin, scale)
    };
    let named = found.into_iter();
    named
        .map(|(name, frame)| Named {
            name,
            frame: placed(frame),
        })
        .collect()
}

/// The frames of those places.
pub fn text_frames(one: &Json, margin: f64, scale: usize) -> Vec<Frame> {
    let named = named_frames(one, margin, scale).into_iter();
    named.map(|one| one.frame).collect()
}

/// The texts that a screen reader says of the control, with their places.
fn described(one: &Json, margin: f64, scale: usize) -> Vec<(&str, Frame)> {
    let texts = one["parts"]["described"].items().iter();
    texts
        .filter_map(|told| Some((told["text"].told()?.str()?, Frame::of(&told["frame"]))))
        .map(|(text, frame)| (text, in_pixels(frame, margin, scale)))
        .collect()
}

/// How far the ink of a mark may be from that of the word the host looked for there: its width
/// and its height in points, and the part of its area. A word that is there is at most 0.71 off,
/// in whatever style, and the ink of anything else at least 1.32.
const FOUND: f64 = 1.0;

/// The text that the app gave to the slot that a mark has the name of, when it is a single one
/// and the host found it there. A mark also has a name where a style shows no such slot.
fn text_of_slot<'a>(one: &'a Json, name: &str) -> Option<&'a str> {
    let distance = &one["scenes"]["light"]["measured"][name]["distance"];
    if distance.num()? > FOUND {
        return None;
    }
    let slot = match name.split_once('.')?.1 {
        // SwiftUI's own arguments call these slots otherwise than a model does.
        "value" => "value-label",
        "minimum" => "minimum-label",
        "maximum" => "maximum-label",
        slot => slot,
    };
    let texts = given_texts(&one["slots"][slot]);
    if let [text] = texts.as_slice() {
        Some(text)
    } else {
        None
    }
}

/// The place of a text with what it is called: by the host or the slot it marks, else by the
/// only text the control was given, else by its number.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub text: String,
    pub frame: Frame,
    /// Whether the name is the text that the host shows there, and not what a screen reader says
    /// or a guess from the order of the texts.
    pub is_said: bool,
}

pub fn text_places(one: &Json, margin: f64, scale: usize) -> Vec<Place> {
    let mut given = texts_of(one);
    given.retain(|text| !text.is_empty());
    let mut places: Vec<(Option<String>, Frame, bool)> = Vec::new();
    for Named { name, frame } in named_frames(one, margin, scale) {
        let marked = name.as_deref().filter(|_| frame.tight);
        let said = match marked {
            Some(name) => text_of_slot(one, name).map(str::to_owned),
            None => name.clone(),
        };
        let is_said = said.is_some();
        places.push((said.or(name), frame, is_said));
    }
    let told = described(one, margin, scale).into_iter();
    places.extend(told.map(|(text, frame)| (Some(text.to_owned()), frame, false)));
    let is_each = places.len() == given.len();
    let is_alone = places.len() == 1 && given.len() == 1;
    let numbered = places.into_iter().enumerate();
    numbered
        .map(|(at, (name, frame, is_said))| {
            let is_guess = name.is_none();
            let guess = || match given.get(at) {
                Some(text) if is_each => (*text).to_owned(),
                Some(_) | None => format!("#{at}"),
            };
            Place {
                text: name.unwrap_or_else(guess),
                frame,
                is_said: is_said || (is_alone && is_guess),
            }
        })
        .collect()
}

/// Every text of a model node.
fn written(node: &Json, texts: &mut Vec<String>) {
    if node["kind"].is("text") {
        let parts = node["parts"].items().iter();
        let words = parts.filter(|part| !part["value"].is_none());
        texts.push(words.map(|part| part["value"].shown()).collect());
    }
    for child in node["children"].items() {
        written(child, texts);
    }
}

/// A text that is not equal in both pictures.
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub text: Option<String>,
    pub frame: Option<Frame>,
    pub why: Why,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Texts {
    /// Those the model has no place for, and those that show in one picture only.
    pub missing: Vec<Fault>,
    /// Those in another color.
    pub recolored: Vec<Fault>,
    /// How many have no recorded place, but for those the host says are not shown.
    pub unchecked: f64,
}

/// Compares the texts of one case.
pub fn compare_texts(
    one: &Json,
    node: &Json,
    (ours, theirs): (&Image, &Image),
    (margin, scale): (f64, usize),
    limit: i32,
) -> Result<Texts> {
    let mut model = Vec::new();
    written(node, &mut model);
    let given = texts_of(one);
    let mut found = Texts::default();
    for text in &given {
        if !text.is_empty() && !model.iter().any(|one| one == text) {
            found.missing.push(Fault {
                text: Some((*text).to_owned()),
                frame: None,
                why: Why::NoPlace,
            });
        }
    }
    let frames = text_frames(one, margin, scale).into_iter();
    let told = described(one, margin, scale).into_iter();
    let places: Vec<(Option<&str>, Frame)> = frames
        .map(|frame| (None, frame))
        .chain(told.map(|(text, frame)| (Some(text), frame)))
        .collect();
    let unshown = one["unshown"].num().unwrap_or(0.0);
    found.unchecked = (given.len() as f64 - unshown - places.len() as f64).max(0.0);
    for (text, frame) in places {
        let Some(why) = lacks(ours, theirs, &frame, limit)? else {
            continue;
        };
        let list = if why == Why::AnotherColor {
            &mut found.recolored
        } else {
            &mut found.missing
        };
        list.push(Fault {
            text: text.map(str::to_owned),
            frame: Some(frame),
            why,
        });
    }
    Ok(found)
}
