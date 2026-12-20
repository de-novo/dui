//! Model-painted desktop cards (#1611, #1493).
//!
//! A card's default picture comes from the run's archived versioned source model:
//! the model is loaded and validated with `dui-core`, laid out with `dui-layout`, and
//! flattened here into paint operations at the exact `dui-layout` viewport coordinates.
//! This module is pure: it reads files only in [`load_run_model`] and never consults a
//! captured PNG. `--capture` PNGs stay optional verification evidence in the viewer.
//!
//! Nothing is invented. A screen without a model, or one whose model cannot be laid out,
//! becomes [`CardModel::Unrenderable`] with a reason. Gaps that still allow a picture
//! (dynamic nodes the desktop cannot expand, paints it does not draw) are listed in
//! [`CardPaint::unverified`].

use dui_core::source_model::{self as sm, SourceModel};
use dui_layout::{BoxNode, DeterministicTextMeasurer, LayoutInput, layout_model};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

/// The archive file `dui map` writes next to `report.json` and `graph.json`.
pub const DEFAULT_MODEL_FILE: &str = "source-model.json";

/// Initial containing block canvas colour (CSS Color 4 `Canvas` in a light scheme).
const CANVAS_RGBA: u32 = 0xffff_ffff;
/// Initial `color` (CSS Color 4 `CanvasText` in a light scheme).
const CANVAS_TEXT_RGBA: u32 = 0x0000_00ff;
const ROOT_FONT_SIZE: f64 = 16.0;

/// The run-level source model, loaded once per run.
#[derive(Clone, Debug)]
pub enum RunModel {
    Loaded(Arc<SourceModel>),
    /// The run directory has no archived source model.
    Missing,
    /// The archived file exists but is not a valid schema-v1 source model.
    Invalid(String),
}

/// Archive name of the run's source model: `sourceModel` in `report.json` or
/// `graph.json` when it names a plain file in the run directory, else the default.
fn declared_model_file(run_dir: &Path) -> PathBuf {
    for name in ["report.json", "graph.json"] {
        let declared = fs::read_to_string(run_dir.join(name))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|doc| doc.get("sourceModel")?.as_str().map(str::to_owned));
        if let Some(file) = declared
            && !file.is_empty()
            && !file.contains(['/', '\\'])
            && file != "."
            && file != ".."
        {
            return run_dir.join(file);
        }
    }
    run_dir.join(DEFAULT_MODEL_FILE)
}

pub fn load_run_model(run_dir: Option<&Path>) -> RunModel {
    let Some(run_dir) = run_dir else {
        return RunModel::Missing;
    };
    let path = declared_model_file(run_dir);
    let Ok(text) = fs::read_to_string(&path) else {
        return RunModel::Missing;
    };
    match SourceModel::from_json(&text) {
        Ok(model) => RunModel::Loaded(Arc::new(model)),
        Err(errors) => {
            let first = errors
                .first()
                .map(|error| {
                    if error.pointer.is_empty() {
                        error.message.clone()
                    } else {
                        format!("{}: {}", error.pointer, error.message)
                    }
                })
                .unwrap_or_else(|| "validation failed".to_owned());
            RunModel::Invalid(first)
        }
    }
}

