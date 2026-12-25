//! The text of a control, set in lines: what the window and an effect group both draw.

use super::{
    caret,
    control_text::{Line, NUMBER_ARROWS, Setting, Shown, content_box, painted, wrapped},
    native_controls,
    painter::SharedPainter,
    style_values::{Rect, Values, frame, keyword},
    text_font,
    text_runs::line_glyphs,
};
use dui_layout::{BoxNode, TextLineFragment, controls::InputKind};
use gpui::{Bounds, Window, point, px, size};
use serde_json::Value;

pub(super) struct SetLine {
    pub text: String,
    x: f64,
    y: f64,
    /// The width of the text without the spaces at its end.
    pub width: f64,
}

pub(super) struct SetText {
    pub setting: Setting,
    pub lines: Vec<SetLine>,
    pub right_to_left: bool,
    /// The colour, unless it is the one of the control.
    pub color: Option<u32>,
    /// The opacity of the text in the control.
    pub opacity: f32,
    /// The part of the box that has room for text.
    pub content: Rect,
    /// The part of the box that shows it.
    pub field: Rect,
}

impl SetText {
    pub fn line(&self, index: usize) -> Line<'_> {
        let line = &self.lines[index];
        Line {
            text: &line.text,
            x: line.x,
            y: line.y,
            right_to_left: self.right_to_left,
            color: self.color,
            fade: Some(self.opacity),
        }
    }

    pub fn fragments(&self, node: &BoxNode) -> Vec<TextLineFragment> {
        (0..self.lines.len())
            .flat_map(|index| self.line(index).fragments(node, &self.setting))
            .collect()
    }
}

/// A field shows the part of its text that fits, and never text over its padding; a text area
/// scrolls, so its text goes on to the border.
fn shown_part(node: &BoxNode, content: Rect, area: bool) -> Rect {
    let whole = frame(node);
    if !area {
        return Bounds {
            origin: point(content.origin.x, whole.origin.y),
            size: size(content.size.width, whole.size.height),
        };
    }
    let edge = |width: f64| px(-(width as f32));
    whole.extend(gpui::Edges {
        top: edge(node.border.top),
        right: edge(node.border.right + node.scrollbar.right),
        bottom: edge(node.border.bottom + node.scrollbar.bottom),
        left: edge(node.border.left + node.scrollbar.left),
    })
}

/// Whether a control shows nothing but its box and a text in it, with no cursor.
pub(super) fn is_plain_field(entry: &Value) -> bool {
    let kind = native_controls::kind(entry);
    let text = matches!(
        kind,
        Some(
            native_controls::Kind::Field
                | native_controls::Kind::Input(
                    InputKind::Text | InputKind::Search | InputKind::Number | InputKind::Button
                )
        )
    );
    text && !caret::shows(entry)
}

impl SharedPainter<'_> {
    /// The text of a plain field in its box.
    pub(super) fn field_text(&self, node: &BoxNode, window: &Window) -> Option<SetText> {
        let entry = self.context.nodes.get(&node.id)?;
        let values = self.values(node);
        self.set_control_text(node, entry, &values, content_box(node), window)
    }

    /// Sets the text of a control in the part `content` of its box. `None` when it shows
    /// neither a text nor a cursor.
    pub(super) fn set_control_text(
        &self,
        node: &BoxNode,
        entry: &Value,
        values: &Values,
        mut content: Rect,
        window: &Window,
    ) -> Option<SetText> {
        let (mut values, mut opacity) = (values, 1.0);
        let own;
        let (text, color) = match painted(entry, values) {
            Some(Shown::Value(text)) => (text, None),
            Some(Shown::Placeholder(text)) => {
                let look = self.context.placeholder(&node.id, values, self.scale);
                own = look.values;
                values = &own;
                opacity = look.opacity;
                (text, Some(look.color))
            }
            // An empty field still shows its cursor.
            None if caret::shows(entry) => (String::new(), None),
            None => return None,
        };
        let text = dui_layout::letter_case::shown(
            &text,
            keyword(values, "textTransform").unwrap_or("none"),
            keyword(values, "contentLanguage").unwrap_or_default(),
            "",
        );
        let kind = native_controls::kind(entry);
        let rtl = keyword(values, "writingDirection") == Some("rtl");
        let unit = self.css_pixel(&node.id);
        if matches!(kind, Some(native_controls::Kind::Input(InputKind::Number))) {
            // The two arrows of a number field keep their room with any look, shown or not.
            let arrows = px(NUMBER_ARROWS * unit).min(content.size.width);
            content.size.width -= arrows;
            if rtl {
                content.origin.x += arrows;
            }
        }
        let area = self.tag(node) == "textarea";
        let style = text_font::style_of(values);
        let web = self.context.web;
        let setting = match kind {
            Some(native_controls::Kind::Menu) => Setting::option(window, web, style),
            Some(native_controls::Kind::Input(InputKind::Button)) => {
                Setting::normal(window, web, style)
            }
            _ => Setting::new(window, web, style).by_mode(values, window),
        };
        let [left, top, width, height] = [
            content.origin.x,
            content.origin.y,
            content.size.width,
            content.size.height,
        ]
        .map(|side| f64::from(f32::from(side)));
        let wraps = area && keyword(values, "whiteSpace").is_none_or(|wrap| wrap != "pre");
        let lines = if wraps {
            wrapped(&text, width, |text| setting.measure(text))
        } else if area {
            let lines = text.split('\n');
            lines
                .map(|line| line.trim_end_matches('\r').to_owned())
                .collect()
        } else {
            vec![line_glyphs(&text).into_owned()]
        };
        let line_height = setting.line_height;
        let top = if area {
            top
        } else {
            top + ((height - line_height) / 2.0).floor()
        };
        let lines = lines.into_iter().enumerate().map(|(index, text)| {
            let taken = setting.width(text.trim_end(), f64::from(unit));
            // Text that does not fit starts at the start of the field.
            let spare = width - taken;
            let x = match (keyword(values, "textAlign"), rtl) {
                (Some("center"), _) if spare > 0.0 => spare / 2.0,
                (Some("right"), _) | (Some("end"), false) if spare > 0.0 => spare,
                (Some("left"), _) | (Some("end"), true) if spare > 0.0 => 0.0,
                (_, true) => spare,
                (_, false) => 0.0,
            };
            SetLine {
                text,
                x: left + x,
                y: top + index as f64 * line_height,
                width: taken,
            }
        });
        Some(SetText {
            lines: lines.collect(),
            setting,
            right_to_left: rtl,
            color,
            opacity,
            content,
            field: shown_part(node, content, area),
        })
    }
}
