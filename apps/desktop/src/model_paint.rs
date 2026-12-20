//! GPUI painting of [`CardPaint`]: every box, border and text fragment is painted at its
//! `dui-layout` viewport coordinate, uniformly scaled into the card frame. Nothing is laid
//! out again here, and no captured PNG is consulted.

use crate::model_card::{CardPaint, PaintOp, Radii, Rect};
use gpui_kit::{
    App, BorderStyle, Bounds, ContentMask, Corners, Edges, Font, FontFallbacks, FontStyle,
    FontWeight, Hsla, Pixels, SharedString, TextAlign, TextRun, Window, canvas, fill, outline,
    point, prelude::*, px, quad, size, transparent_black,
};
use std::sync::Arc;

#[cfg(target_os = "macos")]
const SANS: &str = ".SystemUIFont";
#[cfg(not(target_os = "macos"))]
const SANS: &str = "Arial";
#[cfg(target_os = "macos")]
const MONO: &str = "Menlo";
#[cfg(not(target_os = "macos"))]
const MONO: &str = "DejaVu Sans Mono";
const SERIF: &str = "Times New Roman";
/// Glyph fallbacks for scripts the first family may lack (Korean, CJK, emoji).
const FALLBACKS: &[&str] = &[
    "Helvetica",
    "Arial",
    "Apple SD Gothic Neo",
    "Hiragino Sans",
    "PingFang SC",
    "Noto Sans CJK KR",
    "Apple Color Emoji",
];

fn hsla(rgba: u32) -> Hsla {
    gpui_kit::rgba(rgba).into()
}

/// First family of a CSS `font-family` stack, with generic families mapped to the
/// platform faces GPUI can resolve.
fn first_family(stack: &str) -> String {
    let first = stack
        .split(',')
        .map(|name| name.trim().trim_matches(['"', '\'']))
        .find(|name| !name.is_empty())
        .unwrap_or("sans-serif");
    match first.to_ascii_lowercase().as_str() {
        "system-ui" | "-apple-system" | "blinkmacsystemfont" | "ui-sans-serif" | "sans-serif" => {
            SANS.to_owned()
        }
        "ui-monospace" | "monospace" => MONO.to_owned(),
        "serif" | "ui-serif" => SERIF.to_owned(),
        _ => first.to_owned(),
    }
}

fn font(stack: &str, weight: f32, italic: bool) -> Font {
    let family = first_family(stack);
    let mut fallbacks: Vec<String> = vec![SANS.to_owned()];
    fallbacks.extend(FALLBACKS.iter().map(|name| (*name).to_owned()));
    fallbacks.retain(|name| *name != family);
    Font {
        family: family.into(),
        features: Default::default(),
        fallbacks: Some(FontFallbacks::from_fonts(fallbacks)),
        weight: FontWeight(weight),
        style: if italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        },
    }
}

fn scaled(rect: Rect, origin: (f32, f32), scale: f32) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(origin.0 + rect.x * scale), px(origin.1 + rect.y * scale)),
        size: size(px(rect.width * scale), px(rect.height * scale)),
    }
}

fn corners(radii: Radii, scale: f32) -> Corners<Pixels> {
    Corners {
        top_left: px(radii[0] * scale),
        top_right: px(radii[1] * scale),
        bottom_right: px(radii[2] * scale),
        bottom_left: px(radii[3] * scale),
    }
}

/// Paint one card into `bounds`, scaling the model viewport to the bounds' width.
pub fn paint_card(paint: &CardPaint, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let scale = f32::from(bounds.size.width) / paint.viewport_width.max(1.0);
    let origin = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        window.paint_quad(fill(bounds, hsla(paint.canvas)));
        for op in &paint.ops {
            match op {
                PaintOp::Fill { rect, rgba, radii } => {
                    window.paint_quad(
                        fill(scaled(*rect, origin, scale), hsla(*rgba))
                            .corner_radii(corners(*radii, scale)),
                    );
                }
                PaintOp::Border {
                    rect,
                    widths,
                    rgba,
                    radii,
                    dashed,
                } => {
                    window.paint_quad(quad(
                        scaled(*rect, origin, scale),
                        corners(*radii, scale),
                        transparent_black(),
                        Edges {
                            top: px(widths[0] * scale),
                            right: px(widths[1] * scale),
                            bottom: px(widths[2] * scale),
                            left: px(widths[3] * scale),
                        },
                        hsla(*rgba),
                        if *dashed {
                            BorderStyle::Dashed
                        } else {
                            BorderStyle::Solid
                        },
                    ));
                }
                PaintOp::Text {
                    x,
                    baseline,
                    text,
                    font_family,
                    font_size,
                    font_weight,
                    italic,
                    rgba,
                    ..
                } => {
                    let size_px = font_size * scale;
                    // Sub-pixel glyphs are invisible; skipping them paints nothing invented.
                    if size_px < 1.0 || text.is_empty() {
                        continue;
                    }
                    let run = TextRun {
                        len: text.len(),
                        font: font(font_family, *font_weight, *italic),
                        color: hsla(*rgba),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let line = window.text_system().shape_line(
                        SharedString::from(text.clone()),
                        px(size_px),
                        &[run],
                        None,
                    );
                    // A line height of ascent + descent puts the glyph baseline at
                    // origin.y + ascent, so the fragment baseline is honoured exactly.
                    let ascent = line.ascent;
                    let descent = line.descent;
                    let text_origin = point(
                        px(origin.0 + x * scale),
                        px(origin.1 + baseline * scale) - ascent,
                    );
                    let _ = line.paint(
                        text_origin,
                        ascent + descent,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
                PaintOp::Placeholder { rect, reason } => {
                    let bounds = scaled(*rect, origin, scale);
                    let mut marker = outline(bounds, hsla(0xd97706ff), BorderStyle::Dashed);
                    marker.background = hsla(0xd9770622).into();
                    window.paint_quad(marker);
                    let size_px = 11.0 * scale;
                    if size_px >= 1.0 && !reason.is_empty() {
                        let run = TextRun {
                            len: reason.len(),
                            font: font("monospace", 400.0, false),
                            color: hsla(0x92400eff),
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        let line = window.text_system().shape_line(
                            SharedString::from(reason.clone()),
                            px(size_px),
                            &[run],
                            None,
                        );
                        let _ = line.paint(
                            point(bounds.origin.x + px(5.0 * scale), bounds.origin.y),
                            bounds.size.height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    }
                }
            }
        }
    });
}

/// A full-size GPUI element painting `paint` into its own bounds.
pub fn model_card_canvas(paint: Arc<CardPaint>) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, cx| paint_card(&paint, bounds, window, cx),
    )
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generic_families_map_to_platform_faces() {
        assert_eq!(first_family("system-ui, sans-serif"), SANS);
        assert_eq!(first_family("\"Inter\", sans-serif"), "Inter");
        assert_eq!(first_family("ui-monospace, Menlo"), MONO);
        assert_eq!(first_family(""), SANS);
    }
}
