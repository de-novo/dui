//! What the painter knows about a component besides its boxes.

use super::{drawing, first_line, images::Images, inline_drawing::InlineSvgDrawings};
use crate::decoration::DecoratingBox;
use dui_core::source_model::{self as sm};
use dui_layout::{BoxNode, LengthUnitsById, drawing_text::DrawingTextLayouts};
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

#[derive(Clone, Default)]
pub struct SharedPaintContext {
    pub(crate) archive_only: bool,
    pub(super) images: Rc<RefCell<Images>>,
    /// Inline SVG drawings by node id. They are this model's own, so they stay out of
    /// the image store that cards of one folder share.
    pub(super) inline_svg: Rc<RefCell<InlineSvgDrawings>>,
    /// Drawings from recorded commands by node id, likewise this model's own.
    pub(super) own_drawings: Rc<RefCell<Images>>,
    // Inline fragment owners can be absent from the layout box hierarchy.
    pub(crate) scroll_x: RefCell<BTreeMap<String, f64>>,
    pub(super) clips: BTreeMap<String, Vec<sm::ClipShapeClip>>,
    pub(super) opacities: BTreeMap<String, f32>,
    pub(crate) styles: super::style_table::StyleTable,
    /// The element that holds each element and text node.
    pub(super) parents: BTreeMap<String, String>,
    /// The boxes whose decoration lines cross each text node, outermost first.
    pub(super) decorations: BTreeMap<String, Vec<Rc<DecoratingBox>>>,
    /// The model comes from web sources: see [`text_font::is_web`].
    pub(super) web: bool,
    pub(crate) nodes: super::node_table::NodeTable,
    pub(super) drawings: super::drawing_copies::DrawingCopies,
    pub(super) units: Rc<LengthUnitsById>,
    /// The text boxes of each element's drawing, as layout broke them into lines.
    pub(crate) drawing_text: Rc<DrawingTextLayouts>,
    pub(crate) marker_color_overrides: BTreeMap<String, u32>,
    pub(crate) unresolved_marker_colors: BTreeSet<String>,
    /// The `::first-line` colour of each element that has one (CSS Pseudo-Elements 4 §2.2),
    /// and of the box that holds its first line once the layout is known
    /// ([`first_line::locate`]).
    pub(super) first_line_colors: BTreeMap<String, first_line::FirstLine>,
    /// Elements that declare their own colour, which a first-line colour does not reach.
    pub(super) declared_colors: BTreeSet<String>,
    /// The elements around each text node whose text clip or colour filter applies to
    /// its glyphs, outermost first.
    pub(super) inline_effects: BTreeMap<String, Vec<String>>,
    // The chain while the styles are collected.
    pub(super) effect_chain: Vec<String>,
    /// A hash of each node's style, opacity and image, made once for the cache keys of
    /// the CPU groups (see `group::describe`).
    pub(super) style_keys: Rc<RefCell<BTreeMap<String, u64>>>,
    /// The highlights of the selected text and their `::selection` styles.
    pub(super) selection: super::text_selection::Selection,
    /// The styles of the placeholders ([`super::placeholder`]).
    pub(super) placeholders: BTreeMap<String, super::style_values::Values>,
    /// The laid-out documents inside the frames.
    pub(crate) embedded: super::embedded_document::EmbeddedCards,
}

impl SharedPaintContext {
    /// Measurement only: what each part holds.
    pub fn weigh(mut self) {
        let mut before = crate::memory::held();
        self.images = Default::default();
        weighed("images", &mut before);
        self.inline_svg = Default::default();
        weighed("inline_svg", &mut before);
        self.own_drawings = Default::default();
        weighed("own_drawings", &mut before);
        self.scroll_x = Default::default();
        weighed("scroll_x", &mut before);
        self.clips = Default::default();
        weighed("clips", &mut before);
        self.opacities = Default::default();
        weighed("opacities", &mut before);
        self.styles = Default::default();
        weighed("styles", &mut before);
        self.parents = Default::default();
        weighed("parents", &mut before);
        self.decorations = Default::default();
        weighed("decorations", &mut before);
        self.nodes = Default::default();
        weighed("nodes", &mut before);
        self.drawings = Default::default();
        weighed("drawings", &mut before);
        self.units = Default::default();
        weighed("units", &mut before);
        self.drawing_text = Default::default();
        weighed("drawing_text", &mut before);
        self.marker_color_overrides = Default::default();
        weighed("marker_color_overrides", &mut before);
        self.unresolved_marker_colors = Default::default();
        weighed("unresolved_marker_colors", &mut before);
        self.first_line_colors = Default::default();
        weighed("first_line_colors", &mut before);
        self.declared_colors = Default::default();
        weighed("declared_colors", &mut before);
        self.inline_effects = Default::default();
        weighed("inline_effects", &mut before);
        self.style_keys = Default::default();
        weighed("style_keys", &mut before);
        self.selection = Default::default();
        weighed("selection", &mut before);
        self.placeholders = Default::default();
        weighed("placeholders", &mut before);
        self.embedded = Default::default();
        weighed("embedded", &mut before);
    }
}

/// Measurement only: says what went since `before`.
pub fn weighed(name: &str, before: &mut usize) {
    let now = crate::memory::held();
    if *before > now + 10_000 {
        eprintln!("WEIGHT {name}: {} KB", (*before - now) / 1024);
    }
    *before = now;
}

/// The `::first-line` colour of a fragment on the first line of `node`, unless an element
/// between the fragment's owner and `node` declares its own colour.
pub(super) fn first_line_color(
    context: &SharedPaintContext,
    node: &BoxNode,
    fragment: &dui_layout::TextLineFragment,
    owner: &str,
) -> Option<u32> {
    if fragment.line != 0 {
        return None;
    }
    let entry = context.first_line_colors.get(&node.id)?;
    let mut id = owner;
    for _ in 0..256 {
        // The box with the line, or its host when the line is in an anonymous block.
        if id == node.id || id == entry.host {
            return Some(entry.color);
        }
        if context.declared_colors.contains(id) {
            return None;
        }
        id = context.parents.get(id)?;
    }
    None
}

/// Whether the node shows an image instead of its children: an image element, or a node of
/// another platform with the role of an image and a source.
pub(super) fn is_image(node: &Value) -> bool {
    if node.get("symbol").is_some() {
        return true;
    }
    // A drawing around its element's content leaves the content to the page.
    match drawing::mode(node) {
        Some(drawing::Mode::Alone | drawing::Mode::Holds) => return true,
        Some(drawing::Mode::Around) => return false,
        None => {}
    }
    match node.get("tag").and_then(Value::as_str) {
        Some("svg" | "img") => true,
        Some("video") => crate::string_prop(node, "poster").is_some_and(|url| !url.is_empty()),
        Some("input") => {
            crate::string_prop(node, "type").is_some_and(|kind| kind.eq_ignore_ascii_case("image"))
        }
        Some(_) | None => {
            node.get("role").and_then(Value::as_str) == Some("image")
                && (crate::string_prop(node, "assetSrc").is_some()
                    || crate::string_prop(node, "src").is_some())
        }
    }
}
