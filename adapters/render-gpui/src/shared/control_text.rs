//! The text form controls show: which text it is, and where it goes in the box.
//!
//! `dui-layout` gives controls a box and no text lines. The text is one line in the middle of
//! the content box, or the wrapped lines of a `<textarea>` from its top (HTML §15.5).

use super::{
    caret,
    clips::with_clip,
    control_value, native_controls,
    painter::SharedPainter,
    style_values::{Values, frame, keyword, number},
    text_font,
    text_paint::TextInk,
    text_runs::{line_glyphs, styled_runs, tracked_width},
};
use crate::{literal_prop, selected_option_text};
use dui_layout::{
    BoxNode, TextLineFragment, TextStyle,
    controls::{InputKind, default_button_label},
};
use gpui::{App, Bounds, SharedString, Window, point, px, size};
use serde_json::Value;

/// Text a control shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Shown {
    Value(String),
    Placeholder(String),
}

fn input_type(node: &Value) -> String {
    literal_prop(node, "type")
        .and_then(|value| value.as_str().map(str::to_ascii_lowercase))
        .unwrap_or_else(|| "text".to_owned())
}

/// Whether the value of a control is secret: `<input type="password">`.
pub(crate) fn is_password(node: &Value) -> bool {
    node.get("tag").and_then(Value::as_str) == Some("input") && input_type(node) == "password"
}

fn text_prop(node: &Value, name: &str) -> Option<String> {
    literal_prop(node, name).and_then(|value| match value {
        Value::String(text) => Some(text),
        Value::Number(number) => Some(number.to_string()),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    })
}

/// Whether a line only holds the place of something else: the text of a text area, which the
/// control draws, or inline boxes, each of which stands in a line as an object character.
pub(super) fn is_stand_in(line: &dui_layout::TextLineFragment) -> bool {
    let Some(id) = line.node_id.as_deref() else {
        return line.holds_boxes();
    };
    id.rsplit_once('/')
        .is_some_and(|(control, _)| id == dui_layout::control_text_id(control))
}

/// Whether a control draws text that is not in a text node of its own.
pub(crate) fn shows_text(node: &Value) -> bool {
    matches!(
        node.get("tag").and_then(Value::as_str),
        Some("input" | "textarea" | "select")
    ) && shown(node).is_some()
}

/// The text of a control before masking. The value the running page set comes first, as in
/// the layout of the control, and a control without text shows its placeholder.
pub(super) fn shown(node: &Value) -> Option<Shown> {
    // The content of a value bar is for browsers that do not know the element.
    if control_value::is_bar(node) {
        return None;
    }
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    let own = |text: String| (!text.is_empty()).then_some(Shown::Value(text));
    match tag {
        "input" | "textarea" => {
            let kind = input_type(node);
            if tag == "input"
                && matches!(
                    kind.as_str(),
                    "checkbox"
                        | "radio"
                        | "range"
                        | "color"
                        | "file"
                        | "image"
                        | "hidden"
                        | "date"
                        | "datetime-local"
                        | "month"
                        | "time"
                        | "week"
                )
            {
                // The value of these is not shown as written.
                return None;
            }
            let value = text_prop(node, "data-dui-control-value")
                .or_else(|| text_prop(node, "value"))
                .or_else(|| {
                    (tag == "textarea")
                        .then(|| crate::descendant_text(node).ok())
                        .flatten()
                });
            // A button without a value has the label of its type.
            let value = value
                .or_else(|| (tag == "input").then(|| default_button_label(Some(&kind)).to_owned()));
            value.and_then(own).or_else(|| {
                // HTML §4.10.5.3.10: the types that have a placeholder.
                let holds =
                    tag == "textarea" || !matches!(kind.as_str(), "button" | "submit" | "reset");
                text_prop(node, "placeholder")
                    .filter(|text| holds && !text.is_empty())
                    .map(Shown::Placeholder)
            })
        }
        "select" => selected_option_text(node)
            .and_then(Result::ok)
            .and_then(own),
        _ => crate::descendant_text(node).ok().and_then(own),
    }
}

