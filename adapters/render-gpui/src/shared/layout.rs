//! Lays a model out and lists its boxes as evidence.

use super::{
    context::SharedPaintContext, controls::select_is_closed, first_line, measure::GpuiTextMeasurer,
    native_paint, node_styles::settled_paint_context, text_font, text_runs::GlyphCoverage,
};
use crate::{LayoutBox, RenderEnv};
use dui_layout::{
    BoxNode, BoxTree, EdgeSizes, LayoutInput, LengthUnitsById, TextLineFragment, TextMeasurer,
    TextStyle,
    drawing_text::DrawingTextLayouts,
    layout_model_for_paint,
    turns::{finish, turn},
};
use gpui::WindowTextSystem;
use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeMap, rc::Rc};

pub struct SharedLayout {
    pub tree: BoxTree,
    pub(crate) resolved_insets: dui_layout::ResolvedInsets,
    pub coverage: GlyphCoverage,
    pub probe_missing: usize,
    pub missing_by_probe: BTreeMap<&'static str, usize>,
    /// What the font, line and container units of each element are worth.
    units: Rc<LengthUnitsById>,
    /// The page's own fonts, alive while this layout is drawn.
    pub fonts: crate::page_fonts::PageFonts,
    /// Check actual glyph selection on demand, after line breaking and control styling.
    web_text: Option<Rc<WindowTextSystem>>,
    /// The text boxes of each element's drawing, broken into lines.
    drawing_text: Rc<DrawingTextLayouts>,
    /// Where the selected text is highlighted.
    pub(super) selection: Rc<dui_layout::TextSelectionBoxes>,
    /// Whether text is drawn as a browser draws it.
    web: bool,
    /// Whether the model has roles, state conditions or references that must be settled before
    /// anything reads it. To find that out takes a parse of the whole model.
    pub(crate) settles: bool,
    /// The elements whose content is missing in the picture, a line for each kind.
    pub(crate) undrawn: Vec<String>,
}

impl SharedLayout {
    /// Prepaint bounds for an unzoomed card at the origin, after device-pixel snapping.
    /// Layout evidence keeps its original fractional coordinates separately.
    pub fn snapped_boxes(
        &self,
        context: &SharedPaintContext,
        device: f64,
    ) -> Vec<LayoutEvidenceBox> {
        let mut tree = self.tree.clone();
        super::pixel_snapping::settle_edges(&mut tree.root, &context.styles, device);
        super::pixel_snapping::apply(&mut tree.root, &context.styles, device, false);
        flatten_evidence(&tree, Some(context))
    }

    /// What painting this layout of the model needs. Unlike [`shared_paint_context`] it
    /// knows the lengths in units of fonts, lines and query containers.
    pub fn paint_context(&self, model: &Value, env: &RenderEnv) -> Option<SharedPaintContext> {
        finish(self.page_context(&self.fonts.page_model(model), env))
    }

    /// The same for a model that names the page's own fonts already, in turns.
    pub(crate) async fn page_context(
        &self,
        model: &Value,
        env: &RenderEnv,
    ) -> Option<SharedPaintContext> {
        let settled = self.settles.then(|| crate::settled::settled(model));
        let model = settled.as_ref().and_then(Option::as_ref).unwrap_or(model);
        let mut context = settled_paint_context(
            model,
            env,
            Some(&self.tree.component),
            (self.units.clone(), self.drawing_text.clone()),
        )
        .await?;
        turn().await;
        first_line::locate(&mut context, &self.tree.root);
        native_paint::follow_containers(&self.tree.root, &mut context);
        super::text_selection::prepare(&mut context, model, env, self.selection.clone());
        Some(context)
    }

    /// Report each page face that did not load, each `@font-face` rule that takes no part and
    /// each axis of the system font that is not drawn.
    pub fn report_page_fonts(&self, report: &mut crate::RenderReport) {
        self.report_fonts(report, None);
    }

    pub(crate) fn report_fonts(
        &self,
        report: &mut crate::RenderReport,
        context: Option<&SharedPaintContext>,
    ) {
        if let Some(system) = &self.web_text {
            super::system_ui::evidence(system, &self.tree.root, context).report(report);
        }
        for issue in self.fonts.report() {
            report.push(issue);
        }
        super::system_font_report::add(report, &self.tree.root, self.web);
    }
}

