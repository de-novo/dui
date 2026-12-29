//! Relative lengths outside the box geometry: radii, outlines, shadows, tiles, strokes and
//! text decorations. A painter asks for the units of an element and turns any of these
//! lengths into pixels with them; layout stays the only place that measures fonts and
//! query containers.

use super::{
    container_units::length_evidence::value_has_container_query,
    document_scope::document_scope,
    element_style::compute_element_style,
    output::{LayoutFacts, LayoutInput},
    text_style::{font_environment, specified_font_size_of},
    zoom::apply_element_zoom,
};
use crate::{
    measure::TextMeasurer,
    style::{
        ComputedStyle, LayoutEnvironment, QueryContainerAxis, QueryContainers, RootFontUnits,
        length_expression_px, value_length_px,
    },
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// The pixel lengths of the relative units of one element.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LengthUnits {
    env: LayoutEnvironment,
    font_size: f64,
}

/// The units of every element of a component, by model node id. Elements without a box, such
/// as `display: contents` and the shapes inside an `svg`, are in it too.
pub type LengthUnitsById = BTreeMap<String, LengthUnits>;

impl LengthUnits {
    /// The computed length in CSS pixels, before zoom. `None` for a percentage, which needs
    /// a base, and for a unit whose font metric or query container is unknown.
    pub fn px(&self, length: &sm::Length) -> Option<f64> {
        if length.unit == sm::LengthUnit::Percent {
            return None;
        }
        self.value_px(
            &sm::StyleValue::Length {
                value: length.value,
                unit: length.unit,
            },
            None,
        )
    }

    /// [`Self::px`] for a whole value: a length, `clamp()` or a calculation, also behind a
    /// token. Percentages count from `percent_base`; without one they are `None`.
    pub fn value_px(&self, value: &sm::StyleValue, percent_base: Option<f64>) -> Option<f64> {
        let env = self.env.without_zoom();
        let base = percent_base.unwrap_or(f64::NAN);
        match value {
            sm::StyleValue::Token { resolved, .. } => {
                self.value_px(resolved.as_deref()?, percent_base)
            }
            sm::StyleValue::LengthExpression { expression } => {
                length_expression_px(expression, env, self.font_size, percent_base, None)
            }
            sm::StyleValue::Length { .. } => value_length_px(value, env, self.font_size, base),
            sm::StyleValue::Clamp {
                min,
                preferred,
                max,
            } => {
                let px = |length: &sm::Length| {
                    value_length_px(
                        &sm::StyleValue::Length {
                            value: length.value,
                            unit: length.unit,
                        },
                        env,
                        self.font_size,
                        base,
                    )
                };
                // The minimum wins over the maximum (CSS Values 4 §comp-func).
                Some(px(preferred)?.min(px(max)?).max(px(min)?))
            }
            sm::StyleValue::Color { .. }
            | sm::StyleValue::Number { .. }
            | sm::StyleValue::Keyword { .. }
            | sm::StyleValue::Tracks { .. }
            | sm::StyleValue::GridAreas { .. }
            | sm::StyleValue::GridLine { .. }
            | sm::StyleValue::Transforms { .. }
            | sm::StyleValue::FillLayers { .. }
            | sm::StyleValue::Filters { .. }
            | sm::StyleValue::Image { .. }
            | sm::StyleValue::ClipShape { .. }
            | sm::StyleValue::ScrollbarColor { .. }
            | sm::StyleValue::FontFeatures { .. }
            | sm::StyleValue::FontVariationAxes { .. }
            | sm::StyleValue::DashPattern { .. }
            | sm::StyleValue::NineSlice { .. }
            | sm::StyleValue::ImageSlice { .. }
            | sm::StyleValue::TextShadows { .. }
            | sm::StyleValue::BorderSpacing { .. }
            | sm::StyleValue::Reflection { .. }
            | sm::StyleValue::Unresolved { .. }
            | sm::StyleValue::Position { .. } => None,
        }
        .filter(|px| px.is_finite())
    }

    /// The size `1em` stands for, before zoom.
    pub fn font_size(&self) -> f64 {
        self.font_size
    }

    /// The effective zoom of the element. The boxes of the layout are already scaled by it,
    /// so a painter multiplies computed lengths with it.
    pub fn zoom(&self) -> f64 {
        self.env.zoom
    }
}

