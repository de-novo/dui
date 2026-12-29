//! The panel of `<audio controls>` and `<video controls>` before anything is played.
//!
//! No specification gives this look (HTML §4.8.11.10 leaves it to the user agent). The places
//! and colors are measured from enlarged pictures of Chrome. The panel follows the width of
//! the element: the time and then the volume give way when there is no room for them.

mod icons;
mod places;

use places::{Panel, places};

use super::{
    control_text::{Line, Setting},
    native_controls::{Pen, rounded, text_attribute},
    painter::SharedPainter,
    style_values::{Values, frame},
};
use dui_layout::BoxNode;
use gpui::{App, Bounds, Pixels, Point, Window, point, px, size};
use serde_json::Value;

/// Whether an element shows a panel of its own.
pub(super) fn has_panel(node: &Value) -> bool {
    matches!(
        node.get("tag").and_then(Value::as_str),
        Some("audio" | "video")
    ) && text_attribute(node, "controls").is_some()
}

const TIME_SIZE: f64 = 14.0;
/// From the top of the line to its baseline: the time stands on it.
const BASELINE: f32 = 5.0;

/// The colors of a panel. The parts that wait for a file are see-through.
struct Colors {
    panel: u32,
    icon: u32,
    more: u32,
    time: u32,
    track: u32,
}

const AUDIO: Colors = Colors {
    panel: 0xf1f3f4ff,
    icon: 0x0000004d,
    more: 0x000000ff,
    time: 0x212121ff,
    track: 0x00000033,
};
const DARK_AUDIO: Colors = Colors {
    panel: 0x4e4e4eff,
    icon: 0xffffff4d,
    more: 0xffffffff,
    time: 0xe9e9e9ff,
    track: 0xffffff33,
};
/// The same in both color schemes.
const VIDEO: Colors = Colors {
    panel: 0x333333ff,
    icon: 0xffffff4d,
    more: 0xffffff4d,
    time: 0xffffffff,
    track: 0xffffff4d,
};

/// A taller audio element has its panel at the bottom.
const PANEL_HEIGHT: f32 = 54.0;

/// Whether the page takes both commands out of the menu of a player, which leaves none.
fn has_menu(node: &Value) -> bool {
    let list = text_attribute(node, "controlslist")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let without = |word| list.split_ascii_whitespace().any(|one| one == word);
    !(without("nodownload") && without("noplaybackrate"))
}

/// How dark the shade over the lower part of a video is, from 0 to 51, by the distance to its
/// bottom.
const SHADE: [(f32, f32); 17] = [
    (0.0, 51.0),
    (2.0, 51.0),
    (12.0, 50.0),
    (27.0, 45.0),
    (32.0, 42.0),
    (42.0, 36.0),
    (52.0, 29.0),
    (62.0, 21.0),
    (72.0, 14.0),
    (82.0, 8.0),
    (87.0, 5.0),
    (92.0, 3.0),
    (97.0, 2.0),
    (102.0, 1.0),
    (107.0, 0.0),
    (112.0, 0.0),
    (118.0, 0.0),
];

fn shade(distance: f32) -> f32 {
    SHADE
        .windows(2)
        .find(|pair| distance <= pair[1].0)
        .map_or(0.0, |pair| {
            let [(from, start), (to, end)] = [pair[0], pair[1]];
            start + (end - start) * (distance - from) / (to - from)
        })
}

