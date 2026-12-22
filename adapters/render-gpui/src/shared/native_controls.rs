//! The native look of HTML form controls: fields, buttons, check boxes, radio buttons,
//! sliders, color wells and the marks inside them.
//!
//! No specification gives this look (HTML §15.5 leaves it to the user agent). The shapes and
//! colors are measured from pictures of Chrome enlarged up to sixty times, in both color
//! schemes. Lengths are CSS pixels and grow with `zoom`.

use super::{
    controls::{CONTROL_BOX_PROPERTIES, control_part_color},
    painter::SharedPainter,
    style_values::{Rect, Values, frame, keyword, with_opacity},
};
use crate::{hsla, literal_prop};
use dui_layout::{
    BoxNode,
    controls::{InputKind, input_kind},
};
use gpui::{Bounds, Corners, Edges, Hsla, Pixels, Point, Window, point, px, size};
use serde_json::Value;

/// The colors of one state of the controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Palette {
    border: u32,
    /// The inside of a field, a check box and a radio button.
    field: u32,
    button: u32,
    button_border: u32,
    /// The accent color, and the mark on it.
    pub(super) accent: u32,
    mark: u32,
    /// The part of a track that a value does not fill, and the border over both parts.
    pub(super) track: u32,
    pub(super) track_border: u32,
}

const LIGHT: Palette = Palette {
    border: 0x767676ff,
    field: 0xffffffff,
    button: 0xefefefff,
    button_border: 0x767676ff,
    accent: 0x0075ffff,
    mark: 0xffffffff,
    track: 0xefefefff,
    track_border: 0x76767680,
};

const LIGHT_DISABLED: Palette = Palette {
    border: 0x7676764d,
    field: 0xf5f5f5ad,
    button: 0xd8d8d870,
    button_border: 0x7676764d,
    accent: 0x7676764d,
    mark: 0xffffff99,
    track: 0xeeeeee4d,
    track_border: 0x7676764d,
};

const DARK: Palette = Palette {
    border: 0x858585ff,
    field: 0x3b3b3bff,
    button: 0x6b6b6bff,
    button_border: 0x6b6b6bff,
    accent: 0x99c8ffff,
    mark: 0x3b3b3bff,
    track: 0x3b3b3bff,
    track_border: 0x858585ff,
};

const DARK_DISABLED: Palette = Palette {
    border: 0x626262ff,
    field: 0x393939ad,
    button: 0x363636ff,
    button_border: 0x363636ff,
    accent: 0x757575ff,
    mark: 0x525252ff,
    track: 0x363636ff,
    track_border: 0x626262ff,
};

/// The filled part of a slider that is disabled in the light scheme.
const LIGHT_DISABLED_VALUE: u32 = 0xcbcbcbff;

