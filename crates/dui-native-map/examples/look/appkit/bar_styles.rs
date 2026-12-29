//! The styles of a window's bar (`NSWindow.ToolbarStyle`), which are numbers of the bar that it
//! hands to its items: `unified` is the bar without one.
use super::*;

pub(super) const PLAIN: &str = "navigation-bar";
pub(super) fn bar(name: &str) -> String {
    format!("{PLAIN}-{name}")
}

/// The styles in which the items stand in a row of their own, under the buttons and the title.
pub(super) const TWO_ROWS: [&str; 2] = ["expanded", "preference"];
pub(super) const IN_ROWS: &str = "has:expanded|preference";
pub(super) const IN_ONE_ROW: &str = "!has:expanded|preference";
pub(super) const BAR_STYLES: [&str; 3] = ["compact", TWO_ROWS[0], TWO_ROWS[1]];
/// The numbers of a window that the bar and its items need too.
pub(super) const STYLE_NUMBERS: [&str; 3] =
    ["number:compact", "number:expanded", "number:preference"];
/// What the bar hands to its items: its style, and that they begin where the title would.
pub(super) const HANDED: [&str; 5] = [
    STYLE_NUMBERS[0],
    STYLE_NUMBERS[1],
    STYLE_NUMBERS[2],
    "number:clear-titlebar",
    "number:untitled=1 if !slot:title|subtitle",
];

/// What makes AppKit draw the tall bar.
pub(super) const TOOLS: &str = "slot:leading|trailing|toolbar|center";
/// Items beside the title.
pub(super) const BESIDE: [&str; 2] = [TOOLS, IN_ONE_ROW];
/// Nothing is written in the bar, so its items begin where the title would.
pub(super) const UNTITLED: &str = "!slot:title|subtitle";

/// A text of the picture `name`, with its frame and its font.
pub(super) struct Label {
    pub frame: Rect,
    own: F,
}
impl Label {
    pub fn font(&self) -> Read<F> {
        Ok(obj! { fontSize: self.own.n("pointSize")?, lineHeight: self.frame.height })
    }
    pub fn weight(&self) -> Read<f64> {
        self.own.n("weight")
    }
}
pub(super) fn labelled(f: &Facts, name: &str, text: &str) -> Read<Label> {
    let labels = f.parts(name)?.at("labels").items();
    let found = labels.iter().find(|one| one.string("text") == Some(text));
    let found = found.ok_or_else(|| format!("{name} has no label {text}"))?;
    Ok(Label {
        frame: place(found.at("frame"))?,
        own: found.at("font").clone(),
    })
}

/// A rule for each style with its own style of the part.
pub(super) fn per_style(more: &[&str], style_of: impl Fn(&str) -> Read<F>) -> Read<Vec<F>> {
    BAR_STYLES
        .into_iter()
        .map(|name| {
            Ok(rule(
                arr![format!("has:{name}"), Each(more.to_vec())],
                style_of(name)?,
            ))
        })
        .collect()
}

/// The buttons of a picture from the start of the bar: those of the window are 14 points wide.
pub(super) fn buttons_of(f: &Facts, name: &str, of_window: bool) -> Read<Vec<Rect>> {
    let mut frames = Vec::new();
    for button in f.parts(name)?.at("buttons").items() {
        let frame = place(button.at("frame"))?;
        if (frame.width == 14.) == of_window {
            frames.push(frame);
        }
    }
    frames.sort_by(|a, b| a.x.total_cmp(&b.x));
    Ok(frames)
}

/// The frames of the two items, an icon and the text "Save", that the host puts in each style.
pub(super) struct Items {
    pub icon: Rect,
    pub words: Rect,
    pub text: Rect,
}
pub(super) fn items_of(f: &Facts, name: &str) -> Read<Items> {
    let id = bar(name);
    let [icon, words, ..] = buttons_of(f, &id, false)?[..] else {
        return Err(format!("{id} has no two items"));
    };
    let text = labelled(f, &id, "Save")?.frame;
    Ok(Items { icon, words, text })
}
pub(super) fn icon_of(f: &Facts, name: &str) -> Read<Rect> {
    let id = bar(name);
    let first = buttons_of(f, &id, false)?.first().copied();
    first.ok_or_else(|| format!("{id} has no item"))
}

/// The room between two texts of a style, and what an icon and icons on one piece of glass keep
/// around themselves beside it; `between` is the room between two such icons.
pub(super) struct Rooms {
    pub gap: f64,
    pub icon: f64,
    pub group: f64,
    pub between: f64,
}
pub(super) fn rooms_of(f: &Facts, name: &str) -> Read<Rooms> {
    let more = bar(&format!("{name}-more"));
    let [first, second, save, open, ..] = buttons_of(f, &more, false)?[..] else {
        return Err(format!("{more} has no four items"));
    };
    let Items { icon, words, .. } = items_of(f, name)?;
    let room = |a: Rect, b: Rect| round(b.x - a.x - a.width);
    let gap = room(save, open);
    Ok(Rooms {
        gap,
        icon: round(room(icon, words) - gap),
        group: round(room(second, save) - gap),
        between: room(first, second),
    })
}