/// What the parent of a separately laid-out inline box hands down to it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Outer<'a> {
    pub inherited: &'a ComputedStyle,
    /// The line height and the font units of the root element.
    pub line_height: Option<f64>,
    pub font: RootFontUnits,
    /// The gutter of the viewport around the page.
    pub viewport_gutter: f64,
}

impl<'a> Outer<'a> {
    pub fn of(inherited: &'a ComputedStyle, env: LayoutEnvironment) -> Self {
        Self {
            inherited,
            line_height: env.font.rlh,
            font: env.font.root,
            viewport_gutter: env.viewport_gutter,
        }
    }
}

/// Whether a component has both query containers and lengths in their units.
pub(super) fn wants_containers(model: &sm::SourceModel, component: &str) -> bool {
    fn scan(node: &sm::Node, found: &mut (bool, bool)) {
        if let sm::Node::Element(element) = node {
            for declaration in &element.style {
                found.0 |= declaration.property == sm::StyleProperty::ContainerType;
                found.1 |= value_has_container_query(&declaration.value);
            }
        }
        for child in node.children() {
            scan(child, found);
        }
    }
    let mut found = (false, false);
    if let Some(component) = model.components.iter().find(|entry| entry.id == component) {
        scan(&component.root, &mut found);
    }
    found.0 && found.1
}

/// The content boxes of the query containers a layout has proven, by element id.
pub(super) type Containers = BTreeMap<String, QueryContainers>;

/// Puts the known size of the element, when it is a query container, into what its children
/// inherit.
pub(super) fn enter_container(style: &mut ComputedStyle, id: &str, containers: &Containers) {
    let Some(known) = containers.get(id) else {
        return;
    };
    let below = &mut style.font_state.containers_below;
    if let QueryContainerAxis::Sized(_) = known.inline {
        below.inline = known.inline;
    }
    if let QueryContainerAxis::Sized(_) = known.block {
        below.block = known.block;
    }
}

pub(super) fn containers(facts: &LayoutFacts) -> Containers {
    facts
        .iter()
        .filter_map(|(id, fact)| Some((id.clone(), fact.query_container?)))
        .collect()
}

struct Walk<'a> {
    measurer: &'a mut dyn TextMeasurer,
    containers: Containers,
    root: Option<(Option<f64>, RootFontUnits)>,
    out: LengthUnitsById,
}

impl Walk<'_> {
    fn node(&mut self, node: &sm::Node, inherited: &ComputedStyle, env: LayoutEnvironment) {
        let sm::Node::Element(element) = node else {
            for child in node.children() {
                self.node(child, inherited, env);
            }
            return;
        };
        let mut style = compute_element_style(element, inherited, env);
        let env = apply_element_zoom(&mut style, env);
        let (env, line_height) = font_environment(
            &mut style,
            inherited,
            env,
            self.measurer,
            self.root.unwrap_or_default(),
            self.root.is_none(),
        );
        if self.root.is_none() {
            self.root = Some((line_height, env.font.root));
        }
        enter_container(&mut style, &element.id, &self.containers);
        self.out.insert(
            element.id.clone(),
            LengthUnits {
                env,
                font_size: specified_font_size_of(&style, env, env.root_font_size),
            },
        );
        let generated = element.generated_boxes.iter().flat_map(|boxes| {
            let sm::GeneratedBoxes {
                before,
                after,
                first_letter,
                first_line,
            } = boxes.as_ref();
            before
                .iter()
                .chain(after)
                .chain(first_letter)
                .chain(first_line)
        });
        for child in element.children.iter().chain(generated) {
            self.node(child, &style, env);
        }
    }
}

/// The units of every element of a component. `facts` are those of its layout.
pub(super) fn length_units(
    model: &sm::SourceModel,
    input: &LayoutInput,
    facts: &LayoutFacts,
    measurer: &mut dyn TextMeasurer,
) -> LengthUnitsById {
    let Some(component) = model
        .components
        .iter()
        .find(|entry| entry.id == input.component)
    else {
        return LengthUnitsById::new();
    };
    let scope = document_scope(model, &component.root, input, None, measurer);
    let mut walk = Walk {
        measurer,
        containers: containers(facts),
        root: scope.root,
        out: LengthUnitsById::new(),
    };
    walk.node(&component.root, &scope.inherited, scope.env);
    walk.out
}