fn relative_luminance(color: u32) -> f64 {
    let channel = |shift: u32| {
        let value = f64::from((color >> shift) & 0xff) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(24) + 0.7152 * channel(16) + 0.0722 * channel(8)
}

/// WCAG 2 contrast ratio.
fn contrast(one: u32, other: u32) -> f64 {
    let (one, other) = (relative_luminance(one), relative_luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// The colors of a control. An accent color that is hard to see next to its mark switches
/// the control to the other color scheme (CSS Basic User Interface 4 §6.1 asks for contrast;
/// Chrome switches below 3 to 1).
pub(super) fn palette(dark: bool, disabled: bool, accent: Option<u32>) -> Palette {
    let scheme = |dark: bool| match (dark, disabled) {
        (false, false) => LIGHT,
        (false, true) => LIGHT_DISABLED,
        (true, false) => DARK,
        (true, true) => DARK_DISABLED,
    };
    let Some(accent) = accent.filter(|_| !disabled) else {
        return scheme(dark);
    };
    let own = scheme(dark);
    let palette = if contrast(accent, own.mark) < 3.0 {
        scheme(!dark)
    } else {
        own
    };
    Palette { accent, ..palette }
}

/// The text of the button inside a file control (`ButtonText`, CSS Color 4 §6.2).
pub(super) fn button_text(dark: bool, disabled: bool) -> u32 {
    match (dark, disabled) {
        (false, false) => 0x000000ff,
        (false, true) => 0x1010104d,
        (true, false) => 0xffffffff,
        (true, true) => 0xffffff4d,
    }
}

/// The kind of box a control of the page is drawn as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Button,
    Field,
    Menu,
    List,
    Input(InputKind),
}

pub(super) fn text_attribute(node: &Value, name: &str) -> Option<String> {
    match literal_prop(node, name)? {
        Value::String(text) => Some(text),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(true) => Some(String::new()),
        Value::Bool(false) | Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

pub(super) fn kind(node: &Value) -> Option<Kind> {
    match node.get("tag").and_then(Value::as_str)? {
        "button" => Some(Kind::Button),
        "textarea" => Some(Kind::Field),
        "select" if super::controls::select_is_closed(node) => Some(Kind::Menu),
        "select" => Some(Kind::List),
        "input" => Some(Kind::Input(input_kind(
            text_attribute(node, "type").as_deref(),
        ))),
        _ => None,
    }
}

/// Whether a control shows more than one text inside its box.
pub(super) fn has_parts(node: &Value) -> bool {
    matches!(
        kind(node),
        Some(
            Kind::Menu
                | Kind::List
                | Kind::Input(
                    InputKind::DateTime(_) | InputKind::Color | InputKind::File | InputKind::Range
                )
        )
    )
}

/// Whether an author style of the box of a control takes its native look away. A shadow is
/// drawn around the native look.
fn restyled(node: &Value) -> bool {
    node.get("style")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|declaration| {
            declaration.pointer("/from/syntax").and_then(Value::as_str) != Some("userAgent")
        })
        .filter_map(|declaration| declaration.get("property").and_then(Value::as_str))
        .any(|property| property != "boxShadow" && CONTROL_BOX_PROPERTIES.contains(&property))
}

/// Whether a control keeps its native look. A check box, a radio button and a slider keep it
/// with any box style; `appearance: none` takes it from every control.
pub(super) fn native(node: &Value, values: &Values) -> bool {
    let Some(kind) = kind(node) else {
        return false;
    };
    if keyword(values, "appearance") == Some("none") {
        return false;
    }
    match kind {
        Kind::Input(InputKind::Checkbox | InputKind::Radio | InputKind::Range) => true,
        // A file control is a button and a text, without a box of its own.
        Kind::Input(InputKind::File | InputKind::Image | InputKind::Hidden) => false,
        Kind::List | Kind::Field | Kind::Button | Kind::Menu | Kind::Input(_) => !restyled(node),
    }
}

/// The checked state now: the one the running page set comes first.
fn checked(node: &Value) -> bool {
    match literal_prop(node, "data-dui-control-checked") {
        Some(Value::Bool(checked)) => checked,
        Some(Value::String(text)) => text != "false",
        Some(Value::Null | Value::Number(_) | Value::Array(_) | Value::Object(_)) | None => {
            text_attribute(node, "checked").is_some()
        }
    }
}

fn indeterminate(node: &Value) -> bool {
    ["indeterminate", "data-dui-control-indeterminate"]
        .iter()
        .any(|name| text_attribute(node, name).is_some_and(|text| text != "false"))
}

/// The number of marks the style asks for: `None` leaves them to the content.
fn tick_count(values: &Values) -> Option<usize> {
    super::style_values::number(values, "tickMarks").map(|count| count.max(0.0) as usize)
}

/// Marks at equal steps from the start to the end, as `NSSlider.numberOfTickMarks` puts them:
/// one mark stands at the start.
fn even_ticks(count: usize) -> Vec<f32> {
    let steps = count.saturating_sub(1).max(1) as f32;
    (0..count).map(|index| index as f32 / steps).collect()
}

/// The value of a slider as a part of its range (HTML §4.10.5.1.13): the middle without a
/// valid value, and always on a step.
pub(super) fn slider_fraction(attribute: impl Fn(&str) -> Option<f64>, any_step: bool) -> f64 {
    let min = attribute("min").unwrap_or(0.0);
    let max = attribute("max").unwrap_or(100.0).max(min);
    let span = max - min;
    if span <= 0.0 {
        return 0.0;
    }
    let value = attribute("value")
        .unwrap_or(min + span / 2.0)
        .clamp(min, max);
    let value = if any_step {
        value
    } else {
        let step = attribute("step").filter(|step| *step > 0.0).unwrap_or(1.0);
        let steps = ((value - min) / step + 0.5).floor();
        let last = (span / step + 1e-9).floor();
        min + steps.min(last) * step
    };
    ((value - min) / span).clamp(0.0, 1.0)
}

/// The outline of the check mark in a box of one unit.
const CHECK_MARK: [(f32, f32); 6] = [
    (0.1436, 0.5564),
    (0.2564, 0.4436),
    (0.3936, 0.5795),
    (0.7372, 0.15),
    (0.8628, 0.25),
    (0.4064, 0.8205),
];

/// The calendar at the end of a date control, in a box of one unit: the body, the page cut
/// out of it and its two rings.
const CALENDAR_BODY: [f32; 4] = [0.1094, 0.125, 0.8906, 0.9055];
const CALENDAR_ROUNDING: f32 = 0.0778;
const CALENDAR_PAGE: [f32; 4] = [0.1875, 0.32, 0.8125, 0.8275];
const CALENDAR_RINGS: [[f32; 4]; 2] = [
    [0.2266, 0.0463, 0.3047, 0.125],
    [0.6953, 0.0463, 0.7734, 0.125],
];

/// The clock at the end of a time control: the radii of its ring and its hands.
const CLOCK_RING: (f32, f32) = (0.4167, 0.3333);
const CLOCK_HANDS: [(f32, f32); 6] = [
    (0.4583, 0.2917),
    (0.5202, 0.2917),
    (0.5202, 0.5107),
    (0.7083, 0.6214),
    (0.6774, 0.6726),
    (0.4583, 0.5417),
];

fn at(area: Rect, (x, y): (f32, f32)) -> Point<Pixels> {
    point(
        area.origin.x + area.size.width * x,
        area.origin.y + area.size.height * y,
    )
}

fn part(area: Rect, [left, top, right, bottom]: [f32; 4]) -> Rect {
    Bounds::from_corners(at(area, (left, top)), at(area, (right, bottom)))
}

/// The points of a rectangle with round corners, clockwise.
pub(super) fn rounded(area: Rect, radius: Pixels) -> Vec<Point<Pixels>> {
    let radius = f32::from(radius)
        .min(f32::from(area.size.width) / 2.0)
        .min(f32::from(area.size.height) / 2.0);
    let corner = super::radii::EllipticalRadius {
        horizontal: radius,
        vertical: radius,
        curve: None,
        beyond: (0.0, 0.0),
    };
    super::radii::contour_points(
        area,
        super::radii::EllipticalRadii {
            top_left: corner,
            top_right: corner,
            bottom_right: corner,
            bottom_left: corner,
        },
    )
}

/// The same points the other way round, which cuts them out of a shape around them.
pub(super) fn hole(mut points: Vec<Point<Pixels>>) -> Vec<Point<Pixels>> {
    points.reverse();
    points
}

/// The box on whole device pixels, as Chrome draws every native control.
pub(super) fn snapped(area: Rect) -> Rect {
    let round = |value: Pixels| px(f32::from(value).round());
    Bounds::from_corners(
        point(round(area.left()), round(area.top())),
        point(round(area.right()), round(area.bottom())),
    )
}

pub(super) fn centered(area: Rect, side: Pixels) -> Rect {
    Bounds {
        origin: point(
            area.origin.x + (area.size.width - side) / 2.0,
            area.origin.y + (area.size.height - side) / 2.0,
        ),
        size: size(side, side),
    }
}

/// What a native control is drawn with.
pub(super) struct Pen<'w> {
    pub window: &'w mut Window,
    pub opacity: f32,
    /// One CSS pixel.
    pub unit: f32,
}

impl Pen<'_> {
    pub fn ink(&self, color: u32) -> Hsla {
        with_opacity(hsla(color), self.opacity)
    }

    pub fn px(&self, length: f32) -> Pixels {
        px(length * self.unit)
    }

    pub fn fill(&mut self, contours: &[Vec<Point<Pixels>>], color: u32) {
        let ink = self.ink(color);
        super::borders::fill_polygons(contours, ink, self.window);
    }

    pub fn rectangle(&mut self, area: Rect, radius: Pixels, color: u32) {
        let ink = self.ink(color);
        crate::transform::fill_rect(self.window, area, Corners::all(radius), ink);
    }

    /// A box with a border drawn over its background.
    fn bordered(&mut self, area: Rect, radius: f32, background: u32, border: u32) {
        let radii = Corners::all(self.px(radius));
        let width = self.px(1.0);
        if border & 0xff == 0xff {
            let quad = gpui::PaintQuad {
                bounds: area,
                corner_radii: radii,
                background: self.ink(background).into(),
                border_widths: Edges::all(width),
                border_color: self.ink(border),
                border_style: gpui::BorderStyle::Solid,
            };
            let fill = self.ink(background);
            crate::transform::paint_quad(self.window, quad, Some(fill));
            return;
        }
        let fill = self.ink(background);
        crate::transform::fill_rect(self.window, area, radii, fill);
        self.ring(area, radius, border);
    }

    pub fn button(&mut self, area: Rect, dark: bool, disabled: bool) {
        let colors = palette(dark, disabled, None);
        self.bordered(area, 2.5, colors.button, colors.button_border);
    }

    fn ring(&mut self, area: Rect, radius: f32, border: u32) {
        let mut ring = super::background::quad(
            area,
            Corners::all(self.px(radius)),
            gpui::Hsla::transparent_black(),
        );
        ring.border_widths = Edges::all(self.px(1.0));
        ring.border_color = self.ink(border);
        crate::transform::paint_quad(self.window, ring, None);
    }

    /// A filled circle, with its real edges when it does not start on a whole pixel.
    fn disc(&mut self, area: Rect, color: u32) {
        let radius = area.size.width / 2.0;
        let whole = |length: gpui::Pixels| f32::from(length).fract() == 0.0;
        if whole(area.origin.x) && whole(area.size.width) {
            self.rectangle(area, radius, color);
        } else {
            self.fill(&[rounded(area, radius)], color);
        }
    }

    /// The line around a radio button. In Chrome a circle whose middle is the middle of a
    /// device pixel loses a quarter of its outermost pixels.
    fn circle(&mut self, area: Rect, border: u32) {
        let side = f32::from(area.size.width);
        let lost = if side % 2.0 == 1.0 && side < 20.0 {
            0.25
        } else {
            0.0
        };
        let round = |side: f32| rounded(centered(area, px(side)), px(side / 2.0));
        let inner = side - 2.0 * f32::from(self.px(1.0));
        self.fill(&[round(side - 2.0 * lost), hole(round(inner))], border);
    }

    /// The arrow of a menu: two lines of two device pixels, on whole pixels.
    pub fn arrow(&mut self, area: Rect, right_to_left: bool, color: u32) {
        let (width, height) = (self.px(8.0), self.px(4.0));
        let left = if right_to_left {
            area.left() + self.px(2.5)
        } else {
            area.right() - self.px(2.5) - width
        };
        let left = left.floor();
        let top = (area.origin.y + (area.size.height - height) / 2.0).floor();
        let mut path = gpui::PathBuilder::stroke(px(2.0));
        path.move_to(point(left, top));
        path.line_to(point(left + width / 2.0, top + height));
        path.line_to(point(left + width, top));
        if let Ok(path) = path.build() {
            let ink = self.ink(color);
            self.window.paint_path(path, ink);
        }
    }

    pub fn calendar(&mut self, area: Rect, color: u32) {
        let body = rounded(
            part(area, CALENDAR_BODY),
            area.size.width * CALENDAR_ROUNDING,
        );
        let page = hole(rounded(part(area, CALENDAR_PAGE), px(0.0)));
        self.fill(&[body, page], color);
        for ring in CALENDAR_RINGS {
            self.fill(&[rounded(part(area, ring), px(0.0))], color);
        }
    }

    pub fn clock(&mut self, area: Rect, color: u32) {
        let side = area.size.width;
        let disc = |radius: f32| rounded(centered(area, side * radius * 2.0), side);
        self.fill(&[disc(CLOCK_RING.0), hole(disc(CLOCK_RING.1))], color);
        self.fill(&[CLOCK_HANDS.map(|place| at(area, place)).to_vec()], color);
    }
}

impl SharedPainter<'_> {
    /// Whether a control is drawn in the dark color scheme: the nearest `color-scheme` of the
    /// control and the elements around it, then the one of the document.
    pub(super) fn dark(&self, id: &str) -> bool {
        let mut next = Some(id);
        while let Some(id) = next {
            let own = self.context.styles.get(id);
            match own.and_then(|values| keyword(values, "colorScheme")) {
                Some("dark") => return true,
                Some("light" | "only light" | "normal") => return false,
                Some("only dark") => return true,
                Some("light dark" | "dark light") => return self.env.color_scheme == "dark",
                _ => next = self.context.parents.get(id).map(String::as_str),
            }
        }
        self.env.color_scheme == "dark"
    }

    /// One CSS pixel of an element on the card: its `zoom` and the ones around it, and the
    /// scale of the card.
    pub(super) fn css_pixel(&self, id: &str) -> f32 {
        let mut unit = self.scale;
        let mut next = Some(id);
        while let Some(id) = next {
            let zoom = match self.context.styles.get(id).and_then(|own| own.get("zoom")) {
                Some(crate::RValue::Number(zoom)) => Some(*zoom as f32),
                Some(crate::RValue::Length(crate::LengthValue::Fraction(zoom))) => Some(*zoom),
                _ => None,
            };
            unit *= zoom.filter(|zoom| *zoom > 0.0).unwrap_or(1.0);
            next = self.context.parents.get(id).map(String::as_str);
        }
        unit
    }

    pub(super) fn control_palette(
        &self,
        node: &BoxNode,
        entry: &Value,
        values: &Values,
    ) -> Palette {
        let disabled = self.disabled(entry);
        palette(
            self.dark(&node.id),
            disabled,
            control_part_color(values, "accentColor"),
        )
    }

    /// Whether a control is disabled by itself or by a fieldset around it, which leaves alone
    /// what is in its first legend (HTML §4.10.19.5).
    pub(super) fn disabled(&self, entry: &Value) -> bool {
        if text_attribute(entry, "disabled").is_some() {
            return true;
        }
        let mut inside = entry.get("id").and_then(Value::as_str);
        while let Some(id) = inside {
            let ancestor = self.context.parents.get(id).map(String::as_str);
            if let Some(entry) = ancestor.and_then(|id| self.context.nodes.get(id))
                && entry.get("tag").and_then(Value::as_str) == Some("fieldset")
                && text_attribute(entry, "disabled").is_some()
                && entry.get("legend").and_then(Value::as_str) != Some(id)
            {
                return true;
            }
            inside = ancestor;
        }
        false
    }

    pub(super) fn paint_native_control(
        &self,
        node: &BoxNode,
        entry: &Value,
        values: &Values,
        opacity: f32,
        window: &mut Window,
    ) {
        let Some(kind) = kind(entry) else { return };
        let mut pen = Pen {
            window,
            opacity,
            unit: self.css_pixel(&node.id),
        };
        let area = snapped(frame(node));
        let disabled = self.disabled(entry);
        let accented = self.control_palette(node, entry, values);
        let plain = palette(self.dark(&node.id), disabled, None);
        match kind {
            Kind::Button | Kind::Input(InputKind::Button | InputKind::Color) => {
                pen.bordered(area, 2.5, plain.button, plain.button_border);
            }
            Kind::Input(InputKind::Checkbox) => {
                let side = area.size.width.min(area.size.height);
                let area = snapped(centered(area, side));
                let on = checked(entry);
                if !on && !indeterminate(entry) {
                    pen.bordered(area, 2.0, plain.field, plain.border);
                    return;
                }
                if disabled {
                    pen.rectangle(area, pen.px(2.0), accented.field);
                }
                pen.rectangle(area, pen.px(2.0), accented.accent);
                if indeterminate(entry) {
                    let bar = Bounds {
                        origin: at(area, (2.5 / 13.0, 5.5 / 13.0)),
                        size: size(side * (8.0 / 13.0), side * (2.0 / 13.0)),
                    };
                    let bar = rounded(bar, pen.px(2.0));
                    pen.fill(&[bar], accented.mark);
                } else {
                    let mark = CHECK_MARK.map(|place| at(area, place)).to_vec();
                    pen.fill(&[mark], accented.mark);
                }
            }
            Kind::Input(InputKind::Radio) => {
                // The circle starts on a whole pixel and keeps its size, which need not be one.
                let exact = frame(node);
                let side = exact.size.width.min(exact.size.height);
                let area = centered(exact, side);
                let area = Bounds {
                    origin: point(area.origin.x.round(), area.origin.y.round()),
                    size: area.size,
                };
                let on = checked(entry);
                let colors = if on { accented } else { plain };
                let border = if on { colors.accent } else { colors.border };
                pen.disc(area, colors.field);
                pen.circle(area, border);
                if on {
                    pen.disc(centered(area, side * 0.6), colors.accent);
                }
            }
            Kind::Input(InputKind::Range) => {
                self.paint_slider(area, entry, values, accented, &mut pen);
            }
            Kind::Field
            | Kind::Menu
            | Kind::List
            | Kind::Input(
                InputKind::Text
                | InputKind::Search
                | InputKind::Number
                | InputKind::DateTime(_)
                | InputKind::File
                | InputKind::Image
                | InputKind::Hidden,
            ) => pen.bordered(area, 2.5, plain.field, plain.border),
        }
    }

    /// The thumb of a slider without its native look, over the box the page gave it.
    pub(super) fn paint_bare_slider(
        &self,
        node: &BoxNode,
        entry: &Value,
        values: &Values,
        opacity: f32,
        window: &mut Window,
    ) {
        let colors = self.control_palette(node, entry, values);
        let mut pen = Pen {
            window,
            opacity,
            unit: self.css_pixel(&node.id),
        };
        self.paint_slider(
            super::control_text::content_box(node),
            entry,
            values,
            colors,
            &mut pen,
        );
    }

    fn paint_slider(
        &self,
        area: Rect,
        entry: &Value,
        values: &Values,
        colors: Palette,
        pen: &mut Pen,
    ) {
        let number = |name: &str| super::control_value::number(literal_prop(entry, name).as_ref());
        let live = |name: &str| match name {
            "value" => number("data-dui-control-value").or_else(|| number("value")),
            name => number(name),
        };
        let any_step = text_attribute(entry, "step")
            .is_some_and(|step| step.trim().eq_ignore_ascii_case("any"));
        let fraction = slider_fraction(live, any_step) as f32;
        let right_to_left = keyword(values, "writingDirection") == Some("rtl");
        let fraction = if right_to_left {
            1.0 - fraction
        } else {
            fraction
        };
        let disabled = self.disabled(entry);
        let value_color = if disabled && colors.accent == LIGHT_DISABLED.accent {
            LIGHT_DISABLED_VALUE
        } else {
            colors.accent
        };
        let track_color = control_part_color(values, "controlTrackColor").unwrap_or(colors.track);
        let thumb_color = control_part_color(values, "controlThumbColor").unwrap_or(value_color);
        let thumb_side = pen.px(16.0);
        let thumb = Bounds {
            origin: point(
                area.origin.x + (area.size.width - thumb_side) * fraction,
                area.origin.y + (area.size.height - thumb_side) / 2.0,
            ),
            size: size(thumb_side, thumb_side),
        };
        let height = pen.px(8.0);
        let track = Bounds {
            origin: point(
                area.origin.x,
                area.origin.y + (area.size.height - height) / 2.0,
            ),
            size: size(area.size.width, height),
        };
        if keyword(values, "appearance") == Some("none") {
            // The thumb has a look of its own, which stays.
            pen.rectangle(thumb, thumb_side / 2.0, thumb_color);
            return;
        }
        pen.rectangle(track, pen.px(4.0), track_color);
        let middle = thumb.center().x;
        let filled = if right_to_left {
            Bounds::from_corners(point(middle, track.top()), track.bottom_right())
        } else {
            Bounds::from_corners(track.origin, point(middle, track.bottom()))
        };
        pen.fill(
            &[super::control_value::pill_part(track, filled)],
            value_color,
        );
        pen.ring(track, 4.0, colors.track_border);
        self.paint_ticks(track, entry, values, pen);
        pen.rectangle(thumb, thumb_side / 2.0, thumb_color);
    }

    /// The marks of the values a slider suggests (HTML §4.10.5.1.13 `list`).
    fn paint_ticks(&self, track: Rect, entry: &Value, values: &Values, pen: &mut Pen) {
        let color = super::style_values::color_value(values, "color").unwrap_or(0x101010ff);
        let fractions = tick_count(values)
            .map(even_ticks)
            .unwrap_or_else(|| self.suggested_ticks(entry));
        let tall = pen.px(4.0);
        let under = track.bottom() + pen.px(3.0);
        let over = track.top() - pen.px(3.0) - tall;
        let rows: &[Pixels] = match keyword(values, "tickMarkSide") {
            Some("before") => &[over],
            Some("both") => &[over, under],
            _ => &[under],
        };
        let travel = track.size.width - pen.px(16.0);
        for fraction in fractions {
            let left = (track.origin.x + pen.px(7.5) + travel * fraction).floor();
            for top in rows {
                let tick = Bounds {
                    origin: point(left, *top),
                    size: size(pen.px(1.0), tall),
                };
                pen.rectangle(snapped(tick), px(0.0), color);
            }
        }
    }

    /// Where the values of the slider's `<datalist>` are on its way, from 0 to 1.
    fn suggested_ticks(&self, entry: &Value) -> Vec<f32> {
        let Some(list) = text_attribute(entry, "list") else {
            return Vec::new();
        };
        let Some(options) = self.context.nodes.values().find(|node| {
            node.get("tag").and_then(Value::as_str) == Some("datalist")
                && text_attribute(node, "id").as_deref() == Some(list.as_str())
        }) else {
            return Vec::new();
        };
        let number = |name: &str| super::control_value::number(literal_prop(entry, name).as_ref());
        let min = number("min").unwrap_or(0.0);
        let max = number("max").unwrap_or(100.0).max(min);
        crate::drawn_children(options)
            .filter_map(|option| {
                super::control_value::number(literal_prop(option, "value").as_ref()).or_else(|| {
                    crate::descendant_text(option)
                        .ok()
                        .and_then(|text| super::control_value::number(Some(&Value::String(text))))
                })
            })
            .filter(|value| (min..=max).contains(value))
            .map(|value| {
                if max > min {
                    ((value - min) / (max - min)) as f32
                } else {
                    0.0
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_pale_accent_switches_the_color_scheme_of_its_control() {
        // Chrome: grays up to 145 keep white marks in the light scheme; brighter ones get
        // dark marks. In the dark scheme that happens between 130 and 135.
        let gray = |value: u32| Some(value << 24 | value << 16 | value << 8 | 0xff);
        let mark = |dark, accent| palette(dark, false, accent).mark;
        assert_eq!(mark(false, gray(145)), LIGHT.mark);
        assert_eq!(mark(false, gray(155)), DARK.mark);
        assert_eq!(mark(false, Some(0xffe000ff)), DARK.mark);
        assert_eq!(mark(true, Some(0xffe000ff)), DARK.mark);
        assert_eq!(mark(true, gray(120)), LIGHT.mark);
        assert_eq!(mark(true, gray(140)), DARK.mark);
        // A disabled control has no accent color.
        assert_eq!(palette(false, true, gray(1)), LIGHT_DISABLED);
    }

    #[test]
    fn a_slider_starts_in_the_middle_and_stays_on_its_steps() {
        let of = |attributes: &[(&str, f64)]| {
            let read = |name: &str| {
                attributes
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| *value)
            };
            slider_fraction(read, false)
        };
        assert_eq!(of(&[]), 0.5);
        assert_eq!(of(&[("value", 25.0)]), 0.25);
        assert_eq!(of(&[("value", 500.0)]), 1.0);
        assert_eq!(of(&[("min", 10.0), ("max", 20.0), ("step", 4.0)]), 0.4);
        assert_eq!(of(&[("min", 10.0), ("max", 10.0)]), 0.0);
        assert_eq!(of(&[("min", 50.0), ("max", 0.0)]), 0.0);
    }

    // AppKit `NSSlider.numberOfTickMarks`.
    #[test]
    fn marks_of_a_style_have_equal_steps() {
        assert!(even_ticks(0).is_empty());
        assert_eq!(even_ticks(1), [0.0]);
        assert_eq!(even_ticks(5), [0.0, 0.25, 0.5, 0.75, 1.0]);
    }

    #[test]
    fn box_styles_leave_check_boxes_radio_buttons_and_sliders_native() {
        let styled = |tag: &str, kind: &str, property: &str| {
            let node = json!({
                "tag": tag,
                "props": {"type": {"kind": "literal", "value": kind}},
                "style": [{"property": property}],
            });
            native(&node, &Values::new())
        };
        // Chrome draws all of these with an author background and border.
        for kind in ["checkbox", "radio", "range"] {
            assert!(styled("input", kind, "background"), "{kind}");
            assert!(styled("input", kind, "borderWidth"), "{kind}");
        }
        assert!(!styled("input", "text", "background"));
        assert!(!styled("button", "", "borderRadius"));
        assert!(styled("button", "", "boxShadow") && styled("input", "text", "width"));
        assert!(!styled("input", "file", "width"));
        let none = [(
            "appearance".to_owned(),
            crate::RValue::Keyword("none".to_owned()),
        )]
        .into();
        let node = json!({"tag": "input", "props": {}});
        assert!(!native(&node, &none));
    }
}