/// The text as painted: the control's own text masked by `textMask`, the placeholder as
/// written. The browser masks a password with its own style sheet, which models made without
/// that style sheet do not have, so a password is masked here whatever the model says.
pub(super) fn painted(node: &Value, values: &Values) -> Option<Shown> {
    Some(match shown(node)? {
        Shown::Value(text) => {
            let mask = keyword(values, "textMask").filter(|mask| *mask != "none");
            let mask = mask.or_else(|| is_password(node).then_some("disc"));
            let masked =
                mask.map_or_else(|| text.clone(), |mask| dui_layout::mask_text(&text, mask));
            // An unknown mark leaves the text as it is.
            Shown::Value(if is_password(node) && masked == text {
                dui_layout::mask_text(&text, "disc")
            } else {
                masked
            })
        }
        placeholder @ Shown::Placeholder(_) => placeholder,
    })
}

/// The lines of preserved text no wider than `limit`: broken at line breaks, after spaces,
/// and inside a word that does not fit (`white-space: pre-wrap; overflow-wrap: break-word`,
/// the browser's style of a `<textarea>`). Spaces at the end of a line hang.
fn wrapped(text: &str, limit: f64, width: impl Fn(&str) -> f64) -> Vec<String> {
    // The box may have been made for this text, and its sides are single precision.
    let limit = limit + 0.01;
    let mut lines = Vec::new();
    for hard in text.split('\n') {
        let hard = hard.strip_suffix('\r').unwrap_or(hard);
        let mut line = String::new();
        for word in hard.split_inclusive(' ') {
            if !line.is_empty() && width(&format!("{line}{}", word.trim_end())) > limit {
                lines.push(std::mem::take(&mut line));
            }
            for character in word.chars() {
                if !line.is_empty()
                    && character != ' '
                    && width(&format!("{line}{character}")) > limit
                {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(character);
            }
        }
        lines.push(line);
    }
    lines
}

/// The pieces of a line with one direction, from left to right, and whether each is
/// right-to-left (Unicode Bidirectional Algorithm, rule L2).
fn directed(text: &str, right_to_left: bool) -> Vec<(String, bool)> {
    use unicode_bidi::{BidiInfo, Level};
    let base = if right_to_left {
        Level::rtl()
    } else {
        Level::ltr()
    };
    let info = BidiInfo::new(text, Some(base));
    let mut pieces = Vec::new();
    for paragraph in &info.paragraphs {
        let (levels, runs) = info.visual_runs(paragraph, paragraph.range.clone());
        for run in runs {
            let odd = levels.get(run.start).is_some_and(|level| level.is_rtl());
            pieces.push((text[run].to_owned(), odd));
        }
    }
    pieces
}

/// The width of the box around a text, which Chrome rounds up to 1/64 of a CSS pixel. `pixel`
/// is the painted size of one.
fn in_layout_units(width: f64, pixel: f64) -> f64 {
    // A sum of advances that is a whole number of units may lie a little above it.
    let units = (width / pixel * 64.0 - 1e-3).ceil();
    units / 64.0 * pixel
}

/// How the text of a control is set: its font, and where a line has its baseline.
pub(super) struct Setting {
    system: std::rc::Rc<gpui::WindowTextSystem>,
    web: bool,
    pub style: TextStyle,
    pub line_height: f64,
    ascent: f64,
    descent: f64,
    leading: f64,
}

impl Setting {
    pub fn new(window: &Window, web: bool, style: TextStyle) -> Self {
        let system = window.text_system().clone();
        let (over, under) = text_font::first_line_extent(&system, &style, web);
        let line_height = style.line_height.unwrap_or(over + under);
        let font = text_font::first_metrics(&system, &style, web);
        let (ascent, descent) = font.rounded();
        let leading = match style.line_height {
            Some(line) => ((line - ascent - descent) / 2.0).floor(),
            None => over - ascent,
        };
        Self {
            system,
            web,
            style,
            line_height,
            ascent,
            descent,
            leading,
        }
    }

    /// The line as a `lineHeightMode` measures it.
    fn by_mode(mut self, values: &Values, window: &Window) -> Self {
        let mode = keyword(values, "lineHeightMode").unwrap_or("auto");
        let share = match keyword(values, "leadingDistribution") {
            Some("proportional") => None,
            _ => Some(number(values, "leadingDistribution").unwrap_or(0.5)),
        };
        let font = text_font::first_metrics(&self.system, &self.style, self.web);
        let line = self.style.line_height.and_then(|height| {
            let device = f64::from(window.scale_factor());
            dui_layout::field_line(mode, share, (font.ascent, font.descent), height, device)
        });
        if let Some((above, below)) = line {
            self.leading = above - self.ascent;
            self.line_height = above + below;
        }
        self
    }

    /// The same text with `line-height: normal`, which a button inside a control and the
    /// options of a menu have whatever the page says.
    pub fn normal(window: &Window, web: bool, mut style: TextStyle) -> Self {
        style.line_height = None;
        Self::new(window, web, style)
    }

    /// A line of an option: the ascent and the descent of the font, without its line gap.
    pub fn option(window: &Window, web: bool, style: TextStyle) -> Self {
        let mut setting = Self::normal(window, web, style);
        let font = text_font::first_metrics(&setting.system, &setting.style, web);
        let (ascent, descent) = font.rounded();
        setting.line_height = ascent + descent;
        setting.leading = 0.0;
        setting
    }

    /// From the top of a line to its baseline.
    pub fn baseline(&self) -> f64 {
        self.leading + self.ascent
    }

    /// The width of the box Chrome makes around a text, where a CSS pixel is painted `pixel`
    /// large.
    pub fn width(&self, text: &str, pixel: f64) -> f64 {
        in_layout_units(self.measure(text), pixel)
    }

    pub fn measure(&self, text: &str) -> f64 {
        let glyphs = line_glyphs(text);
        if glyphs.is_empty() {
            return 0.0;
        }
        let runs = styled_runs(&self.system, &glyphs, &self.style, self.web);
        let line = self.system.shape_line(
            SharedString::from(glyphs.to_string()),
            px(super::text_font::glyph_size(&self.style, self.web)),
            &runs,
            None,
        );
        let font = &self.style.font;
        tracked_width(
            line.width,
            &glyphs,
            font.letter_spacing,
            font.word_spacing,
            font.glyphs,
        )
    }
}

/// The width of the arrows of a number field in CSS pixels.
const NUMBER_ARROWS: f32 = 11.0;

/// The content box of a control on the card.
pub(super) fn content_box(node: &BoxNode) -> super::style_values::Rect {
    let (border, padding) = (node.border, node.padding);
    Bounds {
        origin: frame(node).origin
            + point(
                px((border.left + padding.left) as f32),
                px((border.top + padding.top) as f32),
            ),
        size: size(
            px(
                (node.width - border.left - border.right - padding.left - padding.right).max(0.0)
                    as f32,
            ),
            px(
                (node.height - border.top - border.bottom - padding.top - padding.bottom).max(0.0)
                    as f32,
            ),
        ),
    }
}

/// A line of the text of a control and its place on the card.
pub(super) struct Line<'t> {
    pub text: &'t str,
    pub x: f64,
    pub y: f64,
    pub right_to_left: bool,
    /// The color, unless it is the one of the control.
    pub color: Option<u32>,
    /// The opacity within the one of the control.
    pub fade: Option<f32>,
}