/// Flattened, viewport-space paint for one card.
#[derive(Clone, Debug, PartialEq)]
pub struct CardPaint {
    pub viewport_width: f32,
    pub viewport_height: f32,
    /// Height of the laid-out root box; may exceed the viewport.
    pub content_height: f32,
    pub canvas: u32,
    /// Paint operations in painter order (fills before descendants, borders after).
    pub ops: Vec<PaintOp>,
    /// Gaps that keep the picture `unverified`.
    pub unverified: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Corner radii: top-left, top-right, bottom-right, bottom-left.
pub type Radii = [f32; 4];

#[derive(Clone, Debug, PartialEq)]
pub enum PaintOp {
    Fill {
        rect: Rect,
        rgba: u32,
        radii: Radii,
    },
    Border {
        rect: Rect,
        /// Top, right, bottom, left.
        widths: [f32; 4],
        rgba: u32,
        radii: Radii,
        dashed: bool,
    },
    Text {
        /// Left edge of the fragment.
        x: f32,
        /// Top of the fragment's line box.
        y: f32,
        width: f32,
        height: f32,
        baseline: f32,
        text: String,
        font_family: String,
        font_size: f32,
        font_weight: f32,
        italic: bool,
        rgba: u32,
    },
    /// A model placeholder node: drawn as a labelled strip, never as invented UI.
    Placeholder {
        rect: Rect,
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum CardModel {
    Painted(Arc<CardPaint>),
    Unrenderable(String),
}

/// The model screen a desktop screen row stands for: same id, or the route the run
/// recorded as its path. No fuzzy matching.
pub fn find_model_screen<'a>(
    model: &'a SourceModel,
    screen_id: &str,
    path: &str,
) -> Option<&'a sm::Screen> {
    model
        .screens
        .iter()
        .find(|screen| screen.id == screen_id)
        .or_else(|| {
            model
                .screens
                .iter()
                .find(|screen| screen.route.as_deref() == Some(path))
        })
        .or_else(|| {
            model
                .screens
                .iter()
                .find(|screen| screen.route_template.as_deref() == Some(path))
        })
}

/// Build the card for one screen of a run at one viewport.
pub fn card_for_screen(
    run_model: &RunModel,
    screen_id: &str,
    path: &str,
    viewport_width: u32,
    viewport_height: u32,
) -> CardModel {
    let model = match run_model {
        RunModel::Loaded(model) => model,
        RunModel::Missing => {
            return CardModel::Unrenderable("no source model archived for this run".to_owned());
        }
        RunModel::Invalid(reason) => {
            return CardModel::Unrenderable(format!("invalid source model: {reason}"));
        }
    };
    let Some(screen) = find_model_screen(model, screen_id, path) else {
        return CardModel::Unrenderable(format!("source model has no screen for {path}"));
    };
    paint_component(model, &screen.component, viewport_width, viewport_height)
}

/// Lay out one model component with `dui-layout` and flatten it into paint operations.
pub fn paint_component(
    model: &SourceModel,
    component_id: &str,
    viewport_width: u32,
    viewport_height: u32,
) -> CardModel {
    let Some(component) = model.component(component_id) else {
        return CardModel::Unrenderable(format!("component {component_id} is not in the model"));
    };
    let width = f64::from(viewport_width.max(1));
    let height = f64::from(viewport_height.max(1));
    let input = LayoutInput {
        component: component_id.to_owned(),
        width,
        height,
        root_font_size: None,
        font_scale: None,
        zoom: None,
        color_scheme: Some("light".to_owned()),
    };
    let mut measurer = DeterministicTextMeasurer::default();
    let tree = match layout_model(model, &input, &mut measurer) {
        Ok(tree) => tree,
        Err(error) => return CardModel::Unrenderable(format!("layout failed: {error}")),
    };

    let mut styles = StyleIndex::new(width);
    styles.walk(&component.root, CANVAS_TEXT_RGBA);

    let mut ops = Vec::new();
    let mut unresolved_boxes = 0usize;
    emit_box(
        &tree.root,
        &styles,
        CANVAS_TEXT_RGBA,
        1.0,
        &mut ops,
        &mut unresolved_boxes,
    );

    let mut unverified = Vec::new();
    if let sm::Node::Fragment(fragment) = &component.root {
        let roots = fragment
            .children
            .iter()
            .filter(|child| !is_whitespace_text(child))
            .count();
        if roots > 1 {
            // dui-layout lays out the first root box of a component only.
            unverified.push(format!(
                "dui-layout drew 1 of {roots} fragment root children; the rest are not drawn"
            ));
        }
    }
    if !styles.dynamic.is_empty() {
        let kinds = styles
            .dynamic
            .iter()
            .map(|(kind, count)| format!("{count} {kind}"))
            .collect::<Vec<_>>()
            .join(", ");
        unverified.push(format!(
            "unexpanded dynamic nodes not drawn ({kinds}); run `dui open` to execute"
        ));
    }
    if unresolved_boxes > 0 {
        unverified.push(format!(
            "{unresolved_boxes} boxes with unresolved layout values"
        ));
    }
    unverified.extend(styles.paint_gaps.iter().map(|(gap, count)| {
        if *count > 1 {
            format!("{gap} ({count}×)")
        } else {
            gap.clone()
        }
    }));
    if ops.is_empty() {
        return CardModel::Unrenderable(if unverified.is_empty() {
            "source model lays out no visible boxes".to_owned()
        } else {
            format!(
                "source model lays out no visible boxes: {}",
                unverified.join("; ")
            )
        });
    }

    CardModel::Painted(Arc::new(CardPaint {
        viewport_width: width as f32,
        viewport_height: height as f32,
        content_height: tree.root.height.max(0.0) as f32,
        canvas: CANVAS_RGBA,
        ops,
        unverified,
    }))
}

fn is_whitespace_text(node: &sm::Node) -> bool {
    let sm::Node::Text(text) = node else {
        return false;
    };
    text.parts.iter().all(|part| match part {
        sm::Expr::Literal { value } => value.as_str().is_some_and(|t| t.trim().is_empty()),
        _ => false,
    })
}

/// Paint-relevant style facts of one model node.
#[derive(Clone, Debug, Default, PartialEq)]
struct NodePaint {
    color: u32,
    fills: Vec<u32>,
    border_rgba: Option<u32>,
    dashed: bool,
    radii: [Option<RadiusLength>; 4],
    opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum RadiusLength {
    Px(f32),
    Percent(f32),
}

struct StyleIndex {
    viewport_width: f64,
    nodes: BTreeMap<String, NodePaint>,
    dynamic: BTreeMap<&'static str, usize>,
    paint_gaps: BTreeMap<String, usize>,
}

impl StyleIndex {
    fn new(viewport_width: f64) -> Self {
        Self {
            viewport_width,
            nodes: BTreeMap::new(),
            dynamic: BTreeMap::new(),
            paint_gaps: BTreeMap::new(),
        }
    }

