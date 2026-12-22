//! Model colours: hex text to RGBA, and RGBA to GPUI colours through the active colour filter.

use crate::color_filter;
use gpui::{Hsla, rgba};

pub(crate) fn parse_color(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    match hex.len() {
        6 => u32::from_str_radix(hex, 16)
            .ok()
            .map(|rgb| (rgb << 8) | 0xff),
        8 => u32::from_str_radix(hex, 16).ok(),
        _ => None,
    }
}

pub(crate) fn hsla(color: u32) -> Hsla {
    // Inside a filtered subtree every colour goes through the filter; see `color_filter`.
    rgba(color_filter::apply_u32(color)).into()
}

pub(crate) fn parse_fill_color(text: &str) -> Option<(u8, u8, u8, u8)> {
    let color = parse_color(text)?;
    Some((
        ((color >> 24) & 0xff) as u8,
        ((color >> 16) & 0xff) as u8,
        ((color >> 8) & 0xff) as u8,
        (color & 0xff) as u8,
    ))
}
