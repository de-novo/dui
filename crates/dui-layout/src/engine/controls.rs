//! The natural size of form controls and embedded documents.
//!
//! HTML §15.5 gives these a size of their own and leaves the numbers to the user agent. The
//! ones here are measured in Chrome; the tests name the measurements.

use super::{
    CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN, ComputedStyle, ControlIntrinsic, HtmlNonNegativeInteger,
    LayoutEnvironment, TextMeasurer, TextStyle, field_sizing_content, html_non_negative_integer,
    keyword, positive_zoom, text_rules, text_style,
};
use crate::controls::{
    DateTimeKind, DateTimePart, InputKind, MENU_INDENT, attribute, date_time_parts,
    default_button_label, input_kind, list_lines, number_characters, select_rows,
};
use dui_core::source_model as sm;

/// Set on a slider whose `list` names a list of suggestions of the document.
pub(super) const SUGGESTIONS_PROP: &str = "suggestions";

/// The width of a spin button, of the arrow of a menu with the space around its text, and
/// of the padding of a text area for its scroll bar.
const SPIN_BUTTON: f64 = 11.0;
const MENU_ARROW: f64 = 16.0;
const AREA_BAR: f64 = 16.0;

/// The kind of an input control.
pub(super) fn kind_of(element: &sm::Element) -> Option<InputKind> {
    (element.tag == "input").then(|| input_kind(attribute(element, "type").as_deref()))
}

/// The natural size of the image of an image button.
fn picture(element: &sm::Element) -> Option<(f64, f64)> {
    let side = |name| {
        let sm::Expr::Literal { value } = element.props.get(name)? else {
            return None;
        };
        value.as_f64()
    };
    side("intrinsicWidth").zip(side("intrinsicHeight"))
}

/// The value a control has now.
fn value_of(element: &sm::Element) -> Option<String> {
    attribute(element, "data-dui-control-value").or_else(|| attribute(element, "value"))
}

/// The value of an attribute of a control, `value` as the control has it now.
fn live<'a>(element: &'a sm::Element) -> impl Fn(&str) -> Option<String> + 'a {
    |name| match name {
        "value" => value_of(element),
        name => attribute(element, name),
    }
}

/// Whether the element has a size of its own here. An image, a canvas and a picture in
/// vector graphics have theirs from their contents. A control that is sized by its text has
/// it only when that text is known.
pub(super) fn sized(element: &sm::Element, style: &ComputedStyle) -> bool {
    match element.tag.as_str() {
        "input" => match kind_of(element) {
            Some(InputKind::Image) => picture(element).is_some(),
            Some(InputKind::Hidden) | None => false,
            Some(InputKind::Text | InputKind::Search | InputKind::Number) => {
                !field_sizing_content(element, style) || sized_by_text(style)
            }
            Some(_) => true,
        },
        "textarea" => !field_sizing_content(element, style),
        "select" | "iframe" | "video" | "audio" | "object" => true,
        "button" => element.visual_children().is_empty(),
        _ => false,
    }
}

/// Whether a field is as wide as its text (CSS UI 4 §4.4 `field-sizing: content`).
fn sized_by_text(style: &ComputedStyle) -> bool {
    keyword(&style.values, sm::StyleProperty::FieldSizing) == Some("content")
}

