//! Which page face draws a character, and the face as it is drawn (CSS Fonts 4 §5).
//!
//! The faces of the family that match the text's width, slope and weight form one segmented
//! face; a character takes the last of them whose `unicode-range` holds it and whose font has
//! a glyph for it. When none has, the next family of the list is asked. A family none of whose
//! faces loaded is looked up among the installed fonts by its name, as Chrome does.
//!
//! The face is drawn with its variation axes set from the text's weight, width and size and
//! the `font-variation-settings` of the rule and of the text (§7.2), with the rule's metric
//! descriptors, and with synthetic bold or italic where the face has neither (§5.3). These
//! numbers measured in Chrome 161 decide synthesis:
//!
//! - a face without a `font-weight` descriptor counts as 400, but a variable face without one
//!   takes the text's weight on its weight axis;
//! - bold is faked when the text asks for 600 or more, the face counts as less than 600, and
//!   the font itself is not bold;
//! - italic is faked when the text asks for it and the font itself is not italic, unless the
//!   rule says `italic` or an `oblique` range that reaches 14 degrees (Chrome 159);
//! - neither changes an advance.

use super::aliases;
use super::hidden;
use super::palettes;
use super::registry::{self, FaceFile, PageFace};
use crate::font_files::{FaceChanges, Palette, Shape};
use dui_layout::{
    TextFont,
    font_matching::{FaceStyle, Wanted, matched},
};
use gpui::TextSystem;
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

/// What a piece of text asks of its fonts, read once per piece.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Request {
    pub wanted: Wanted,
    pub size: f64,
    /// `font-optical-sizing` and `font-variation-settings` of the text, as (tag, value).
    pub optical_size: Option<f32>,
    pub explicit_axes: Vec<([u8; 4], f32)>,
    pub synthesis: dui_layout::FontSynthesis,
    pub palette: Option<String>,
    /// Whether the letters keep the spacing that the system font brings for its size.
    pub tracked: bool,
    key: String,
}

impl Request {
    pub fn of(font: &TextFont) -> Self {
        let axis = |origin| {
            font.variation_axes
                .iter()
                .filter(move |axis| axis.origin == origin)
                .filter_map(|axis| Some((axis.tag.as_bytes().try_into().ok()?, axis.value as f32)))
        };
        use dui_core::source_model::FontVariationAxisOrigin as Origin;
        let wanted = Wanted::of(font);
        let optical_size = axis(Origin::OpticalSizing)
            .find(|(tag, _)| tag == b"opsz")
            .map(|(_, value)| value);
        let explicit_axes: Vec<_> = axis(Origin::Explicit).collect();
        let tracked = !super::system_font::untracked(font);
        let key = format!(
            "{wanted:?}/{}/{optical_size:?}/{explicit_axes:?}/{tracked}/{:?}/{:?}",
            font.size, font.synthesis, font.palette
        );
        Self {
            wanted,
            size: font.size,
            optical_size,
            explicit_axes,
            synthesis: font.synthesis,
            palette: font.palette.clone(),
            tracked,
            key,
        }
    }

    /// What a piece of text asks of the system font, when that is more than Core Text gives it
    /// on its own and the file of the font is at hand.
    pub fn of_system_font(font: &TextFont, web: bool) -> Option<Self> {
        if super::system_font::varied(font, web).is_none() && !super::system_font::untracked(font) {
            return None;
        }
        let page = hidden::page(super::system_font::NAME)?;
        if !page.unprepared.borrow().is_empty() {
            return None;
        }
        if web {
            return Some(Self::of(font));
        }
        Some(Self::of(&TextFont {
            weight: super::system_font::app_weight(font.weight),
            ..font.clone()
        }))
    }
}

/// How a character of a page family is drawn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Choice {
    /// By a prepared page face: its GPUI family and its `font-feature-settings`.
    Face {
        family: String,
        features: Vec<(String, u32)>,
    },
    /// By no face of the family: the next family is asked.
    Absent,
    /// By the installed font of this name, if it has the glyph: no face of the family loaded.
    Installed(String),
}