impl SharedPainter<'_> {
    pub(super) fn paint_media_controls(
        &self,
        of: (&BoxNode, f32),
        entry: &Value,
        values: &Values,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (node, opacity) = of;
        let mut area = super::native_controls::snapped(frame(node));
        let unit = self.css_pixel(&node.id);
        let video = entry.get("tag").and_then(Value::as_str) == Some("video");
        let colors = match (video, self.dark(&node.id)) {
            (true, _) => &VIDEO,
            (false, true) => &DARK_AUDIO,
            (false, false) => &AUDIO,
        };
        let mut style = self.control_text_style(values);
        style.font.family = "Arial".to_owned();
        style.font.size = TIME_SIZE * f64::from(unit);
        style.font.weight = 400.0;
        style.font.italic = false;
        style.line_height = None;
        let setting = Setting::normal(window, self.context.web, style, f64::from(self.scale));
        if !video {
            let height = area.size.height.min(px(PANEL_HEIGHT * unit));
            area.origin.y = area.bottom() - height;
            area.size.height = height;
        }
        let (width, height) = (
            f32::from(area.size.width) / unit,
            f32::from(area.size.height) / unit,
        );
        let panel = if video {
            Panel::Video
        } else {
            Panel::Audio {
                menu: has_menu(entry),
            }
        };
        let places = places(panel, width, |text| setting.measure(text) as f32 / unit);
        let mut pen = Pen {
            window,
            opacity,
            unit,
        };
        let at = |(x, y): (f32, f32)| -> Point<Pixels> {
            point(area.origin.x + px(x * unit), area.origin.y + px(y * unit))
        };
        let part = |x: f32, y: f32, width: f32, height: f32| Bounds {
            origin: at((x, y)),
            size: size(px(width * unit), px(height * unit)),
        };
        if video {
            // A picture of the video keeps its place under the shade.
            if !super::context::is_image(entry) {
                pen.rectangle(area, px(0.0), colors.panel);
            }
            let rows = (118.0 * unit).min(f32::from(area.size.height)) as usize;
            for row in 0..rows {
                let dark = shade((row as f32 + 0.5) / unit) / 51.0;
                let mut line = area;
                line.origin.y = area.bottom() - px(row as f32 + 1.0);
                line.size.height = px(1.0);
                pen.rectangle(line, px(0.0), (dark * 255.0).round() as u32);
            }
        } else {
            pen.rectangle(area, area.size.height / 2.0, colors.panel);
        }
        let middle = if video { height - 48.0 } else { height / 2.0 };
        let track = if video { height - 24.0 } else { middle - 2.0 };
        let speaker = if text_attribute(entry, "muted").is_some() {
            icons::muted
        } else {
            icons::volume
        };
        let mut shapes: Vec<_> = places
            .play
            .map(|x| icons::play(x, middle))
            .into_iter()
            .collect();
        shapes.extend(places.volume.into_iter().flat_map(|x| speaker(x, middle)));
        shapes.extend(
            places
                .full_screen
                .into_iter()
                .flat_map(|x| icons::full_screen(x, middle)),
        );
        for shape in shapes {
            pen.fill(&[shape.into_iter().map(at).collect()], colors.icon);
        }
        let dots = places
            .more
            .into_iter()
            .flat_map(|x| [-5.0, 0.0, 5.0].map(|step| (x, step)));
        for (x, step) in dots {
            let side = 3.34;
            let dot = part(x - side / 2.0, middle + step - side / 2.0, side, side);
            pen.fill(&[rounded(dot, dot.size.width / 2.0)], colors.more);
        }
        if let Some((start, end)) = places.track {
            let line = part(start, track, end - start, 4.0);
            pen.fill(&[rounded(line, line.size.height / 2.0)], colors.track);
        }
        if let Some((text, x)) = places.time {
            let line = Line {
                text,
                x: f64::from(f32::from(at((x, 0.0)).x)),
                y: f64::from(f32::from(at((0.0, middle + BASELINE)).y)) - setting.baseline(),
                right_to_left: false,
                color: Some(colors.time),
                fade: None,
            };
            self.paint_control_line(of, &setting, &line, pen.window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_without_commands_has_no_menu() {
        let node = |list: &str| {
            serde_json::json!({ "tag": "audio", "props": {
                "controlslist": { "kind": "literal", "value": list } } })
        };
        assert!(has_menu(&serde_json::json!({ "tag": "audio" })));
        assert!(has_menu(&node("nodownload")));
        assert!(!has_menu(&node("NoPlaybackRate nodownload")));
    }

    #[test]
    fn a_video_is_shaded_at_its_bottom() {
        assert_eq!(shade(0.0), 51.0);
        assert_eq!(shade(52.0), 29.0);
        assert_eq!(shade(67.0), 17.5);
        assert_eq!(shade(130.0), 0.0);
    }
}