    fn gap(&mut self, text: String) {
        *self.paint_gaps.entry(text).or_insert(0) += 1;
    }

    fn walk(&mut self, node: &sm::Node, inherited_color: u32) {
        match node {
            sm::Node::Element(element) => {
                let paint = self.resolve(&element.style, inherited_color);
                let color = paint.color;
                self.nodes.insert(element.id.clone(), paint);
                for child in &element.children {
                    self.walk(child, color);
                }
            }
            sm::Node::Layer(layer) => {
                let paint = self.resolve(&layer.style, inherited_color);
                let color = paint.color;
                self.nodes.insert(layer.id.clone(), paint);
                for child in &layer.children {
                    self.walk(child, color);
                }
            }
            sm::Node::Fragment(fragment) => {
                for child in &fragment.children {
                    self.walk(child, inherited_color);
                }
            }
            sm::Node::Text(text) => {
                self.nodes.insert(
                    text.id.clone(),
                    NodePaint {
                        color: inherited_color,
                        opacity: 1.0,
                        ..NodePaint::default()
                    },
                );
            }
            sm::Node::Placeholder(_) => {}
            sm::Node::Instance(_) => self.dynamic("instance"),
            sm::Node::Branch(_) => self.dynamic("branch"),
            sm::Node::List(_) => self.dynamic("list"),
            sm::Node::Outlet(_) => self.dynamic("outlet"),
            sm::Node::RenderFunction(_) => self.dynamic("render function"),
            sm::Node::Invoke(_) => self.dynamic("invoke"),
            sm::Node::CreateElement(_) => self.dynamic("createElement"),
        }
    }

    fn dynamic(&mut self, kind: &'static str) {
        *self.dynamic.entry(kind).or_insert(0) += 1;
    }