thread_local! {
    static CHOICES: RefCell<BTreeMap<(String, String, char), Choice>> = const { RefCell::new(BTreeMap::new()) };
}

/// The painter keeps these characters with the previous run, without
/// asking for a separate face for the mark.
pub(crate) fn joins_neighboring_glyphs(character: char) -> bool {
    matches!(
        character,
        '\u{0300}'..='\u{036f}'
            | '\u{1ab0}'..='\u{1aff}'
            | '\u{1dc0}'..='\u{1dff}'
            | '\u{20d0}'..='\u{20ff}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{200c}'
            | '\u{200d}'
    )
}

/// A prepared page face already has the requested palette in its CPAL table.
/// An installed fallback or a missing shaping decision is not proof. Only
/// consult the first family, since a later family may have lost to another.
pub(crate) fn prepared_for_text(alias: &str, font: &TextFont, text: &str) -> bool {
    if !is_alias(alias) || text.is_empty() {
        return false;
    }
    let request = Request::of(font);
    let mut key = (alias.to_owned(), request.key, ' ');
    CHOICES.with(|choices| {
        let choices = choices.borrow();
        let mut previous = None;
        text.chars().all(|ch| {
            key.2 = ch;
            let Some(Choice::Face { family, .. }) = choices.get(&key) else {
                return false;
            };
            // A choice cached for a standalone mark in a different face
            // says nothing about the run that actually paints this cluster.
            if joins_neighboring_glyphs(ch) && previous.is_some_and(|face| face != family) {
                return false;
            }
            previous = Some(family);
            true
        })
    })
}

/// Forget every choice, for faces that changed.
pub(crate) fn forget() {
    CHOICES.with(|choices| choices.borrow_mut().clear());
}

/// Whether `name` is a page family's alias.
pub(crate) fn is_alias(name: &str) -> bool {
    aliases::parse(name).is_some()
}

/// Whether `name` is an installed family that only its file gives.
pub(crate) fn is_hidden(name: &str) -> bool {
    hidden::page(name).is_some()
}

/// How `character` of text in the page family `alias`, or in a hidden one, is drawn.
pub(crate) fn choose(
    system: &TextSystem,
    alias: &str,
    request: &Request,
    character: char,
) -> Choice {
    let key = (alias.to_owned(), request.key.clone(), character);
    if let Some(known) = CHOICES.with(|choices| choices.borrow().get(&key).cloned()) {
        return known;
    }
    let choice = fresh_choice(system, alias, request, character);
    CHOICES.with(|choices| choices.borrow_mut().insert(key, choice.clone()));
    choice
}

fn fresh_choice(system: &TextSystem, alias: &str, request: &Request, character: char) -> Choice {
    let Some((page, family)) = aliases::parse(alias)
        .and_then(|(key, index)| Some((registry::find(key)?, index)))
        .or_else(|| Some((hidden::page(alias)?, 0)))
    else {
        return Choice::Absent;
    };
    let Some(family) = page.families.get(family) else {
        return Choice::Absent;
    };
    if family.failed() {
        return Choice::Installed(family.name.clone());
    }
    let ranges: Vec<_> = family
        .faces
        .iter()
        .map(|face| &face.planned.ranges)
        .collect();
    let chosen = matched(&ranges, request.wanted)
        .into_iter()
        .rev()
        .map(|at| &family.faces[at])
        .find_map(|face| {
            let file = face.file.as_ref().ok()?;
            (face.planned.ranges.covers(character) && file.has(character)).then_some((face, file))
        });
    let Some((face, file)) = chosen else {
        return Choice::Absent;
    };
    let palette = palettes::palette(&page.palettes, request.palette.as_deref(), &family.name);
    match registry::prepared(system, file, &changes(face, file, request, palette)) {
        Ok(family) => {
            if let Some(limit) = file.limit {
                let limited = (face.planned.family.clone(), limit);
                page.limited.borrow_mut().insert(limited);
            }
            Choice::Face {
                family,
                features: face.planned.features.clone(),
            }
        }
        // The text falls back as if the face had not loaded, and the report names it.
        Err(reason) => {
            let failure = (face.planned.family.clone(), reason);
            page.unprepared.borrow_mut().insert(failure);
            if family.name == super::system_font::NAME {
                return Choice::Installed(family.name.clone());
            }
            Choice::Absent
        }
    }
}

