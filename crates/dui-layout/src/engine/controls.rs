//! The natural size of form controls and embedded documents.
//!
//! HTML §15.5 gives these a size of their own and leaves the numbers to the user agent. The
//! ones here are measured in Chrome; the tests name the measurements.

use super::{
    controls,
    style_values::{keyword, simple_unmodeled_keyword},
    text_rules,
    text_style::text_style,
    zoom::positive_zoom,
};
use crate::{
    controls::{
        DateTimeKind, DateTimePart, InputKind, MENU_INDENT, attribute, date_time_parts,
        default_button_label, input_kind, list_lines, number_characters, select_rows,
    },
    measure::{TextMeasurer, TextStyle},
    style::{ComputedStyle, LayoutEnvironment},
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

/// Whether the style asks for marks along a slider; `None` leaves them to the content.
fn has_marks(style: &ComputedStyle) -> Option<bool> {
    let positions = style.values.get(&sm::StyleProperty::TickMarkPositions);
    if let Some(sm::StyleValue::Keyword { value }) = positions
        && value != "auto"
    {
        return Some(value.chars().any(|character| character.is_ascii_digit()));
    }
    match style.values.get(&sm::StyleProperty::TickMarks) {
        Some(sm::StyleValue::Number { value }) => Some(*value >= 1.0),
        _ => None,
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
        fallback_width: None,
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
                let marks = has_marks(style)
                    .unwrap_or_else(|| attribute(element, SUGGESTIONS_PROP).is_some());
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
                if sized_by_text(style) {
                    ControlIntrinsic {
                        width: Ok(control.shown_text() + SPIN_BUTTON),
                        fallback_width: None,
                        height: control.line(true),
                    }
                } else {
                    control.characters(Some(characters), spin)
                }
            }
            Some(InputKind::Text | InputKind::Search) if sized_by_text(style) => ControlIntrinsic {
                width: Ok(control.shown_text()),
                fallback_width: None,
                height: control.line(true),
            },
            Some(InputKind::Text | InputKind::Search) => {
                control.characters(positive_integer(element, "size").unwrap_or(Some(20.0)), 0.)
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
        // CSS Images 3 §4.3.1: the default object size. `embeddedContentSizing` (CSS Sizing 4
        // frame-sizing) does not change it: Chrome 161 parses frame-sizing but keeps every
        // frame at this size, also with the responsive-embedded-sizing meta in the embedded
        // document and with the ResponsiveIframes feature.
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
    fn characters(&mut self, count: Option<f64>, spin: f64) -> ControlIntrinsic {
        let height = self.line(true);
        self.field(
            count.ok_or("input size is not proven"),
            height,
            |count, average, widest| (average * count + (widest - average).max(0.0)).ceil() + spin,
        )
    }

    fn field(
        &mut self,
        count: Result<f64, &str>,
        height: Result<f64, String>,
        width_of: impl Fn(f64, f64, f64) -> f64,
    ) -> ControlIntrinsic {
        let mut fallback_width = None;
        let width = count.and_then(|n| {
            let width = |(average, widest)| width_of(n, average, widest);
            if let Some(metrics) = self.measurer.field_character_widths(&self.text) {
                return Ok(width(metrics));
            }
            fallback_width = self
                .measurer
                .fallback_field_character_widths(&self.text)
                .map(width);
            Err(CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN)
        });
        ControlIntrinsic {
            width: width.map_err(str::to_owned),
            fallback_width,
            height,
        }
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
        let height = match rows {
            None => Err("textarea rows count is not proven".to_owned()),
            Some(rows) => self.line(false).and_then(|line| {
                let height = rows * line;
                if height.is_finite() {
                    Ok(height.max(0.0))
                } else {
                    Err("textarea rows height is not finite".to_owned())
                }
            }),
        };
        // Zoom does not enlarge the bars of the system.
        self.field(
            columns.ok_or("textarea cols count is not proven"),
            height,
            |columns, average, _| (average * columns).ceil() + AREA_BAR,
        )
    }

    /// The button and 34 digits of the text beside it.
    fn file(&mut self) -> ControlIntrinsic {
        let digit = self.measurer.font_metrics(&self.text).zero_advance;
        let line = self.normal_line();
        ControlIntrinsic {
            fallback_width: None,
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
            fallback_width: None,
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
            fallback_width: None,
            width: Ok(fields.ceil() + icon.start_margin + icon.side + 2.0 * icon.padding),
            height: self
                .line(true)
                .map(|line| (line + 2.0 * self.zoom).max(icon.side + 2.0 * icon.padding)),
        }
    }

    /// The height of the line in a closed menu. The browser's own look keeps a normal line
    /// whatever `line-height` says; without it the menu has the line of its style. Measured in
    /// Chrome 161: 16px with `line-height: 1.5` is 24px high, and 10px with `10px`.
    fn menu_line(&mut self) -> Result<f64, String> {
        if !self.plain() {
            return Ok(self.option_line()? + 2.0 * self.zoom);
        }
        match self.text.line_height {
            Some(_) => self.line(false),
            None => self.option_line(),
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
            fallback_width: None,
            width: Ok(widest.ceil() + arrow * self.zoom),
            height: self.menu_line(),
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
            fallback_width: None,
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

/// The result of the HTML non-negative-integer microsyntax parser. `TooLarge` is a
/// syntactically valid integer outside the range this finite layout representation
/// can hold exactly; it must not fall back to an element-specific default because
/// the attribute was not a parse error.
#[derive(Debug, PartialEq)]
pub(super) enum HtmlNonNegativeInteger {
    Value(f64),
    Invalid,
    TooLarge,
}

/// Rules for parsing non-negative integers
/// (<https://html.spec.whatwg.org/multipage/common-microsyntaxes.html#rules-for-parsing-non-negative-integers>).
pub(super) fn html_non_negative_integer(text: &str) -> HtmlNonNegativeInteger {
    let text = text.trim_start_matches(|ch: char| ch.is_ascii_whitespace());
    let (negative, text) = if let Some(rest) = text.strip_prefix('-') {
        (true, rest)
    } else {
        (false, text.strip_prefix('+').unwrap_or(text))
    };
    let digits = text.len()
        - text
            .trim_start_matches(|ch: char| ch.is_ascii_digit())
            .len();
    if digits == 0 {
        return HtmlNonNegativeInteger::Invalid;
    }
    // Stop before the integer leaves the exactly representable positive integer
    // range of f64. Do not keep multiplying into a rounded or infinite value.
    const MAX_EXACT_INTEGER: f64 = 9_007_199_254_740_991.0;
    let mut value = 0.0f64;
    let mut too_large = false;
    for byte in text.bytes().take(digits) {
        if too_large {
            continue;
        }
        let next = value * 10.0 + f64::from(byte - b'0');
        if next > MAX_EXACT_INTEGER {
            too_large = true;
        } else {
            value = next;
        }
    }
    if negative {
        return if value == 0.0 && !too_large {
            HtmlNonNegativeInteger::Value(0.0)
        } else {
            HtmlNonNegativeInteger::Invalid
        };
    }
    if too_large {
        HtmlNonNegativeInteger::TooLarge
    } else {
        HtmlNonNegativeInteger::Value(value)
    }
}

fn field_sizing_content(element: &sm::Element, style: &ComputedStyle) -> bool {
    if keyword(&style.values, sm::StyleProperty::FieldSizing) == Some("content") {
        return true;
    }
    let mut legacy = element
        .unmodeled_style
        .iter()
        .filter(|style| style.css_property == "field-sizing");
    let Some(first) = legacy.next() else {
        return false;
    };
    legacy.next().is_none() && simple_unmodeled_keyword(&first.text).as_deref() == Some("content")
}

/// Reason a native text control's intrinsic inline size is not proven.
pub const CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN: &str = "control-average-char-width-unproven";

/// Per-axis intrinsic content-box size evidence of a native text entry control.
/// The width rule needs an average character width, which only the measurer of the
/// platform knows; without it that axis is unproven.
/// The height axis uses the measurer's normal line height as it is; archived
/// font correctness for that metric is tracked separately.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ControlIntrinsic {
    pub(super) width: Result<f64, String>,
    /// Substitute geometry for an unproven width. Keep the reason in width.
    pub(super) fallback_width: Option<f64>,
    pub(super) height: Result<f64, String>,
}

impl ControlIntrinsic {
    fn unproven(reason: &str) -> Self {
        Self {
            fallback_width: None,
            width: Err(reason.to_owned()),
            height: Err(reason.to_owned()),
        }
    }
}

/// The natural size of a control or an embedded document, split by axis. The size of a text
/// field follows its text instead when `field-sizing` says so.
pub(super) fn form_control_intrinsic_size(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> ControlIntrinsic {
    if matches!(element.tag.as_str(), "input" | "textarea") {
        if style
            .unresolved_values
            .contains_key(&sm::StyleProperty::FieldSizing)
            || element
                .unmodeled_style
                .iter()
                .any(|style| style.css_property == "field-sizing")
        {
            return ControlIntrinsic::unproven("field-sizing is not proven");
        }
        match keyword(&style.values, sm::StyleProperty::FieldSizing) {
            None | Some("fixed") => {}
            // A text area with known text is laid out as that text.
            Some("content") if element.tag == "textarea" => {
                return ControlIntrinsic::unproven(
                    "field-sizing: content sizes the control from its text",
                );
            }
            Some("content") => {}
            Some(_) => return ControlIntrinsic::unproven("field-sizing is not proven"),
        }
    }
    controls::natural(element, style, env, measurer)
}

#[cfg(test)]
mod tests {
    use super::{
        CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN, HtmlNonNegativeInteger, form_control_intrinsic_size,
        html_non_negative_integer,
    };
    use crate::{
        engine::tests::{declaration, native_text_control, px, string_prop},
        measure::DeterministicTextMeasurer,
        style::{ComputedStyle, FontUnitMetrics, LayoutEnvironment, compute_style},
    };
    use dui_core::source_model as sm;

    #[test]
    fn form_control_intrinsic_size_is_per_axis() {
        let mut input = native_text_control("input", "input", "block");
        string_prop(&mut input, "rows", "4");
        let mut area = native_text_control("area", "textarea", "block");
        string_prop(&mut area, "rows", "4");
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let inherited = ComputedStyle::default();
        let mut measurer = DeterministicTextMeasurer::default();
        for control in [&input, &area] {
            let style = compute_style(&control.style, &inherited, env);
            let size = form_control_intrinsic_size(control, &style, env, &mut measurer);
            assert_eq!(
                size.width,
                Err(CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN.to_owned())
            );
            let expected = if control.tag == "input" { 12.0 } else { 48.0 };
            assert_eq!(size.height, Ok(expected), "{}", control.tag);
        }
    }

    #[test]
    fn textarea_rows_follow_html_nonnegative_integer_parsing() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let inherited = ComputedStyle::default();
        let mut measurer = DeterministicTextMeasurer::default();
        for (raw, expected) in [
            ("  +3 trailing", 36.0),
            ("0", 24.0),
            ("-2", 24.0),
            ("abc", 24.0),
        ] {
            let mut area = native_text_control("area", "textarea", "block");
            string_prop(&mut area, "rows", raw);
            let style = compute_style(&area.style, &inherited, env);
            let size = form_control_intrinsic_size(&area, &style, env, &mut measurer);
            assert_eq!(size.height, Ok(expected), "{raw}");
        }
    }

    #[test]
    fn unproven_line_height_stays_on_the_height_axis() {
        let input = native_text_control("input", "input", "block");
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let inherited = ComputedStyle::default();
        let mut measurer = DeterministicTextMeasurer::default();
        let mut style = compute_style(&input.style, &inherited, env);
        style.unresolved_values.insert(
            sm::StyleProperty::LineHeight,
            sm::StyleValue::Keyword {
                value: "var(--line-height)".to_owned(),
            },
        );
        let size = form_control_intrinsic_size(&input, &style, env, &mut measurer);
        assert_eq!(
            size.width,
            Err(CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN.to_owned())
        );
        assert_eq!(
            size.height,
            Err("line-height is not a proven length".to_owned())
        );
    }

    #[test]
    fn overflowing_textarea_rows_stay_unknown() {
        // A hundreds-of-digits rows count is a syntactically valid integer, but it lies
        // beyond exact finite representation. Rounding it into f64 would silently invent
        // geometry, so the count is unproven and the rows-derived height stays unknown.
        let mut area = native_text_control("area", "textarea", "block");
        string_prop(&mut area, "rows", &"9".repeat(400));
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let inherited = ComputedStyle::default();
        let mut measurer = DeterministicTextMeasurer::default();
        let style = compute_style(&area.style, &inherited, env);
        let size = form_control_intrinsic_size(&area, &style, env, &mut measurer);
        assert_eq!(
            size.height,
            Err("textarea rows count is not proven".to_owned())
        );

        // An exactly representable rows count is proven, but the rows-times-line-height
        // product can still overflow f64. That geometry must stay unknown rather than
        // escaping as an infinite height.
        let mut huge = native_text_control("huge", "textarea", "block");
        string_prop(&mut huge, "rows", "9007199254740991");
        huge.style
            .push(declaration(sm::StyleProperty::LineHeight, px(1e294)));
        let style = compute_style(&huge.style, &inherited, env);
        let size = form_control_intrinsic_size(&huge, &style, env, &mut measurer);
        assert_eq!(
            size.height,
            Err("textarea rows height is not finite".to_owned())
        );
    }

    #[test]
    fn dynamic_textarea_rows_do_not_fall_back_to_the_default() {
        let mut area = native_text_control("area", "textarea", "block");
        area.props
            .insert("rows".to_owned(), sm::Expr::ViewportWidth);
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let inherited = ComputedStyle::default();
        let mut measurer = DeterministicTextMeasurer::default();
        let style = compute_style(&area.style, &inherited, env);
        let size = form_control_intrinsic_size(&area, &style, env, &mut measurer);
        assert_eq!(
            size.height,
            Err("textarea rows count is not proven".to_owned())
        );
    }

    #[test]
    fn html_non_negative_integer_stays_exact_or_unproven() {
        assert_eq!(
            html_non_negative_integer("9007199254740991"),
            HtmlNonNegativeInteger::Value(9_007_199_254_740_991.0)
        );
        assert_eq!(
            html_non_negative_integer("9007199254740992"),
            HtmlNonNegativeInteger::TooLarge
        );
        assert_eq!(
            html_non_negative_integer(
                "0000000000000000000000000000000000000000000000000000000000000000"
            ),
            HtmlNonNegativeInteger::Value(0.0)
        );
    }
}
