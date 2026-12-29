//! What a form control shows inside its box besides one text: the options of an open list,
//! the fields and the icon of a date, the button of a file control, the color of a color
//! control and the arrow of a menu. The places are the ones of Chrome's own boxes.

use super::{
    clips::with_clip,
    control_text::{Line, Setting, content_box},
    native_controls::{self, Kind, Pen, snapped, text_attribute},
    painter::SharedPainter,
    style_values::{Values, color_value, frame, keyword},
};
use dui_core::source_model as sm;
use dui_layout::{
    BoxNode,
    controls::{DateTimeKind, DateTimePart, InputKind, SelectRow, date_time_parts, select_rows},
    date_time_icon, list_line_height,
};
use gpui::{App, Bounds, Window, point, px, size};
use serde_json::Value;

/// The options of an open list: the selected one, and the text of one that is disabled.
struct OptionColors {
    selected: (u32, u32),
    disabled: u32,
}

const LIGHT_OPTIONS: OptionColors = OptionColors {
    selected: (0xcececeff, 0x101010ff),
    disabled: 0x808080ff,
};
const DARK_OPTIONS: OptionColors = OptionColors {
    selected: (0x545454ff, 0xffffffff),
    disabled: 0xaaaaaaff,
};

impl SharedPainter<'_> {
    /// Paints what a control shows inside its box.
    pub(super) fn paint_control_content(
        &self,
        of: (&BoxNode, f32),
        entry: &Value,
        values: &Values,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (node, opacity) = of;
        let content = content_box(node);
        let unit = self.css_pixel(&node.id);
        let right_to_left = keyword(values, "writingDirection") == Some("rtl");
        let ink = color_value(values, "color").unwrap_or(0x000000ff);
        match native_controls::kind(entry) {
            Some(Kind::Menu) => {
                let plain = keyword(values, "appearance") == Some("none");
                let mut text = content;
                if !plain {
                    let (near, far) = (px(4.0 * unit), px(12.0 * unit));
                    text.origin.x += if right_to_left { far } else { near };
                    text.size.width = (text.size.width - near - far).max(px(0.0));
                }
                self.paint_control_text(of, entry, values, text, window, cx);
                if !plain {
                    let mut pen = Pen {
                        window,
                        opacity,
                        unit,
                    };
                    pen.arrow(snapped(frame(node)), right_to_left, ink);
                }
            }
            Some(Kind::List) => self.paint_options(of, entry, values, window, cx),
            Some(Kind::Input(InputKind::DateTime(kind))) => {
                self.paint_date_time(of, (kind, entry), values, window, cx);
            }
            Some(Kind::Input(InputKind::Color)) => {
                let area = Bounds {
                    origin: content.origin + point(px(2.0 * unit), px(4.0 * unit)),
                    size: size(
                        (content.size.width - px(4.0 * unit)).max(px(0.0)),
                        (content.size.height - px(8.0 * unit)).max(px(0.0)),
                    ),
                };
                let color = text_attribute(entry, "data-dui-control-value")
                    .or_else(|| text_attribute(entry, "value"))
                    .and_then(|text| simple_color(&text))
                    .unwrap_or(0x000000ff);
                let mut pen = Pen {
                    window,
                    opacity,
                    unit,
                };
                let area = snapped(area);
                pen.rectangle(area, px(0.0), 0x777777ff);
                let line = pen.px(1.0).max(px(1.0)).floor();
                let mut inside = area;
                inside.origin += point(line, line);
                inside.size.width = (inside.size.width - line * 2.0).max(px(0.0));
                inside.size.height = (inside.size.height - line * 2.0).max(px(0.0));
                pen.rectangle(inside, px(0.0), color);
            }
            Some(Kind::Input(InputKind::Range)) => {
                if keyword(values, "appearance") == Some("none") {
                    self.paint_bare_slider(node, entry, values, opacity, window);
                }
            }
            Some(Kind::Input(InputKind::File)) => {
                self.paint_file(of, entry, values, window, cx);
            }
            _ => self.paint_control_text(of, entry, values, content, window, cx),
        }
    }

    fn paint_options(
        &self,
        of: (&BoxNode, f32),
        entry: &Value,
        values: &Values,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (node, opacity) = of;
        let Ok(sm::Node::Element(select)) = serde_json::from_value(entry.clone()) else {
            return;
        };
        let unit = self.css_pixel(&node.id);
        let content = content_box(node);
        let web = self.context.web;
        let style = self.control_text_style(values);
        let regular = Setting::option(window, web, style.clone(), f64::from(self.scale));
        let mut heavy = style;
        heavy.font.weight = 700.0;
        let bold = Setting::option(window, web, heavy, f64::from(self.scale));
        let row_height = list_line_height(
            regular.line_height,
            regular.style.font.size,
            f64::from(unit),
        );
        let right_to_left = keyword(values, "writingDirection") == Some("rtl");
        let colors = if self.dark(&node.id) {
            DARK_OPTIONS
        } else {
            LIGHT_OPTIONS
        };
        // A separator is a gap here. Gaps that follow each other are one gap.
        let gap = regular.style.font.size * 0.5;
        let mut rows = select_rows(&select);
        rows.dedup_by(|next, last| next.rule && last.rule);
        let disabled = self.disabled(entry);
        // The list starts with the first selected option when that is not on its first page.
        let visible = f64::from(f32::from(content.size.height));
        let selected = rows.iter().position(|row| row.selected);
        let height = |rows: &[SelectRow]| {
            let gaps = rows.iter().filter(|row| row.rule).count() as f64;
            (rows.len() as f64 - gaps) * row_height + gaps * gap
        };
        let below = selected.map_or(0.0, |index| height(&rows[..=index]) - visible);
        let scrolled = below.clamp(0.0, (height(&rows) - visible).max(0.0));
        let multiple = text_attribute(entry, "multiple").is_some();
        let last_selected = rows.iter().rposition(|row| row.selected);
        with_clip(
            window,
            content,
            Default::default(),
            &mut |window: &mut Window| {
                let mut y = f64::from(f32::from(content.origin.y)) - scrolled;
                for (index, row) in rows.iter().enumerate() {
                    if row.rule {
                        y += gap;
                        continue;
                    }
                    let area = Bounds {
                        origin: point(content.origin.x, px(y as f32)),
                        size: size(content.size.width, px(row_height as f32)),
                    };
                    y += row_height;
                    if area.bottom() <= content.top() || area.top() >= content.bottom() {
                        continue;
                    }
                    let mut pen = Pen {
                        window,
                        opacity,
                        unit,
                    };
                    let chosen = row.selected && (multiple || last_selected == Some(index));
                    if chosen {
                        pen.rectangle(snapped(area), px(0.0), colors.selected.0);
                    }
                    let color = if row.disabled || disabled {
                        Some(colors.disabled)
                    } else {
                        chosen.then_some(colors.selected.1)
                    };
                    let setting = if row.group { &bold } else { &regular };
                    let start = if row.grouped && !row.group { 20.0 } else { 2.0 };
                    let start = start * f64::from(unit);
                    let left = f64::from(f32::from(area.left()));
                    let x = if right_to_left {
                        left + f64::from(f32::from(area.size.width))
                            - start
                            - setting.width(&row.text, f64::from(unit))
                    } else {
                        left + start
                    };
                    let line = Line {
                        text: &row.text,
                        x,
                        y: f64::from(f32::from(area.top())),
                        right_to_left,
                        color,
                        fade: None,
                    };
                    self.paint_control_line(of, setting, &line, window, cx);
                }
            },
        );
    }

    fn paint_date_time(
        &self,
        of: (&BoxNode, f32),
        (kind, entry): (DateTimeKind, &Value),
        values: &Values,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (node, opacity) = of;
        let unit = f64::from(self.css_pixel(&node.id));
        let content = content_box(node);
        let web = self.context.web;
        let setting = Setting::new(
            window,
            web,
            self.control_text_style(values),
            f64::from(self.scale),
        );
        let live = |name: &str| match name {
            "value" => text_attribute(entry, "data-dui-control-value")
                .or_else(|| text_attribute(entry, "value")),
            name => text_attribute(entry, name),
        };
        let icon = date_time_icon(kind, setting.style.font.size, unit);
        let side = icon.side + 2.0 * icon.padding;
        let left = f64::from(f32::from(content.origin.x));
        let width = f64::from(f32::from(content.size.width));
        let height = f64::from(f32::from(content.size.height));
        let top = f64::from(f32::from(content.origin.y));
        let y = top + (height - setting.line_height) / 2.0;
        let room = (width - side - icon.start_margin).max(0.0);
        let field = Bounds {
            origin: content.origin,
            size: size(px(room as f32), content.size.height),
        };
        with_clip(
            window,
            field,
            Default::default(),
            &mut |window: &mut Window| {
                let mut x = left;
                for part in date_time_parts(kind, live) {
                    let (text, around) = match &part {
                        DateTimePart::Separator(text) => (*text, 0.0),
                        DateTimePart::Field { shown, .. } => (shown.as_str(), unit),
                    };
                    let line = Line {
                        text,
                        x: x + around,
                        y,
                        right_to_left: false,
                        color: None,
                        fade: None,
                    };
                    self.paint_control_line(of, &setting, &line, window, cx);
                    x += setting.width(text, unit) + 2.0 * around;
                }
            },
        );
        let picture = Bounds {
            origin: point(
                px((left + width - side + icon.padding) as f32),
                px((top + (height - icon.side) / 2.0) as f32),
            ),
            size: size(px(icon.side as f32), px(icon.side as f32)),
        };
        // Chrome hides the icon of a control that opens no picker.
        if self.disabled(entry) || text_attribute(entry, "readonly").is_some() {
            return;
        }
        let picture = snapped(picture);
        let mut pen = Pen {
            window,
            opacity,
            unit: unit as f32,
        };
        // The icon does not take the text color: it is black, or white in the dark scheme.
        let color = if self.dark(&node.id) {
            0xffffffff
        } else {
            0x000000ff
        };
        if kind == DateTimeKind::Time {
            pen.clock(picture, color);
        } else {
            pen.calendar(picture, color);
        }
    }

    fn paint_file(
        &self,
        of: (&BoxNode, f32),
        entry: &Value,
        values: &Values,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (node, opacity) = of;
        let unit = self.css_pixel(&node.id);
        let content = content_box(node);
        let web = self.context.web;
        let setting = Setting::normal(
            window,
            web,
            self.control_text_style(values),
            f64::from(self.scale),
        );
        let label = if text_attribute(entry, "multiple").is_some() {
            "Choose Files"
        } else {
            "Choose File"
        };
        let right_to_left = keyword(values, "writingDirection") == Some("rtl");
        let place = |left: f64, width: f64| {
            if right_to_left {
                f64::from(f32::from(content.right())) - left - width
            } else {
                f64::from(f32::from(content.left())) + left
            }
        };
        let label_width = setting.width(label, f64::from(unit));
        let button_width = label_width + 16.0 * f64::from(unit);
        let button_height = setting.line_height + 6.0 * f64::from(unit);
        let top = f64::from(f32::from(content.top()))
            + (f64::from(f32::from(content.size.height)) - button_height) / 2.0;
        let button = Bounds {
            origin: point(px(place(0.0, button_width) as f32), px(top as f32)),
            size: size(px(button_width as f32), px(button_height as f32)),
        };
        let disabled = self.disabled(entry);
        let mut pen = Pen {
            window,
            opacity,
            unit,
        };
        pen.button(snapped(button), self.dark(&node.id), disabled);
        let y = top + 3.0 * f64::from(unit);
        let label_line = Line {
            text: label,
            x: place(8.0 * f64::from(unit), label_width),
            y,
            right_to_left: false,
            color: Some(native_controls::button_text(self.dark(&node.id), disabled)),
            fade: None,
        };
        self.paint_control_line(of, &setting, &label_line, window, cx);
        let text = "No file chosen";
        let start = button_width + 4.0 * f64::from(unit);
        let line = Line {
            text,
            x: place(start, setting.width(text, f64::from(unit))),
            y,
            right_to_left: false,
            color: None,
            fade: None,
        };
        with_clip(
            window,
            content,
            Default::default(),
            &mut |window: &mut Window| {
                self.paint_control_line(of, &setting, &line, window, cx);
            },
        );
    }
}

/// A valid simple color (HTML §2.3.6): `#` and six hexadecimal digits.
fn simple_color(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6)?;
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16)
        .ok()
        .map(|color| color << 8 | 0xff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_control_shows_a_simple_color_or_black() {
        assert_eq!(simple_color("#Ff8000"), Some(0xff8000ff));
        for text in ["", "red", "#f80", "#ff80000", "#gg0000", "ff8000"] {
            assert_eq!(simple_color(text), None, "{text}");
        }
    }
}