/// What the face changes for this text: axes, metrics and synthetic styles.
pub(crate) fn changes(
    face: &PageFace,
    file: &Rc<FaceFile>,
    request: &Request,
    palette: Palette,
) -> FaceChanges {
    let planned = &face.planned;
    let wanted = request.wanted;
    let clamp = |value: f64, (low, high): (f64, f64)| value.clamp(low, high);
    let weight = if planned.weight_declared {
        clamp(wanted.weight, planned.ranges.weight)
    } else if file.axis(b"wght").is_some() {
        wanted.weight
    } else {
        400.0
    };
    let mut axes: Vec<([u8; 4], f32)> = Vec::new();
    let mut set = |tag: [u8; 4], value: f32| {
        if let Some(axis) = file.axis(&tag) {
            axes.retain(|(other, _)| *other != tag);
            axes.push((tag, value.clamp(axis.min, axis.max)));
        }
    };
    set(*b"wght", weight as f32);
    set(
        *b"wdth",
        clamp(wanted.stretch, planned.ranges.stretch) as f32,
    );
    set(
        *b"opsz",
        request.optical_size.unwrap_or(request.size as f32),
    );
    for (tag, value) in planned.variations.iter().chain(&request.explicit_axes) {
        set(*tag, *value);
    }
    let instanced_weight = axes
        .iter()
        .find(|(tag, _)| tag == b"wght")
        .map(|(_, value)| *value);
    let font_bold = instanced_weight.map_or(file.bold, |value| value >= 600.0);
    let size = request.size * planned.metrics.size_adjust.unwrap_or(1.0);
    let synthesis = request.synthesis;
    let slanted = file.italic
        || matches!(planned.ranges.style, FaceStyle::Italic)
        || matches!(planned.ranges.style, FaceStyle::Oblique(_, high) if high >= 14.0);
    let shape = Shape {
        slant: if synthesis.style && wanted.italic && !slanted {
            SYNTHETIC_SLANT
        } else {
            0.0
        },
        outset: if synthesis.weight && wanted.weight >= 600.0 && weight < 600.0 && !font_bold {
            (file.units_per_em * synthetic_bold_outset(size)) as f32
        } else {
            0.0
        },
    };
    FaceChanges {
        metrics: planned.metrics,
        axes: if file.axes.is_empty() {
            Vec::new()
        } else {
            axes
        },
        palette,
        shape,
        // Core Text spaces the installed system font for its size.
        tracked_at: (request.tracked && planned.family == super::system_font::NAME)
            .then_some(request.size),
    }
}

/// The slant of synthetic italic: a quarter of the height (Chrome draws with a skew of 1/4).
const SYNTHETIC_SLANT: f32 = 0.25;

/// How far synthetic bold moves each edge out, as a part of the em at text size `size`.
/// Chrome strokes the outline with a width of 1/24 of the size up to 9px and 1/32 from 36px,
/// in proportion between, and keeps half of the stroke outside.
fn synthetic_bold_outset(size: f64) -> f64 {
    let (small, large) = (1.0 / 24.0, 1.0 / 32.0);
    let part = ((size - 9.0) / (36.0 - 9.0)).clamp(0.0, 1.0);
    (small + (large - small) * part) / 2.0
}

#[cfg(test)]
mod tests;
