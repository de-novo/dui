//! Owns typing backgrounds: fill layers, their clip, and the dot-grid pattern.

use super::Declared;
use crate::style::{P, V, color, fill, uniform_gap};
use dui_core::source_model as m;

pub(super) fn shorthand_layers(raw: &str) -> Option<V> {
    fill::parse_shorthand(raw).map(|layers| V::FillLayers { layers })
}

/// The layers of a longhand whose siblings were joined into `context` while reading the rule.
pub(super) fn context_layers(context: &str) -> Option<V> {
    fill::parse_context(context).map(|layers| V::FillLayers { layers })
}

/// The clip of a `background` shorthand when every layer has the same one.
pub(super) fn shorthand_clip(raw: &str) -> Option<V> {
    let layers = fill::parse_shorthand(raw)?;
    let clip = if layers.is_empty() {
        let explicit_box = ["border-box", "padding-box", "content-box", "text"]
            .iter()
            .any(|name| raw.split_ascii_whitespace().any(|word| word == *name));
        if explicit_box {
            return None;
        }
        m::FillBox::BorderBox
    } else {
        let mut clips = layers
            .iter()
            .map(|layer| layer.clip.unwrap_or(m::FillBox::BorderBox));
        let first = clips.next()?;
        if clips.any(|clip| clip != first) {
            return None;
        }
        first
    };
    let keyword = match clip {
        m::FillBox::BorderBox => "border-box",
        m::FillBox::PaddingBox => "padding-box",
        m::FillBox::ContentBox => "content-box",
        // Only mask layers leave a layer unclipped.
        m::FillBox::NoClip => return None,
    };
    Some(V::Keyword {
        value: keyword.into(),
    })
}

/// The color or radius of `radial-gradient(<ink> <radius>, transparent <radius>)`.
pub(super) fn dot(declared: &Declared<'_>) -> Option<V> {
    let (first, last) = declared
        .raw
        .strip_prefix("radial-gradient(")?
        .strip_suffix(')')?
        .split_once(',')?;
    let (ink, radius) = first.trim().rsplit_once(' ')?;
    if last.trim().strip_prefix("transparent ")? != radius {
        return None;
    }
    let ink = color(declared.word(ink)?)?;
    let radius = uniform_gap(radius)?;
    Some(if declared.property == P::DotColor {
        ink
    } else {
        radius
    })
}

pub(super) fn tile_size(declared: &Declared<'_>) -> Option<V> {
    let mut tokens = declared.raw.split_ascii_whitespace();
    let width = uniform_gap(tokens.next()?)?;
    let height = uniform_gap(tokens.next()?)?;
    if tokens.next().is_some() {
        return None;
    }
    Some(if declared.property == P::TileWidth {
        width
    } else {
        height
    })
}
