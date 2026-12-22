//! The text form controls show: which text it is, and where it goes in the box.
//!
//! `dui-layout` gives controls a box and no text lines. The text is one line in the middle of
//! the content box, or the wrapped lines of a `<textarea>` from its top (HTML §15.5).

use super::{
    BTreeMap, SharedPainter, Value, Values, control_value, frame, keyword, line_glyphs,
    literal_prop, selected_option_text, styled_runs, text_font, tracked_width, with_clip,
};
use dui_layout::{BoxNode, TextLineFragment, TextStyle};
use gpui::{App, Bounds, SharedString, Window, point, px, size};

/// Text a control shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Shown {
    Value(String),
    Placeholder(String),
}

/// The color of `::placeholder` in the browser's own style sheet.
const PLACEHOLDER_COLOR: u32 = 0x757575ff;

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
                    "checkbox" | "radio" | "range" | "color" | "file" | "image" | "hidden"
                )
            {
                // The value of these is not shown as text.
                return None;
            }
            let value = text_prop(node, "data-dui-control-value")
                .or_else(|| text_prop(node, "value"))
                .or_else(|| {
                    (tag == "textarea")
                        .then(|| crate::descendant_text(node).ok())
                        .flatten()
                });
            value.and_then(own).or_else(|| {
                // HTML §4.10.5.3.10: the types that have a placeholder.
                let holds = tag == "textarea"
                    || !matches!(
                        kind.as_str(),
                        "button"
                            | "submit"
                            | "reset"
                            | "date"
                            | "datetime-local"
                            | "month"
                            | "time"
                            | "week"
                    );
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

impl SharedPainter<'_> {
    pub(super) fn paint_control_text(
        &self,
        node: &BoxNode,
        entry: &Value,
        values: &BTreeMap<String, crate::RValue>,
        opacity: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (text, color) = match painted(entry, values) {
            Some(Shown::Value(text)) => (text, None),
            Some(Shown::Placeholder(text)) => (text, Some(PLACEHOLDER_COLOR)),
            None => return,
        };
        let text = crate::apply_css_text_transform(
            &text,
            keyword(values, "textTransform").unwrap_or("none"),
        );
        let style = text_font::style_of(values);
        let web = self.context.web;
        let system = window.text_system().clone();
        let content = Bounds {
            origin: frame(node).origin
                + point(
                    px((node.border.left + node.padding.left) as f32),
                    px((node.border.top + node.padding.top) as f32),
                ),
            size: size(
                px((node.width
                    - node.border.left
                    - node.border.right
                    - node.padding.left
                    - node.padding.right)
                    .max(0.0) as f32),
                px((node.height
                    - node.border.top
                    - node.border.bottom
                    - node.padding.top
                    - node.padding.bottom)
                    .max(0.0) as f32),
            ),
        };
        let measure = |text: &str| {
            let glyphs = line_glyphs(text);
            if glyphs.is_empty() {
                return 0.0;
            }
            let runs = styled_runs(&system, &glyphs, &style, web);
            let line = system.shape_line(
                SharedString::from(glyphs.to_string()),
                px(style.font.size as f32),
                &runs,
                None,
            );
            let font = &style.font;
            tracked_width(line.width, &glyphs, font.letter_spacing, font.word_spacing)
        };
        let (width, height) = (
            f64::from(f32::from(content.size.width)),
            f64::from(f32::from(content.size.height)),
        );
        let area = self.tag(node) == "textarea";
        let lines = if area {
            wrapped(&text, width, measure)
        } else {
            vec![line_glyphs(&text).into_owned()]
        };
        let (over, under) = text_font::first_line_extent(&system, &style, web);
        let line_height = style.line_height.unwrap_or(over + under);
        let font = text_font::first_metrics(&system, &style, web);
        let (ascent, descent) = (font.ascent.round(), font.descent.round());
        let leading = match style.line_height {
            Some(line) => ((line - ascent - descent) / 2.0).floor(),
            None => over - ascent,
        };
        let top = f64::from(f32::from(content.origin.y)) - node.y
            + if area {
                0.0
            } else {
                ((height - line_height) / 2.0).floor()
            };
        let rtl = keyword(values, "writingDirection") == Some("rtl");
        let mut paint = |window: &mut Window| {
            for (index, text) in lines.iter().enumerate() {
                let y = top + index as f64 * line_height;
                let taken = measure(text.trim_end());
                let spare = (width - taken).max(0.0);
                let x = match (keyword(values, "textAlign"), rtl) {
                    (Some("center"), _) => spare / 2.0,
                    (Some("right"), _) | (Some("end"), false) => spare,
                    (Some("left"), _) | (Some("end"), true) => 0.0,
                    (_, true) => spare,
                    (_, false) => 0.0,
                };
                let mut x = f64::from(f32::from(content.origin.x)) - node.x + x;
                for (text, right_to_left) in directed(text, rtl) {
                    let taken = measure(&text);
                    let fragment = TextLineFragment {
                        line: index,
                        text,
                        node_id: Some(node.id.clone()),
                        list_marker: false,
                        right_to_left,
                        marker_symbol: None,
                        turn: None,
                        squeeze: None,
                        x,
                        y,
                        width: taken,
                        height: line_height,
                        baseline: y + leading + ascent,
                        style: TextStyle {
                            white_space: "pre".to_owned(),
                            ..style.clone()
                        },
                    };
                    let ink = super::TextInk {
                        color,
                        ..super::TextInk::default()
                    };
                    self.paint_text(node, &fragment, ink, opacity, window, cx);
                    x += taken;
                }
            }
        };
        // A field shows the part of its text that fits, and never text over its padding.
        let whole = frame(node);
        let field = Bounds {
            origin: point(content.origin.x, whole.origin.y),
            size: size(content.size.width, whole.size.height),
        };
        with_clip(window, field, Default::default(), &mut paint);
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
}
