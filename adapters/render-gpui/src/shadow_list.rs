//! Box shadow lists as the model serializes them: pixel lengths and hex colours, back to front.

use crate::{RenderIssue, hsla, issue, parse_color};
use gpui::{point, px};

/// Schema v1 serializes resolved shadows as pixel lengths and hex colors.
/// Keep valid siblings of unsupported layers, in back-to-front paint order.
pub(crate) fn parse_box_shadow(
    keyword: &str,
    scale: f32,
    opacity: f32,
) -> (Vec<gpui::BoxShadow>, Vec<RenderIssue>) {
    let mut shadows = Vec::new();
    let mut issues = Vec::new();
    if keyword.trim() != "none" {
        for layer in keyword.split(',').rev() {
            match shadow_layer(layer, scale, opacity) {
                Ok(shadow) => shadows.push(shadow),
                Err(reason) => issues.push(issue("boxShadow", layer.trim(), reason, true)),
            }
        }
    }
    (shadows, issues)
}

pub(crate) fn shadow_layer(
    layer: &str,
    scale: f32,
    opacity: f32,
) -> Result<gpui::BoxShadow, &'static str> {
    const INVALID: &str = "unsupported canonical box-shadow layer";
    let mut lengths = [0.; 4];
    let mut count = 0;
    let mut color = None;
    let mut inset = false;
    for part in layer.split_whitespace() {
        if part == "inset" && !inset && count == 0 && color.is_none() {
            inset = true;
            continue;
        }
        if let Some(ink) = parse_color(part) {
            if color.replace(ink).is_some() {
                return Err(INVALID);
            }
        } else {
            let value = if part == "0" {
                0.
            } else {
                part.strip_suffix("px")
                    .and_then(|s| s.parse::<f32>().ok())
                    .ok_or(INVALID)?
            } * scale;
            if !value.is_finite() {
                return Err(INVALID);
            }
            *lengths.get_mut(count).ok_or(INVALID)? = value;
            count += 1;
        }
    }
    if count < 2 || lengths[2] < 0. {
        return Err(INVALID);
    }
    Ok(gpui::BoxShadow {
        color: hsla(color.ok_or(INVALID)?).opacity(opacity),
        offset: point(px(lengths[0]), px(lengths[1])),
        blur_radius: px(lengths[2]),
        spread_radius: px(lengths[3]),
        inset,
    })
}