    /// Winning paint declarations, in source order, for the light scheme at this
    /// viewport width. Interaction and expression conditions do not hold for a
    /// default card, matching `dui-layout`.
    fn resolve(
        &mut self,
        declarations: &[sm::StyleDeclaration],
        inherited_color: u32,
    ) -> NodePaint {
        let mut winners: BTreeMap<sm::StyleProperty, sm::StyleValue> = BTreeMap::new();
        for declaration in declarations {
            if !condition_holds(declaration.when.as_ref(), self.viewport_width) {
                continue;
            }
            if !is_paint_property(declaration.property) {
                continue;
            }
            match resolved_value(&declaration.value, 0) {
                Some(value) => {
                    winners.insert(declaration.property, value);
                }
                None => {
                    winners.remove(&declaration.property);
                    self.gap(format!(
                        "unresolved {} value not painted",
                        property_label(declaration.property)
                    ));
                }
            }
        }

        let mut paint = NodePaint {
            color: inherited_color,
            opacity: 1.0,
            ..NodePaint::default()
        };
        match winners.get(&sm::StyleProperty::Color) {
            Some(sm::StyleValue::Color { value, .. }) => {
                if let Some(rgba) = parse_hex(value) {
                    paint.color = rgba;
                }
            }
            Some(sm::StyleValue::Keyword { value }) if value == "currentcolor" => {}
            Some(_) => self.gap("non-colour text colour not painted".to_owned()),
            None => {}
        }
        if let Some(background) = winners.get(&sm::StyleProperty::Background) {
            match background {
                sm::StyleValue::Color { value, .. } => {
                    if let Some(rgba) = parse_hex(value) {
                        paint.fills.push(rgba);
                    }
                }
                sm::StyleValue::FillLayers { layers } => {
                    for layer in layers {
                        match &layer.paint {
                            sm::FillPaint::Solid { color } => {
                                if let Some(rgba) = parse_hex(color) {
                                    paint.fills.push(rgba);
                                }
                            }
                            sm::FillPaint::LinearGradient { .. }
                            | sm::FillPaint::RadialGradient { .. }
                            | sm::FillPaint::ConicGradient { .. }
                            | sm::FillPaint::Image { .. } => {
                                self.gap("gradient or image background not painted".to_owned());
                            }
                        }
                    }
                }
                sm::StyleValue::Keyword { value } if value == "transparent" || value == "none" => {}
                _ => self.gap("background value not painted".to_owned()),
            }
        }

        let side_colors = [
            sm::StyleProperty::BorderTopColor,
            sm::StyleProperty::BorderRightColor,
            sm::StyleProperty::BorderBottomColor,
            sm::StyleProperty::BorderLeftColor,
        ]
        .map(|side| {
            winners
                .get(&side)
                .or_else(|| winners.get(&sm::StyleProperty::BorderColor))
                .and_then(|value| color_of(value, paint.color))
                .unwrap_or(paint.color)
        });
        if side_colors.iter().any(|color| *color != side_colors[0]) {
            self.gap("per-side border colours drawn with the top colour".to_owned());
        }
        paint.border_rgba = Some(side_colors[0]);
        paint.dashed = [
            sm::StyleProperty::BorderStyle,
            sm::StyleProperty::BorderTopStyle,
        ]
        .iter()
        .filter_map(|property| match winners.get(property) {
            Some(sm::StyleValue::Keyword { value }) => Some(value.as_str()),
            _ => None,
        })
        .next_back()
        .is_some_and(|style| style == "dashed" || style == "dotted");

        let uniform = winners
            .get(&sm::StyleProperty::BorderRadius)
            .and_then(radius_of);
        for (index, corner) in [
            sm::StyleProperty::BorderTopLeftRadius,
            sm::StyleProperty::BorderTopRightRadius,
            sm::StyleProperty::BorderBottomRightRadius,
            sm::StyleProperty::BorderBottomLeftRadius,
        ]
        .into_iter()
        .enumerate()
        {
            paint.radii[index] = winners.get(&corner).and_then(radius_of).or(uniform);
        }
        if let Some(sm::StyleValue::Number { value }) = winners.get(&sm::StyleProperty::Opacity) {
            paint.opacity = (*value as f32).clamp(0.0, 1.0);
        }
        paint
    }
}

fn is_paint_property(property: sm::StyleProperty) -> bool {
    matches!(
        property,
        sm::StyleProperty::Color
            | sm::StyleProperty::Background
            | sm::StyleProperty::BorderColor
            | sm::StyleProperty::BorderTopColor
            | sm::StyleProperty::BorderRightColor
            | sm::StyleProperty::BorderBottomColor
            | sm::StyleProperty::BorderLeftColor
            | sm::StyleProperty::BorderStyle
            | sm::StyleProperty::BorderTopStyle
            | sm::StyleProperty::BorderRadius
            | sm::StyleProperty::BorderTopLeftRadius
            | sm::StyleProperty::BorderTopRightRadius
            | sm::StyleProperty::BorderBottomRightRadius
            | sm::StyleProperty::BorderBottomLeftRadius
            | sm::StyleProperty::Opacity
    )
}

fn property_label(property: sm::StyleProperty) -> &'static str {
    match property {
        sm::StyleProperty::Color => "color",
        sm::StyleProperty::Background => "background",
        sm::StyleProperty::Opacity => "opacity",
        sm::StyleProperty::BorderRadius
        | sm::StyleProperty::BorderTopLeftRadius
        | sm::StyleProperty::BorderTopRightRadius
        | sm::StyleProperty::BorderBottomRightRadius
        | sm::StyleProperty::BorderBottomLeftRadius => "border radius",
        _ => "border",
    }
}

fn condition_holds(condition: Option<&sm::Condition>, viewport_width: f64) -> bool {
    let Some(condition) = condition else {
        return true;
    };
    if condition.interaction.is_some() || condition.expr.is_some() {
        return false;
    }
    if matches!(condition.color_scheme, Some(sm::ColorScheme::Dark)) {
        return false;
    }
    let px = |length: &sm::Length| match length.unit {
        sm::LengthUnit::Px => Some(length.value),
        sm::LengthUnit::Rem | sm::LengthUnit::Em => Some(length.value * ROOT_FONT_SIZE),
        _ => None,
    };
    if let Some(min) = &condition.min_width {
        match px(min) {
            Some(min) if viewport_width + f64::EPSILON >= min => {}
            _ => return false,
        }
    }
    if let Some(max) = &condition.max_width {
        match px(max) {
            Some(max) if viewport_width - f64::EPSILON <= max => {}
            _ => return false,
        }
    }
    true
}

fn resolved_value(value: &sm::StyleValue, depth: usize) -> Option<sm::StyleValue> {
    if depth > 8 {
        return None;
    }
    match value {
        sm::StyleValue::Unresolved { .. } => None,
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .and_then(|v| resolved_value(v, depth + 1)),
        other => Some(other.clone()),
    }
}

fn color_of(value: &sm::StyleValue, current: u32) -> Option<u32> {
    match value {
        sm::StyleValue::Color { value, .. } => parse_hex(value),
        sm::StyleValue::Keyword { value } if value == "currentcolor" => Some(current),
        _ => None,
    }
}

fn radius_of(value: &sm::StyleValue) -> Option<RadiusLength> {
    match value {
        sm::StyleValue::Length { value, unit } => match unit {
            sm::LengthUnit::Px => Some(RadiusLength::Px(*value as f32)),
            sm::LengthUnit::Rem => Some(RadiusLength::Px((*value * ROOT_FONT_SIZE) as f32)),
            sm::LengthUnit::Percent => Some(RadiusLength::Percent(*value as f32)),
            _ => None,
        },
        _ => None,
    }
}

/// `#rrggbb` or `#rrggbbaa` (the model's canonical sRGB spelling) into `0xRRGGBBAA`.
pub fn parse_hex(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    let value = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some((value << 8) | 0xff),
        8 => Some(value),
        _ => None,
    }
}

