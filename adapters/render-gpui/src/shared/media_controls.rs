//! The panel of `<audio controls>` and `<video controls>` before anything is played.
//!
//! No specification gives this look (HTML §4.8.11.10 leaves it to the user agent). The places
//! and colors are measured from enlarged pictures of Chrome. The panel follows the width of
//! the element: the time and then the volume give way when there is no room for them.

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

/// The colors of a panel.
struct Colors {
    icon: u32,
    more: u32,
    time: u32,
    track: u32,
}

const AUDIO: Colors = Colors {
    icon: 0xa8a9aaff,
    more: 0x000000ff,
    time: 0x212121ff,
    track: 0xc0c1c2ff,
};
const VIDEO: Colors = Colors {
    icon: 0x5a5a5aff,
    more: 0x5a5a5aff,
    time: 0xffffffff,
    track: 0x505050ff,
};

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

/// Where the parts of a panel stand, from the left of the element.
#[derive(Debug, PartialEq)]
struct Places {
    play: f32,
    time: Option<(&'static str, f32)>,
    /// The ends of the track.
    track: (f32, f32),
    volume: Option<f32>,
    full_screen: Option<f32>,
    more: f32,
}

fn places(video: bool, width: f32, measure: impl Fn(&str) -> f32) -> Places {
    if video {
        let volume = width - 127.5;
        let time = Some(("0:00", 48.0)).filter(|(text, x)| x + measure(text) <= volume);
        return Places {
            play: 20.7,
            time,
            track: (16.0, width - 16.0),
            volume: Some(volume),
            full_screen: Some(width - 78.0),
            more: width - 24.0,
        };
    }
    let more = width - 26.0;
    let play = 22.75;
    for text in ["0:00 / 0:00", "0:00"] {
        let track = (47.0 + measure(text) + 16.0, width - 90.0);
        if track.1 - track.0 >= 4.0 {
            return Places {
                play,
                time: Some((text, 47.0)),
                track,
                volume: Some(width - 65.5),
                full_screen: None,
                more,
            };
        }
    }
    Places {
        play,
        time: None,
        track: (58.0, width - 58.0),
        volume: None,
        full_screen: None,
        more,
    }
}

/// Points of an arc from `from` to `to` degrees, clockwise from the right.
fn arc(center: (f32, f32), radius: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    (0..=16)
        .map(|step| {
            let angle = (from + (to - from) * step as f32 / 16.0).to_radians();
            (
                center.0 + radius * angle.cos(),
                center.1 + radius * angle.sin(),
            )
        })
        .collect()
}

/// The part of a ring right of `left`.
fn wave(center: (f32, f32), radii: (f32, f32), left: f32) -> Vec<(f32, f32)> {
    let end = |radius: f32| {
        ((left - center.0) / radius)
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
    };
    let (inner, outer) = radii;
    let mut shape = arc(center, outer, -end(outer), end(outer));
    if inner > left - center.0 {
        shape.extend(arc(center, inner, end(inner), -end(inner)));
    }
    shape
}

fn volume(x: f32, y: f32) -> [Vec<(f32, f32)>; 3] {
    let speaker = [
        (0.0, -2.5),
        (3.0, -2.5),
        (7.5, -7.0),
        (7.5, 7.0),
        (3.0, 2.5),
        (0.0, 2.5),
    ];
    let speaker = speaker.map(|(dx, dy)| (x + dx, y + dy)).to_vec();
    let center = (x + 7.7, y);
    [
        speaker,
        wave(center, (0.0, 3.5), x + 9.25),
        wave(center, (5.25, 7.25), x + 9.25),
    ]
}

fn full_screen(x: f32, y: f32) -> [Vec<(f32, f32)>; 4] {
    let corner = [
        (0.0, 0.0),
        (4.2, 0.0),
        (4.2, 1.7),
        (1.7, 1.7),
        (1.7, 4.2),
        (0.0, 4.2),
    ];
    let side = 11.8;
    [(false, false), (true, false), (false, true), (true, true)].map(|(right, low)| {
        let place = |at: f32, far: bool| if far { side - at } else { at };
        corner
            .map(|(dx, dy)| (x + place(dx, right), y - side / 2.0 + place(dy, low)))
            .to_vec()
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
        let area = super::native_controls::snapped(frame(node));
        let unit = self.css_pixel(&node.id);
        let video = entry.get("tag").and_then(Value::as_str) == Some("video");
        let colors = if video { &VIDEO } else { &AUDIO };
        let mut style = self.control_text_style(values);
        style.font.family = "Arial".to_owned();
        style.font.size = TIME_SIZE * f64::from(unit);
        style.font.weight = 400.0;
        style.font.italic = false;
        style.line_height = None;
        let setting = Setting::normal(window, self.context.web, style);
        let (width, height) = (
            f32::from(area.size.width) / unit,
            f32::from(area.size.height) / unit,
        );
        let places = places(video, width, |text| setting.measure(text) as f32 / unit);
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
                pen.rectangle(area, px(0.0), 0x333333ff);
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
            pen.rectangle(area, area.size.height / 2.0, 0xf1f3f4ff);
        }
        let middle = if video { height - 48.0 } else { height / 2.0 };
        let track = if video { height - 24.0 } else { middle - 2.0 };
        let play = [(0.0, -5.8), (9.1, 0.0), (0.0, 5.8)];
        let mut icons = vec![play.map(|(x, y)| (places.play + x, middle + y)).to_vec()];
        icons.extend(places.volume.into_iter().flat_map(|x| volume(x, middle)));
        icons.extend(
            places
                .full_screen
                .into_iter()
                .flat_map(|x| full_screen(x, middle)),
        );
        for icon in icons {
            pen.fill(&[icon.into_iter().map(at).collect()], colors.icon);
        }
        for step in [-5.0, 0.0, 5.0] {
            let side = 3.34;
            let dot = part(
                places.more - side / 2.0,
                middle + step - side / 2.0,
                side,
                side,
            );
            pen.fill(&[rounded(dot, dot.size.width / 2.0)], colors.more);
        }
        let (start, end) = places.track;
        if end > start {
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
            };
            self.paint_control_line(of, &setting, &line, pen.window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_and_the_volume_give_way_to_the_track() {
        // Pictures of Chrome with `<audio controls>` 300, 250, 200 and 120 pixels wide.
        let measure = |text: &str| if text.len() > 4 { 66.2 } else { 27.2 };
        let audio = |width| places(false, width, measure);
        assert_eq!(audio(300.0).time, Some(("0:00 / 0:00", 47.0)));
        assert_eq!(audio(300.0).track.1, 210.0);
        assert_eq!(audio(250.0).time, Some(("0:00 / 0:00", 47.0)));
        assert_eq!(audio(200.0).time, Some(("0:00", 47.0)));
        assert_eq!(audio(200.0).volume, Some(134.5));
        assert_eq!((audio(120.0).time, audio(120.0).volume), (None, None));
        assert_eq!(audio(120.0).track, (58.0, 62.0));
        let video = |width| places(true, width, measure);
        assert_eq!(video(300.0).time, Some(("0:00", 48.0)));
        assert_eq!(video(200.0).time, None);
    }

    #[test]
    fn a_video_is_shaded_at_its_bottom() {
        assert_eq!(shade(0.0), 51.0);
        assert_eq!(shade(52.0), 29.0);
        assert_eq!(shade(67.0), 17.5);
        assert_eq!(shade(130.0), 0.0);
    }
}
