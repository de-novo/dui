//! The state of one painting pass and what it knows about a box.

use super::{
    broken_image, caret,
    context::{SharedPaintContext, is_image},
    control_text,
    decorated_box::use_edges,
    group, media_controls,
    moved_groups::MovedGroups,
    native_controls,
    paint_tree::control_native_chrome,
    style_values::{Values, color_value, keyword},
    surface_light,
    text_runs::GlyphCoverage,
};
use crate::{
    RenderEnv,
    paint_order::{Effect, Styles},
};
use dui_layout::BoxNode;
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

/// The effect of each box, by its id, with the box it was worked out for: a box that was moved
/// by its transform is another one.
type Effects = BTreeMap<String, ((*const BoxNode, bool), Effect)>;

/// What a painter found out about the boxes of a tree, for the next painter of the same tree.
#[derive(Default)]
pub(super) struct Known {
    scaled: BTreeMap<String, Rc<Values>>,
    effects: Effects,
    raised: BTreeSet<String>,
    lamps: surface_light::Anchors,
    groups: group::Memo,
    moved: MovedGroups,
}

pub(super) struct SharedPainter<'a> {
    pub(super) scale: f32,
    pub(super) context: &'a SharedPaintContext,
    pub(super) env: &'a RenderEnv,
    pub(super) coverage: &'a GlyphCoverage,
    /// The painted root's id and the colour painted below it: the backdrop of the page
    /// group (see `group::paint_page`).
    pub(super) canvas: Option<(&'a str, u32)>,
    /// The styles of the boxes painted so far at another scale than 1.
    scaled: RefCell<BTreeMap<String, Rc<Values>>>,
    /// The inline boxes that are painted after the text around them.
    pub(super) raised: RefCell<BTreeSet<String>>,
    /// Where the elements are that lights are placed at.
    pub(super) lamps: surface_light::Anchors,
    /// What the CPU groups found out about the tree so far.
    pub(super) groups: group::Memo,
    /// Whether any element has a `zoom`, which most pages do without.
    zooms: std::cell::OnceCell<bool>,
    /// The effects of the boxes so far.
    pub(super) effects: RefCell<Effects>,
    /// The groups that a transform moved, at their place.
    pub(super) moved: RefCell<MovedGroups>,
}

pub(super) fn paints_own_style(node: &BoxNode) -> bool {
    node.kind != "text" && node.kind != "placeholder"
}

pub(super) fn hidden(values: &Values) -> bool {
    matches!(keyword(values, "visibility"), Some("hidden" | "collapse"))
}

impl<'a> SharedPainter<'a> {
    pub(super) fn new(
        context: &'a SharedPaintContext,
        env: &'a RenderEnv,
        coverage: &'a GlyphCoverage,
        scale: f32,
    ) -> Self {
        Self {
            scale,
            context,
            env,
            coverage,
            scaled: RefCell::default(),
            raised: RefCell::default(),
            lamps: RefCell::default(),
            canvas: None,
            groups: group::Memo::default(),
            zooms: std::cell::OnceCell::new(),
            effects: RefCell::default(),
            moved: RefCell::default(),
        }
    }

    /// Starts with what the painter before found out about the same tree at the same scale.
    pub(super) fn with_known(self, known: Known) -> Self {
        Self {
            scaled: known.scaled.into(),
            effects: known.effects.into(),
            raised: known.raised.into(),
            lamps: known.lamps,
            groups: known.groups,
            moved: known.moved.into(),
            ..self
        }
    }

    pub(super) fn into_known(self) -> Known {
        Known {
            scaled: self.scaled.into_inner(),
            effects: self.effects.into_inner(),
            raised: self.raised.into_inner(),
            lamps: self.lamps,
            groups: self.groups,
            moved: self.moved.into_inner(),
        }
    }

    pub(super) fn zooms(&self) -> bool {
        let styles = &self.context.styles;
        *self
            .zooms
            .get_or_init(|| styles.values().any(|own| own.contains_key("zoom")))
    }

    /// Records the root painted over the canvas colour `background`.
    pub(super) fn with_canvas(mut self, root: &'a str, background: u32) -> Self {
        self.canvas = Some((root, background));
        self
    }

    pub(super) fn is_image(&self, node: &BoxNode) -> bool {
        // The layout made an image without a picture into its words.
        self.context.nodes.get(&node.id).is_some_and(is_image)
            && (node.tag.as_deref() != Some("span") || self.tag(node) == "span")
    }

    pub(super) fn tag(&self, node: &BoxNode) -> &'a str {
        self.context
            .nodes
            .get(&node.id)
            .and_then(|entry| entry.get("tag"))
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    /// The values of a box at the scale it is painted at.
    pub(super) fn values(&self, node: &BoxNode) -> Rc<Values> {
        if let Some(values) = self.scaled.borrow().get(&node.id) {
            return values.clone();
        }
        let mut values = self
            .context
            .styles
            .get(&node.id)
            .cloned()
            .unwrap_or_default();
        let unit = self.css_pixel(&node.id);
        if unit != 1.0 {
            for (name, value) in &mut values {
                if !value.scale_pixels(unit) {
                    crate::fill_layers::scale_value(name, value, unit, self.env);
                }
            }
        }
        if paints_own_style(node) {
            use_edges(&mut values, node);
        }
        // A line without a color has the one of the text. Three-dimensional lines of other
        // boxes are gray then, those of a table are not (measured in Chrome).
        if matches!(node.tag.as_deref(), Some("table" | "td" | "th"))
            && !values.contains_key("borderColor")
        {
            let color = color_value(&values, "color").unwrap_or(0x000000ff);
            values.insert("borderColor".to_owned(), crate::RValue::Color(color));
        }
        let values = Rc::new(values);
        self.scaled
            .borrow_mut()
            .insert(node.id.clone(), values.clone());
        values
    }

    pub(super) fn native(&self, node: &BoxNode, values: &Values) -> Option<&'a Value> {
        self.context
            .nodes
            .get(&node.id)
            .filter(|entry| control_native_chrome(entry, values))
    }

    pub(super) fn has_content(&self, node: &'a BoxNode) -> bool {
        if self
            .style(node)
            .is_some_and(|values| keyword(values, "contentVisibility") == Some("hidden"))
        {
            return false;
        }
        let entry = self.context.nodes.get(&node.id);
        if entry.is_some_and(media_controls::has_panel) || broken_image::shows(self, node) {
            return true;
        }
        // An image is shown instead of the text and children.
        if self.is_image(node) {
            return false;
        }
        !node.text_lines.is_empty()
            || !node.inline_ellipses.is_empty()
            || !node.formula_lines.is_empty()
            || self.context.embedded.contains_key(&node.id)
            || node
                .children
                .iter()
                .any(|child| !child.inline_fragments.is_empty())
            || self.context.nodes.get(&node.id).is_some_and(|entry| {
                control_text::shown(entry).is_some()
                    || native_controls::has_parts(entry)
                    || caret::shows(entry)
            })
    }
}