fn with_opacity(rgba: u32, opacity: f32) -> u32 {
    if opacity >= 1.0 {
        return rgba;
    }
    let alpha = ((rgba & 0xff) as f32 * opacity).round() as u32;
    (rgba & 0xffff_ff00) | alpha.min(0xff)
}

fn used_radii(radii: &[Option<RadiusLength>; 4], width: f32, height: f32) -> Radii {
    let shortest = width.min(height).max(0.0);
    radii.map(|radius| match radius {
        Some(RadiusLength::Px(value)) => value.clamp(0.0, shortest / 2.0),
        // An elliptical percentage radius is drawn circular on the shorter side.
        Some(RadiusLength::Percent(value)) => (shortest * value / 100.0).clamp(0.0, shortest / 2.0),
        None => 0.0,
    })
}

fn rect_of(node: &BoxNode) -> Rect {
    Rect {
        x: node.x as f32,
        y: node.y as f32,
        width: node.width.max(0.0) as f32,
        height: node.height.max(0.0) as f32,
    }
}

fn emit_box(
    node: &BoxNode,
    styles: &StyleIndex,
    inherited_color: u32,
    inherited_opacity: f32,
    ops: &mut Vec<PaintOp>,
    unresolved_boxes: &mut usize,
) {
    if !node.unresolved.is_empty() {
        *unresolved_boxes += 1;
    }
    let paint = styles.nodes.get(&node.id);
    let opacity = inherited_opacity * paint.map_or(1.0, |p| p.opacity);
    let color = paint.map_or(inherited_color, |p| p.color);
    let rect = rect_of(node);
    if node.kind == "placeholder" {
        let reason = node
            .text_lines
            .first()
            .map(|line| line.text.clone())
            .unwrap_or_default();
        ops.push(PaintOp::Placeholder { rect, reason });
        return;
    }
    let is_text = node.kind == "text";
    let radii = paint.map_or([0.0; 4], |p| used_radii(&p.radii, rect.width, rect.height));
    if !is_text && let Some(paint) = paint {
        for fill in &paint.fills {
            if fill & 0xff != 0 && rect.width > 0.0 && rect.height > 0.0 {
                ops.push(PaintOp::Fill {
                    rect,
                    rgba: with_opacity(*fill, opacity),
                    radii,
                });
            }
        }
    }
    for line in &node.text_lines {
        if line.text.trim().is_empty() || line.marker_symbol.is_some() {
            continue;
        }
        let owner = line
            .node_id
            .as_deref()
            .and_then(|id| styles.nodes.get(id))
            .map_or(color, |p| p.color);
        ops.push(PaintOp::Text {
            x: (node.x + line.x) as f32,
            y: (node.y + line.y) as f32,
            width: line.width as f32,
            height: line.height as f32,
            baseline: (node.y + line.baseline) as f32,
            text: line.text.clone(),
            font_family: line.style.font.family.clone(),
            font_size: line.style.font.size.max(0.0) as f32,
            font_weight: line.style.font.weight as f32,
            italic: line.style.font.italic,
            rgba: with_opacity(owner, opacity),
        });
    }
    for child in &node.children {
        emit_box(child, styles, color, opacity, ops, unresolved_boxes);
    }
    let border = node.border;
    let widths = [border.top, border.right, border.bottom, border.left].map(|w| w.max(0.0) as f32);
    if !is_text
        && widths.iter().any(|w| *w > 0.0)
        && let Some(rgba) = paint.and_then(|p| p.border_rgba)
        && rgba & 0xff != 0
    {
        ops.push(PaintOp::Border {
            rect,
            widths,
            rgba: with_opacity(rgba, opacity),
            radii,
            dashed: paint.is_some_and(|p| p.dashed),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn loc() -> Value {
        json!({"file": "src/App.tsx", "line": 1, "column": 1, "start": 0, "end": 1})
    }

    fn decl(property: &str, value: Value) -> Value {
        json!({
            "property": property,
            "value": value,
            "from": {"syntax": "inline", "text": property, "location": loc()}
        })
    }

    fn sample_model(root_children: Vec<Value>) -> Value {
        json!({
            "schemaVersion": 1,
            "extractor": {"name": "test", "version": "0"},
            "files": [{"path": "src/App.tsx", "language": "typescript", "sha256": "0".repeat(64)}],
            "screens": [{
                "id": "screen-home",
                "name": "Home",
                "route": "/",
                "component": "Home",
                "origin": "syntax",
                "location": loc()
            }],
            "components": [{
                "id": "Home",
                "name": "Home",
                "location": loc(),
                "root": {
                    "kind": "element",
                    "id": "root",
                    "tag": "div",
                    "style": [
                        decl("background", json!({"kind": "color", "value": "#112233"})),
                        decl("color", json!({"kind": "color", "value": "#fafafa"})),
                        decl("height", json!({"kind": "length", "value": 200, "unit": "px"})),
                        decl("paddingTop", json!({"kind": "length", "value": 10, "unit": "px"})),
                        decl("paddingStart", json!({"kind": "length", "value": 12, "unit": "px"})),
                    ],
                    "children": root_children,
                    "location": loc()
                }
            }]
        })
    }

    fn button() -> Value {
        json!({
            "kind": "element",
            "id": "cta",
            "tag": "div",
            "style": [
                decl("width", json!({"kind": "length", "value": 120, "unit": "px"})),
                decl("height", json!({"kind": "length", "value": 40, "unit": "px"})),
                decl("borderWidth", json!({"kind": "length", "value": 2, "unit": "px"})),
                decl("borderStyle", json!({"kind": "keyword", "value": "solid"})),
                decl("borderColor", json!({"kind": "color", "value": "#ff0000"})),
                decl("borderRadius", json!({"kind": "length", "value": 8, "unit": "px"})),
            ],
            "children": [{
                "kind": "text",
                "id": "cta-label",
                "parts": [{"kind": "literal", "value": "Continue"}],
                "location": loc()
            }],
            "location": loc()
        })
    }

    fn write_run(dir: &Path, model: &Value) {
        fs::write(
            dir.join("report.json"),
            json!({"sourceModel": DEFAULT_MODEL_FILE}).to_string(),
        )
        .unwrap();
        fs::write(dir.join(DEFAULT_MODEL_FILE), model.to_string()).unwrap();
    }

    fn painted(card: CardModel) -> Arc<CardPaint> {
        match card {
            CardModel::Painted(paint) => paint,
            CardModel::Unrenderable(reason) => panic!("unrenderable: {reason}"),
        }
    }

    #[test]
    fn loads_and_validates_archived_source_model() {
        let dir = tempfile::tempdir().unwrap();
        write_run(dir.path(), &sample_model(vec![button()]));
        let RunModel::Loaded(model) = load_run_model(Some(dir.path())) else {
            panic!("expected a loaded model");
        };
        assert_eq!(model.screens.len(), 1);
        assert!(find_model_screen(&model, "other-id", "/").is_some());
        assert!(find_model_screen(&model, "screen-home", "/nope").is_some());
        assert!(find_model_screen(&model, "other-id", "/nope").is_none());
    }

    #[test]
    fn invalid_model_is_reported_not_painted() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(DEFAULT_MODEL_FILE), r#"{"files": []}"#).unwrap();
        let run = load_run_model(Some(dir.path()));
        assert!(matches!(run, RunModel::Invalid(_)), "{run:?}");
        let CardModel::Unrenderable(reason) = card_for_screen(&run, "s", "/", 390, 844) else {
            panic!("invalid model must not paint");
        };
        assert!(reason.starts_with("invalid source model"), "{reason}");
    }

    #[test]
    fn declared_model_name_cannot_escape_run_dir() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("report.json"),
            json!({"sourceModel": "../outside.json"}).to_string(),
        )
        .unwrap();
        assert_eq!(
            declared_model_file(dir.path()),
            dir.path().join(DEFAULT_MODEL_FILE)
        );
    }

    #[test]
    fn missing_model_is_unrenderable_without_png_fallback() {
        let dir = tempfile::tempdir().unwrap();
        // A captured PNG next to the run is verification evidence only.
        fs::write(dir.path().join("screen.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        let run = load_run_model(Some(dir.path()));
        assert!(matches!(run, RunModel::Missing));
        assert_eq!(
            card_for_screen(&run, "s", "/", 1280, 800),
            CardModel::Unrenderable("no source model archived for this run".to_owned())
        );
        assert!(matches!(load_run_model(None), RunModel::Missing));
    }

    #[test]
    fn unmatched_screen_is_unrenderable() {
        let model = SourceModel::from_json(&sample_model(vec![]).to_string()).unwrap();
        let run = RunModel::Loaded(Arc::new(model));
        let CardModel::Unrenderable(reason) = card_for_screen(&run, "x", "/settings", 390, 844)
        else {
            panic!("no matching model screen must not paint");
        };
        assert_eq!(reason, "source model has no screen for /settings");
    }

    #[test]
    fn paints_boxes_fills_borders_radii_and_text_at_layout_coordinates() {
        let model = SourceModel::from_json(&sample_model(vec![button()]).to_string()).unwrap();
        let run = RunModel::Loaded(Arc::new(model.clone()));
        let paint = painted(card_for_screen(&run, "screen-home", "/", 390, 844));
        assert_eq!(paint.viewport_width, 390.0);
        assert_eq!(paint.viewport_height, 844.0);
        assert!(paint.unverified.is_empty(), "{:?}", paint.unverified);

        // The same geometry dui-layout reports, unmodified.
        let tree = layout_model(
            &model,
            &LayoutInput {
                component: "Home".into(),
                width: 390.0,
                height: 844.0,
                root_font_size: None,
                font_scale: None,
                zoom: None,
                color_scheme: Some("light".into()),
            },
            &mut DeterministicTextMeasurer::default(),
        )
        .unwrap();
        let cta = &tree.root.children[0];
        assert_eq!(cta.id, "cta");

        let PaintOp::Fill { rect, rgba, radii } = &paint.ops[0] else {
            panic!("root fill first: {:?}", paint.ops[0]);
        };
        assert_eq!(*rgba, 0x112233ff);
        assert_eq!(*radii, [0.0; 4]);
        assert_eq!(*rect, rect_of(&tree.root));
        assert!(rect.height >= 200.0);

        let border = paint
            .ops
            .iter()
            .find_map(|op| match op {
                PaintOp::Border {
                    rect,
                    widths,
                    rgba,
                    radii,
                    dashed,
                } => Some((*rect, *widths, *rgba, *radii, *dashed)),
                _ => None,
            })
            .expect("button border");
        assert_eq!(border.0, rect_of(cta));
        assert_eq!((border.0.x, border.0.y), (12.0, 10.0));
        assert_eq!(border.1, [2.0; 4]);
        assert_eq!(border.2, 0xff0000ff);
        assert_eq!(border.3, [8.0; 4]);
        assert!(!border.4);

        let text = paint
            .ops
            .iter()
            .find_map(|op| match op {
                PaintOp::Text { text, x, rgba, .. } => Some((text.clone(), *x, *rgba)),
                _ => None,
            })
            .expect("label text");
        assert_eq!(text.0, "Continue");
        assert!(text.1 >= cta.x as f32);
        // Inherited from the root element's color.
        assert_eq!(text.2, 0xfafafaff);

        // Border is painted after the box's text (painter order).
        let text_idx = paint
            .ops
            .iter()
            .position(|op| matches!(op, PaintOp::Text { .. }));
        let border_idx = paint
            .ops
            .iter()
            .position(|op| matches!(op, PaintOp::Border { .. }));
        assert!(text_idx < border_idx);
    }

    #[test]
    fn layout_is_deterministic_and_width_dependent() {
        let model = SourceModel::from_json(&sample_model(vec![button()]).to_string()).unwrap();
        let run = RunModel::Loaded(Arc::new(model));
        let a = painted(card_for_screen(&run, "screen-home", "/", 1280, 800));
        let b = painted(card_for_screen(&run, "screen-home", "/", 1280, 800));
        assert_eq!(a, b);
        let narrow = painted(card_for_screen(&run, "screen-home", "/", 390, 844));
        let PaintOp::Fill { rect, .. } = &a.ops[0] else {
            panic!()
        };
        let PaintOp::Fill { rect: n, .. } = &narrow.ops[0] else {
            panic!()
        };
        // The root follows the viewport width exactly.
        assert_eq!(rect.width - n.width, 1280.0 - 390.0);
    }

    #[test]
    fn dynamic_nodes_keep_the_card_unverified() {
        let instance = json!({
            "kind": "instance",
            "id": "inst",
            "component": "Badge",
            "location": loc()
        });
        let mut doc = sample_model(vec![button(), instance]);
        doc["components"].as_array_mut().unwrap().insert(
            0,
            json!({
                "id": "Badge",
                "name": "Badge",
                "location": loc(),
                "root": {"kind": "element", "id": "badge", "tag": "span", "location": loc()}
            }),
        );
        let model = SourceModel::from_json(&doc.to_string()).expect("valid model");
        let run = RunModel::Loaded(Arc::new(model));
        let paint = painted(card_for_screen(&run, "screen-home", "/", 390, 844));
        assert!(
            paint
                .unverified
                .iter()
                .any(|gap| gap.contains("1 instance")),
            "{:?}",
            paint.unverified
        );
    }

    #[test]
    fn hex_colours_and_opacity() {
        assert_eq!(parse_hex("#0a0b0c"), Some(0x0a0b0cff));
        assert_eq!(parse_hex("#0a0b0c80"), Some(0x0a0b0c80));
        assert_eq!(parse_hex("red"), None);
        assert_eq!(with_opacity(0x112233ff, 0.5), 0x11223380);
    }

    #[test]
    fn saved_run_cards_come_from_the_model_not_the_capture() {
        use rusqlite::{Connection, params};
        const SCHEMA: &str = include_str!("../../../packages/db/migrations/0001_initial.sql");
        let home = tempfile::tempdir().unwrap();
        let conn = Connection::open(home.path().join("dui.db")).unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        let project_id = dui_core::model::Project::new("/repo/demo", "demo-app")
            .unwrap()
            .id()
            .as_str()
            .to_owned();
        conn.execute(
            "INSERT INTO projects (id, display_name, primary_root) VALUES (?1, 'demo-app', '/repo/demo')",
            params![&project_id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO worktrees (id, project_id, path, app_relative, branch) VALUES ('wt-1', ?1, '/repo/demo', '.', 'main')",
            params![&project_id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO commits (id, project_id, git_sha, dirty, tree_digest) VALUES ('cm-1', ?1, 'abc', 0, NULL)",
            params![&project_id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO runs (id, project_id, worktree_id, commit_id, kind_json, created_at_ms, environment_json, source_files_json)
             VALUES ('run-1', ?1, 'wt-1', 'cm-1', '{\"kind\":\"map\"}', 1000, '{}', '[]')",
            params![&project_id],
        )
        .unwrap();
        for (id, path) in [("screen-a", "/"), ("screen-b", "/settings")] {
            conn.execute(
                "INSERT INTO screens (id, path, origin_json) VALUES (?1, ?2, '{\"kind\":\"entry\"}')",
                params![id, path],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO run_screens (run_id, screen_id) VALUES ('run-1', ?1)",
                params![id],
            )
            .unwrap();
        }
        drop(conn);
        let run_dir = home
            .path()
            .join("projects")
            .join(&project_id)
            .join("runs")
            .join("run-1");
        fs::create_dir_all(&run_dir).unwrap();
        write_run(&run_dir, &sample_model(vec![button()]));
        // An optional capture sits next to the run; it must not become the card.
        fs::write(run_dir.join("screen.png"), b"\x89PNG\r\n\x1a\n").unwrap();

        let ws = crate::store::load_workspace(home.path()).unwrap();
        let run = &ws.runs[0];
        assert_eq!(run.run_dir.as_deref(), Some(run_dir.as_path()));
        let model = load_run_model(run.run_dir.as_deref());
        let home_screen = run.screens.iter().find(|s| s.path == "/").unwrap();
        let settings = run.screens.iter().find(|s| s.path == "/settings").unwrap();
        let paint = painted(card_for_screen(
            &model,
            &home_screen.id,
            &home_screen.path,
            1280,
            800,
        ));
        assert!(
            paint
                .ops
                .iter()
                .any(|op| matches!(op, PaintOp::Text { text, .. } if text == "Continue"))
        );
        assert_eq!(
            card_for_screen(&model, &settings.id, &settings.path, 1280, 800),
            CardModel::Unrenderable("source model has no screen for /settings".to_owned())
        );
    }
}