/// What a field shows, one over the other.
#[derive(Clone, Copy)]
enum Part {
    Text,
    Caret,
}

impl SharedPainter<'_> {
    pub(super) fn paint_control_line(
        &self,
        (node, opacity): (&BoxNode, f32),
        setting: &Setting,
        line: &Line,
        window: &mut Window,
        cx: &mut App,
    ) {
        let mut x = line.x - node.x;
        let y = line.y - node.y;
        for (text, right_to_left) in directed(line.text, line.right_to_left) {
            let width = setting.measure(&text);
            let fragment = TextLineFragment {
                line: 0,
                text,
                node_id: Some(node.id.clone()),
                list_marker: false,
                right_to_left,
                marker_symbol: None,
                turn: None,
                squeeze: None,
                glyphs: Vec::new(),
                x,
                y,
                width,
                height: setting.line_height,
                baseline: y + setting.leading + setting.ascent,
                style: TextStyle {
                    white_space: "pre".to_owned(),
                    ..setting.style.clone()
                },
            };
            let ink = TextInk {
                color: line.color,
                fade: line.fade,
                backgrounds: &[],
                pass: Default::default(),
            };
            self.paint_text(node, &fragment, ink, opacity, window, cx);
            x += width;
        }
    }

    pub(super) fn control_text_style(&self, values: &Values) -> TextStyle {
        text_font::style_of(values)
    }

    pub(super) fn paint_control_text(
        &self,
        (node, opacity): (&BoxNode, f32),
        entry: &Value,
        values: &Values,
        content: super::style_values::Rect,
        window: &mut Window,
        cx: &mut App,
    ) {
        // The cursor keeps the look of the field when a placeholder has one of its own.
        let (cursor, cursor_opacity) = (values, opacity);
        let (mut values, mut fade) = (values, None);
        let (text, color) = match painted(entry, values) {
            Some(Shown::Value(text)) => (text, None),
            Some(Shown::Placeholder(text)) => {
                let look = self.context.placeholder(&node.id, values);
                values = look.values;
                fade = Some(look.opacity);
                (text, Some(look.color))
            }
            // An empty field still shows its cursor.
            None if caret::shows(entry) => (String::new(), None),
            None => return,
        };
        let text = dui_layout::letter_case::shown(
            &text,
            keyword(values, "textTransform").unwrap_or("none"),
            keyword(values, "contentLanguage").unwrap_or_default(),
            "",
        );
        let mut content = content;
        let numeric = matches!(
            native_controls::kind(entry),
            Some(native_controls::Kind::Input(InputKind::Number))
        );
        if numeric {
            // The two arrows of a number field keep their room with any look, shown or not.
            let arrows = px(NUMBER_ARROWS * self.css_pixel(&node.id)).min(content.size.width);
            content.size.width -= arrows;
            if keyword(values, "writingDirection") == Some("rtl") {
                content.origin.x += arrows;
            }
        }
        let area = self.tag(node) == "textarea";
        let style = text_font::style_of(values);
        let web = self.context.web;
        let setting = match native_controls::kind(entry) {
            Some(native_controls::Kind::Menu) => Setting::option(window, web, style),
            Some(native_controls::Kind::Input(InputKind::Button)) => {
                Setting::normal(window, web, style)
            }
            _ => Setting::new(window, web, style).by_mode(values, window),
        };
        let (width, height) = (
            f64::from(f32::from(content.size.width)),
            f64::from(f32::from(content.size.height)),
        );
        let unit = f64::from(self.css_pixel(&node.id));
        let wraps = area && keyword(values, "whiteSpace").is_none_or(|wrap| wrap != "pre");
        let lines = if wraps {
            wrapped(&text, width, |text| setting.measure(text))
        } else if area {
            text.split('\n')
                .map(|line| line.trim_end_matches('\r').to_owned())
                .collect()
        } else {
            vec![line_glyphs(&text).into_owned()]
        };
        let line_height = setting.line_height;
        let top = f64::from(f32::from(content.origin.y))
            + if area {
                0.0
            } else {
                ((height - line_height) / 2.0).floor()
            };
        let rtl = keyword(values, "writingDirection") == Some("rtl");
        let under = caret::is_under_text(cursor);
        let mut paint = |window: &mut Window, parts: &[Part]| {
            for (index, text) in lines.iter().enumerate() {
                let taken = setting.width(text.trim_end(), unit);
                // Text that does not fit starts at the start of the field.
                let spare = width - taken;
                let x = match (keyword(values, "textAlign"), rtl) {
                    (Some("center"), _) if spare > 0.0 => spare / 2.0,
                    (Some("right"), _) | (Some("end"), false) if spare > 0.0 => spare,
                    (Some("left"), _) | (Some("end"), true) if spare > 0.0 => 0.0,
                    (_, true) => spare,
                    (_, false) => 0.0,
                };
                let line = Line {
                    text,
                    x: f64::from(f32::from(content.origin.x)) + x,
                    y: top + index as f64 * line_height,
                    right_to_left: rtl,
                    color,
                    fade,
                };
                let caret = (index == 0 && caret::shows(entry)).then(|| {
                    let first = text.chars().next().map(String::from);
                    caret::CaretLine {
                        start: line.x + if rtl { taken } else { 0.0 },
                        from: f64::from(f32::from(content.origin.x)),
                        limit: f64::from(f32::from(content.right())),
                        top: line.y + setting.leading,
                        height: setting.ascent + setting.descent,
                        character: setting.measure(first.as_deref().unwrap_or("0")),
                        middle: line.y + line_height / 2.0,
                    }
                });
                for part in parts {
                    match (part, caret) {
                        (Part::Text, _) => {
                            self.paint_control_line((node, opacity), &setting, &line, window, cx);
                        }
                        (Part::Caret, Some(caret)) => {
                            self.paint_caret(cursor_opacity, cursor, caret, window);
                        }
                        (Part::Caret, None) => {}
                    }
                }
            }
        };
        // A field shows the part of its text that fits, and never text over its padding; a
        // text area scrolls, so its text goes on to the border.
        let whole = frame(node);
        let field = if area {
            let edge = |width: f64| px(-(width as f32));
            whole.extend(gpui::Edges {
                top: edge(node.border.top),
                right: edge(node.border.right + node.scrollbar.right),
                bottom: edge(node.border.bottom + node.scrollbar.bottom),
                left: edge(node.border.left + node.scrollbar.left),
            })
        } else {
            Bounds {
                origin: point(content.origin.x, whole.origin.y),
                size: size(content.size.width, whole.size.height),
            }
        };
        let order = if under {
            [Part::Caret, Part::Text]
        } else {
            [Part::Text, Part::Caret]
        };
        if !caret::is_moved(cursor) {
            with_clip(window, field, Default::default(), |window| {
                paint(window, &order);
            });
            return;
        }
        // A cursor moved from its place may stand past the edge of its field.
        for part in order {
            match part {
                Part::Text => with_clip(window, field, Default::default(), |window| {
                    paint(window, &[Part::Text]);
                }),
                Part::Caret => paint(window, &[Part::Caret]),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn control(tag: &str, props: &[(&str, &str)]) -> Value {
        let props: serde_json::Map<String, Value> = props
            .iter()
            .map(|(name, value)| {
                (
                    (*name).to_owned(),
                    json!({"kind": "literal", "value": value}),
                )
            })
            .collect();
        json!({"kind": "element", "tag": tag, "props": props})
    }

    fn mask(mark: &str) -> Values {
        [(
            "textMask".to_owned(),
            crate::RValue::Keyword(mark.to_owned()),
        )]
        .into()
    }

    #[test]
    fn a_line_splits_into_pieces_of_one_direction() {
        let piece = |text: &str, odd| (text.to_owned(), odd);
        // Chrome draws the value `abc!` of a right-to-left field as `!abc`.
        assert_eq!(
            directed("abc!", true),
            [piece("!", true), piece("abc", false)]
        );
        assert_eq!(directed("abc!", false), [piece("abc!", false)]);
        assert!(directed("", true).is_empty());
    }

    #[test]
    fn a_password_is_never_painted_as_written() {
        let dots = Some(Shown::Value("\u{2022}".repeat(7)));
        for kind in ["password", "PASSWORD", "Password"] {
            for name in ["value", "data-dui-control-value"] {
                let field = control("input", &[("type", kind), (name, "hunter2")]);
                // Without the mask of the browser's own style sheet, and with one that a
                // style of the page took away or set to something unknown.
                for values in [Values::new(), mask("none"), mask("disc"), mask("sparkles")] {
                    assert_eq!(painted(&field, &values), dots, "{kind} {name}");
                }
            }
        }
        let empty = control("input", &[("type", "password"), ("placeholder", "Secret")]);
        assert_eq!(
            painted(&empty, &mask("disc")),
            Some(Shown::Placeholder("Secret".into()))
        );
    }

    #[test]
    fn a_masked_value_is_painted_as_marks_and_its_placeholder_as_written() {
        let value = control("input", &[("value", "hunter2")]);
        assert_eq!(
            painted(&value, &mask("disc")),
            Some(Shown::Value("\u{2022}".repeat(7)))
        );
        assert_eq!(
            painted(&value, &Values::new()),
            Some(Shown::Value("hunter2".into()))
        );
        let placeholder = control("input", &[("placeholder", "Password")]);
        assert_eq!(
            painted(&placeholder, &mask("disc")),
            Some(Shown::Placeholder("Password".into()))
        );
    }

    #[test]
    fn an_empty_field_shows_its_placeholder_and_a_live_value_comes_first() {
        // Chrome shows `Search` for `<input value="" placeholder=Search>`.
        let empty = control("input", &[("value", ""), ("placeholder", "Search")]);
        assert_eq!(shown(&empty), Some(Shown::Placeholder("Search".into())));
        let live = control(
            "input",
            &[
                ("value", ""),
                ("data-dui-control-value", "typed text"),
                ("placeholder", "Search"),
            ],
        );
        assert_eq!(shown(&live), Some(Shown::Value("typed text".into())));
        let cleared = control(
            "input",
            &[
                ("value", "old"),
                ("data-dui-control-value", ""),
                ("placeholder", "Search"),
            ],
        );
        assert_eq!(shown(&cleared), Some(Shown::Placeholder("Search".into())));
        let mut area = control("textarea", &[("placeholder", "Notes")]);
        assert_eq!(shown(&area), Some(Shown::Placeholder("Notes".into())));
        area["children"] = json!([{"kind": "text", "parts": [{"kind": "literal", "value": "hi"}]}]);
        assert_eq!(shown(&area), Some(Shown::Value("hi".into())));
        for kind in ["checkbox", "radio", "range", "color"] {
            let input = control(
                "input",
                &[("type", kind), ("value", "7"), ("placeholder", "x")],
            );
            assert_eq!(shown(&input), None, "{kind}");
        }
    }

    #[test]
    fn a_text_area_wraps_like_preserved_text() {
        let width = |text: &str| text.chars().count() as f64;
        assert_eq!(
            wrapped("one two  three\n\nabcdefghij", 8.0, width),
            ["one two  ", "three", "", "abcdefgh", "ij"]
        );
    }

    #[test]
    fn the_field_of_a_date_is_a_whole_number_of_units_wide() {
        // `01` in Menlo at 13.33 px, whose glyphs advance by 513.63 units, in Chrome 161.
        assert_eq!(super::in_layout_units(1027.26 / 64.0, 1.0), 1028.0 / 64.0);
        assert_eq!(super::in_layout_units(2054.52 / 64.0, 2.0), 2056.0 / 64.0);
        assert_eq!(super::in_layout_units(0.0, 1.0), 0.0);
        assert_eq!(super::in_layout_units(8.0, 1.0), 8.0);
    }
}