/// The content box of a control or an embedded document.
pub(super) fn natural(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> ControlIntrinsic {
    let zoom = positive_zoom(env.zoom);
    let known = |width: f64, height: f64| ControlIntrinsic {
        width: Ok(width),
        height: Ok(height),
    };
    let text = text_style(style, env);
    let mut control = Control {
        element,
        style,
        text,
        zoom,
        measurer,
    };
    match element.tag.as_str() {
        "input" => match kind_of(element) {
            Some(InputKind::Checkbox | InputKind::Radio) => {
                if control.plain() {
                    known(0.0, 0.0)
                } else {
                    known(13.0 * zoom, 13.0 * zoom)
                }
            }
            Some(InputKind::Range) => {
                // The marks of a list of suggestions stand under the track.
                let marks = match style.values.get(&sm::StyleProperty::TickMarks) {
                    Some(sm::StyleValue::Number { value }) => *value >= 1.0,
                    _ => attribute(element, SUGGESTIONS_PROP).is_some(),
                };
                let height = if marks { 22.0 } else { 16.0 };
                known(129.0 * zoom, height * zoom)
            }
            Some(InputKind::Color) => known(44.0 * zoom, 23.0 * zoom),
            Some(InputKind::File) => control.file(),
            Some(InputKind::Button) => control.button(),
            Some(InputKind::DateTime(kind)) => control.date_time(kind),
            Some(InputKind::Number) => {
                let digits = number_characters(live(element));
                let spin = if digits.is_some() { SPIN_BUTTON } else { 0.0 };
                let characters = digits.map_or(20.0, |digits| digits as f64);
                let width = if sized_by_text(style) {
                    Ok(control.shown_text() + SPIN_BUTTON)
                } else {
                    control.characters(characters).map(|width| width + spin)
                };
                ControlIntrinsic {
                    width,
                    height: control.line(true),
                }
            }
            Some(InputKind::Text | InputKind::Search) if sized_by_text(style) => ControlIntrinsic {
                width: Ok(control.shown_text()),
                height: control.line(true),
            },
            Some(InputKind::Text | InputKind::Search) => {
                let size = positive_integer(element, "size").unwrap_or(Some(20.0));
                ControlIntrinsic {
                    width: size
                        .ok_or_else(|| "input size is not proven".to_owned())
                        .and_then(|size| control.characters(size)),
                    height: control.line(true),
                }
            }
            Some(InputKind::Image) => match picture(element) {
                Some((width, height)) => known(width * zoom, height * zoom),
                None => ControlIntrinsic::unproven("the size of the image is not known"),
            },
            Some(InputKind::Hidden) | None => {
                ControlIntrinsic::unproven("the element has no natural size of its own")
            }
        },
        "textarea" => control.text_area(),
        "button" => known(0.0, 0.0),
        "select" => match list_lines(element) {
            Some(lines) => control.list(lines),
            None => control.menu(),
        },
        "audio" => known(300.0 * zoom, 54.0 * zoom),
        "video" => {
            // The poster gives the size of a video that has not loaded.
            let (width, height) = picture(element).unwrap_or((300.0, 150.0));
            known(width * zoom, height * zoom)
        }
        // CSS Images 3 §4.3.1: the default object size.
        _ => known(300.0 * zoom, 150.0 * zoom),
    }
}

/// A positive integer attribute: `None` when it is absent or invalid, `Some(None)` when it
/// is too large to use.
fn positive_integer(element: &sm::Element, name: &str) -> Option<Option<f64>> {
    if element
        .props
        .get(name)
        .is_some_and(|value| !matches!(value, sm::Expr::Literal { .. }))
    {
        return Some(None);
    }
    match html_non_negative_integer(&attribute(element, name)?) {
        HtmlNonNegativeInteger::Value(value) if value > 0.0 => Some(Some(value)),
        HtmlNonNegativeInteger::Value(_) | HtmlNonNegativeInteger::Invalid => None,
        HtmlNonNegativeInteger::TooLarge => Some(None),
    }
}

struct Control<'a> {
    element: &'a sm::Element,
    style: &'a ComputedStyle,
    text: TextStyle,
    zoom: f64,
    measurer: &'a mut dyn TextMeasurer,
}