/// Run the shared layout engine with GPUI measurement. Fixed Hangul, CJK and emoji
/// probes are shaped first so glyph coverage is checked even for documents without them.
pub fn layout_shared(
    model: &Value,
    env: &RenderEnv,
    component: Option<&str>,
    text_system: Rc<WindowTextSystem>,
) -> Result<SharedLayout, String> {
    let fonts = crate::page_fonts::PageFonts::load(model, env);
    finish(layout_page(
        &fonts.page_model(model),
        fonts.clone(),
        env,
        component,
        text_system,
    ))
}

/// The same for a model that names its own `fonts` already, in turns.
pub(crate) async fn layout_page(
    model: &Value,
    fonts: crate::page_fonts::PageFonts,
    env: &RenderEnv,
    component: Option<&str>,
    text_system: Rc<WindowTextSystem>,
) -> Result<SharedLayout, String> {
    let source = crate::model_in_turns::read(model)
        .await
        .map_err(|error| format!("model does not parse as schema v1: {error}"))?;
    turn().await;
    let component_id = component
        .map(str::to_owned)
        .or_else(|| source.components.first().map(|entry| entry.id.clone()))
        .ok_or_else(|| "model has no components".to_owned())?;
    let coverage = GlyphCoverage::default();
    let web = text_font::is_web(model);
    let web_text = (web && crate::installed_fonts::web_fonts()).then(|| text_system.clone());
    let mut measurer = GpuiTextMeasurer::new(text_system, coverage.clone(), web, env.device_scale);
    let mut missing_by_probe = BTreeMap::new();
    for probe in ["한국어", "中文漢字", "😀"] {
        let style = TextStyle {
            font: dui_layout::TextFont {
                family: "system-ui".to_owned(),
                size: 16.0,
                weight: 400.0,
                italic: false,
                letter_spacing: 0.0,
                word_spacing: 0.0,
                features: Vec::new(),
                variation_axes: Vec::new(),
                variant_numeric: None,
                ..Default::default()
            },
            line_height: None,
            white_space: "normal".to_owned(),
            overflow_wrap: "normal".to_owned(),
        };
        let before = coverage.missing.get();
        measurer.measure(probe, &style, None);
        missing_by_probe.insert(probe, coverage.missing.get() - before);
    }
    let probe_missing = coverage.missing.get();
    turn().await;
    let input = LayoutInput {
        component: component_id,
        width: env.width as f64,
        height: env.height as f64,
        root_font_size: Some(env.root_font_size as f64),
        font_scale: Some(env.font_scale as f64),
        zoom: None,
        color_scheme: Some(env.color_scheme.clone()),
    };
    let (tree, units, resolved_insets) = layout_model_for_paint(&source, &input, &mut measurer)
        .await
        .map_err(|error| error.to_string())?;
    turn().await;
    let drawing_text = source
        .components
        .iter()
        .find(|entry| entry.id == tree.component)
        .map(|entry| dui_layout::drawing_text::lay_out_drawings(&entry.root, &mut measurer))
        .unwrap_or_default();
    turn().await;
    let selection = dui_layout::text_selection_boxes(&source, &input, &tree, &mut measurer);
    Ok(SharedLayout {
        web_text,
        selection: Rc::new(selection),
        tree,
        units: Rc::new(units),
        resolved_insets,
        drawing_text: Rc::new(drawing_text),
        coverage,
        probe_missing,
        missing_by_probe,
        fonts,
        web,
        settles: dui_core::source_model::settles(&source),
        undrawn: source.undrawn_content(),
    })
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutEvidenceBox {
    pub id: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub border: EdgeSizes,
    pub padding: EdgeSizes,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text_lines: Vec<TextLineFragment>,
}

fn flatten_evidence(
    tree: &BoxTree,
    context: Option<&SharedPaintContext>,
) -> Vec<LayoutEvidenceBox> {
    let mut out: BTreeMap<String, LayoutEvidenceBox> = BTreeMap::new();
    fn walk(
        node: &BoxNode,
        context: Option<&SharedPaintContext>,
        inside_closed_select: bool,
        page: Option<&dui_layout::transform::Homography>,
        out: &mut BTreeMap<String, LayoutEvidenceBox>,
    ) {
        // Boxes report their painted bounds, as getBoundingClientRect does: the border box
        // through the nearest transform's page matrix.
        let page = node.transform.as_ref().map(|t| &t.page).or(page);
        if node.kind == "placeholder" {
            // Placeholder strips are renderer artifacts, not semantic elements; like the
            // legacy element recorder and the web oracle, they export no geometry box.
            for child in &node.children {
                walk(child, context, inside_closed_select, page, out);
            }
            return;
        }
        let (x, y, width, height) = page
            .and_then(|page| dui_layout::transform::painted_bounds(node, page))
            .unwrap_or((node.x, node.y, node.width, node.height));
        let closed_select = context
            .and_then(|context| context.nodes.get(&node.id))
            .is_some_and(select_is_closed);
        let suppressed = inside_closed_select || closed_select;
        out.insert(
            node.id.clone(),
            LayoutEvidenceBox {
                id: node.id.clone(),
                kind: node.kind.clone(),
                tag: node.tag.clone(),
                x: if inside_closed_select { 0.0 } else { x as f32 },
                y: if inside_closed_select { 0.0 } else { y as f32 },
                width: if inside_closed_select {
                    0.0
                } else {
                    width as f32
                },
                height: if inside_closed_select {
                    0.0
                } else {
                    height as f32
                },
                border: node.border,
                padding: node.padding,
                text_lines: node.text_lines.clone(),
            },
        );
        for child in &node.children {
            walk(child, context, suppressed, page, out);
        }
    }
    // The boxes of the frame that is painted: scroll containers at their initial offset
    // and sticky boxes where they stick.
    walk(
        &dui_layout::scrolled(&tree.root),
        context,
        false,
        None,
        &mut out,
    );
    if let Some(context) = context {
        fn zero_model_descendants(node: &Value, out: &mut BTreeMap<String, LayoutEvidenceBox>) {
            for child in crate::drawn_children(node) {
                if child.get("kind").and_then(Value::as_str) == Some("element")
                    && let Some(id) = child.get("id").and_then(Value::as_str)
                {
                    out.entry(id.to_owned())
                        .or_insert_with(|| LayoutEvidenceBox {
                            id: id.to_owned(),
                            kind: "element".to_owned(),
                            tag: child.get("tag").and_then(Value::as_str).map(str::to_owned),
                            x: 0.0,
                            y: 0.0,
                            width: 0.0,
                            height: 0.0,
                            border: EdgeSizes::default(),
                            padding: EdgeSizes::default(),
                            text_lines: Vec::new(),
                        });
                }
                zero_model_descendants(child, out);
            }
        }
        for node in context.nodes.values() {
            if select_is_closed(node) {
                zero_model_descendants(node, &mut out);
            }
        }
    }
    out.into_values().collect()
}

/// Full shared-layout evidence exported for proof oracles: the same box geometry used by
/// painting, plus resolved border/padding edges and node-relative text fragments.
pub fn flatten_layout_evidence(
    tree: &BoxTree,
    context: Option<&SharedPaintContext>,
) -> Vec<LayoutEvidenceBox> {
    flatten_evidence(tree, context)
}

/// The elements that `visibility` hides, and the placeholders in place of what the model could
/// not say. Neither is in the evidence of the boxes.
pub fn unseen_boxes(tree: &BoxTree, context: &SharedPaintContext) -> [Vec<String>; 2] {
    fn walk(node: &BoxNode, context: &SharedPaintContext, found: &mut [Vec<String>; 2]) {
        let [hidden, placeholders] = found;
        if node.kind == "placeholder" {
            placeholders.push(node.id.clone());
        } else if context
            .styles
            .get(&node.id)
            .is_some_and(super::painter::hidden)
        {
            hidden.push(node.id.clone());
        }
        for child in &node.children {
            walk(child, context, found);
        }
    }
    let mut found = Default::default();
    walk(&tree.root, context, &mut found);
    found
}

pub fn flatten_boxes(tree: &BoxTree, context: Option<&SharedPaintContext>) -> Vec<LayoutBox> {
    flatten_evidence(tree, context)
        .into_iter()
        .map(|node| LayoutBox {
            id: node.id,
            x: node.x,
            y: node.y,
            width: node.width,
            height: node.height,
        })
        .collect()
}