impl Control<'_> {
    fn plain(&self) -> bool {
        keyword(&self.style.values, sm::StyleProperty::Appearance) == Some("none")
    }

    fn normal_line(&mut self) -> Result<f64, String> {
        self.measurer
            .font_metrics(&self.text)
            .normal_line_height
            .filter(|height| height.is_finite() && *height > 0.0)
            .ok_or_else(|| "normal line height of the control text is unknown".to_owned())
    }

    /// The height of a line of an option: the ascent and the descent of the font without
    /// its line gap.
    fn option_line(&mut self) -> Result<f64, String> {
        match self.measurer.first_available_font_metrics(&self.text) {
            Some((ascent, descent)) => Ok(ascent.round() + descent.round()),
            None => self.normal_line(),
        }
    }

    /// The height of one line. A field is never lower than a normal line.
    fn line(&mut self, field: bool) -> Result<f64, String> {
        if self
            .style
            .unresolved_values
            .contains_key(&sm::StyleProperty::LineHeight)
        {
            return Err("line-height is not a proven length".to_owned());
        }
        match self.text.line_height.filter(|height| height.is_finite()) {
            Some(line) if field => Ok(line.max(self.normal_line()?)),
            Some(line) => Ok(line),
            None => self.normal_line(),
        }
    }

    /// HTML §15.5.6: the width of this many characters is the average width of the font for
    /// all but one and its widest character for the last.
    fn characters(&mut self, count: f64) -> Result<f64, String> {
        self.measurer
            .field_character_widths(&self.text)
            .map(|(average, widest)| (average * count + (widest - average).max(0.0)).ceil())
            .ok_or_else(|| CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN.to_owned())
    }

    fn width(&mut self, text: &str) -> f64 {
        let style = TextStyle {
            white_space: "pre".to_owned(),
            ..self.text.clone()
        };
        self.measurer.measure(text, &style, None).width
    }

    fn is_password(&self) -> bool {
        attribute(self.element, "type").is_some_and(|kind| kind.eq_ignore_ascii_case("password"))
            && keyword(&self.style.values, sm::StyleProperty::TextMask)
                .is_none_or(|mask| mask == "none")
    }

    /// The width of the text a field shows: its value, or its placeholder when it has none.
    /// The text cursor keeps an empty field one pixel wide.
    fn shown_text(&mut self) -> f64 {
        let value = value_of(self.element).filter(|value| !value.is_empty());
        let text = match value {
            // The user agent hides a password whatever the page says.
            Some(value) if self.is_password() => crate::mask_text(&value, "disc"),
            Some(value) => text_rules::masked_by(self.style, value),
            None => attribute(self.element, "placeholder").unwrap_or_default(),
        };
        self.width(&text).max(self.zoom)
    }

    fn text_area(&mut self) -> ControlIntrinsic {
        let columns = positive_integer(self.element, "cols").unwrap_or(Some(20.0));
        let rows = positive_integer(self.element, "rows").unwrap_or(Some(2.0));
        // Zoom does not enlarge the bars of the system.
        let bar = AREA_BAR;
        let average = self.measurer.field_character_widths(&self.text);
        ControlIntrinsic {
            width: match (columns, average) {
                (None, _) => Err("textarea cols count is not proven".to_owned()),
                (_, None) => Err(CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN.to_owned()),
                (Some(columns), Some((average, _))) => Ok((average * columns).ceil() + bar),
            },
            height: match rows {
                None => Err("textarea rows count is not proven".to_owned()),
                Some(rows) => self.line(false).and_then(|line| {
                    let height = rows * line;
                    if height.is_finite() {
                        Ok(height.max(0.0))
                    } else {
                        Err("textarea rows height is not finite".to_owned())
                    }
                }),
            },
        }
    }

    /// The button and 34 digits of the text beside it.
    fn file(&mut self) -> ControlIntrinsic {
        let digit = self.measurer.font_metrics(&self.text).zero_advance;
        let line = self.normal_line();
        ControlIntrinsic {
            width: digit
                .map(|digit| (34.0 * digit).ceil())
                .ok_or_else(|| "the width of a digit is unknown".to_owned()),
            height: line
                .map(|line| (line + 6.0 * self.zoom).max(self.text.line_height.unwrap_or(0.0))),
        }
    }

    fn button(&mut self) -> ControlIntrinsic {
        let kind = attribute(self.element, "type");
        let label = value_of(self.element)
            .unwrap_or_else(|| default_button_label(kind.as_deref()).to_owned());
        ControlIntrinsic {
            width: Ok(self.width(&label)),
            height: self.normal_line(),
        }
    }

    /// The fields with one pixel on each side, and the icon at the end.
    fn date_time(&mut self, kind: DateTimeKind) -> ControlIntrinsic {
        let parts = date_time_parts(kind, live(self.element));
        let mut fields = 0.0;
        for part in parts {
            fields += match part {
                DateTimePart::Separator(text) => self.width(text),
                DateTimePart::Field { widest, .. } => {
                    let widest = widest
                        .iter()
                        .map(|text| self.width(text))
                        .fold(0.0, f64::max);
                    widest + 2.0
                }
            };
        }
        let icon = date_time_icon(kind, self.text.font.size, self.zoom);
        ControlIntrinsic {
            width: Ok(fields.ceil() + icon.start_margin + icon.side + 2.0 * icon.padding),
            height: self
                .line(true)
                .map(|line| (line + 2.0 * self.zoom).max(icon.side + 2.0 * icon.padding)),
        }
    }

    /// A closed menu: the widest option, with the arrow unless the page took the look away.
    fn menu(&mut self) -> ControlIntrinsic {
        let rows = select_rows(self.element);
        let own = field_sizing_content(self.element, self.style).then(|| {
            rows.iter()
                .rposition(|row| row.selected)
                .or_else(|| rows.iter().position(|row| !row.group && !row.rule))
        });
        let mut widest: f64 = 0.0;
        for (index, row) in rows.iter().enumerate() {
            if row.group || row.rule || own.is_some_and(|own| own != Some(index)) {
                continue;
            }
            let indent = if row.grouped { MENU_INDENT } else { "" };
            widest = widest.max(self.width(&format!("{indent}{}", row.text)));
        }
        let arrow = if self.plain() { 0.0 } else { MENU_ARROW };
        ControlIntrinsic {
            width: Ok(widest.ceil() + arrow * self.zoom),
            height: self
                .option_line()
                .map(|line| line + if self.plain() { 0.0 } else { 2.0 * self.zoom }),
        }
    }

    /// An open list: every line is at least 1.2em high and one pixel apart, and an option
    /// in a group starts further in.
    fn list(&mut self, lines: f64) -> ControlIntrinsic {
        let mut widest: f64 = 0.0;
        let regular = self.text.font.weight;
        for row in select_rows(self.element) {
            self.text.font.weight = if row.group { 700.0 } else { regular };
            let start = if row.grouped && !row.group { 20.0 } else { 2.0 };
            widest = widest.max(self.width(&row.text) + (start + 2.0) * self.zoom);
        }
        self.text.font.weight = regular;
        ControlIntrinsic {
            width: Ok(widest),
            height: self
                .option_line()
                .map(|line| lines * list_line_height(line, self.text.font.size, self.zoom)),
        }
    }
}

/// The height of one line of an open list.
pub fn list_line_height(normal_line: f64, font_size: f64, zoom: f64) -> f64 {
    normal_line.max(1.2 * font_size) + zoom
}

/// The icon at the end of a date or time control.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DateTimeIcon {
    pub side: f64,
    pub padding: f64,
    pub start_margin: f64,
}

pub fn date_time_icon(kind: DateTimeKind, font_size: f64, zoom: f64) -> DateTimeIcon {
    match kind {
        DateTimeKind::Time => DateTimeIcon {
            side: 1.05 * font_size,
            padding: 3.0 * zoom,
            start_margin: 8.0 * zoom,
        },
        DateTimeKind::Date
        | DateTimeKind::DateTimeLocal
        | DateTimeKind::Month
        | DateTimeKind::Week => DateTimeIcon {
            side: font_size,
            padding: 2.0 * zoom,
            start_margin: 0.0,
        },
    }
}
