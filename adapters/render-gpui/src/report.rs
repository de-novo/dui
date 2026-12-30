//! The render report: issues per node, list markers, vector styles and the model analysis entry
//! points.

use crate::{
    ComputedStyle, LengthValue, RValue, RenderEnv, collect_tokens,
    computed_style::compute_wanted_style, document_inherited_values, drawn_children, effects,
    expanded_root_font_size, fill_layers, glyph_smoothing, group_opacity, inline_svg, model_root,
    render_env_for_model, resolve_style_value, settled, shared, simple_inherited, style_issues,
    svg_declaration, svg_declarations, svg_files, symbol, text_limits,
};
use dui_layout::turns::{finish, turn};
use serde::Serialize;
use serde_json::Value;
use shared::paint_units::ElementUnits;
use std::{collections::BTreeMap, pin::Pin};

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderIssue {
    pub property: String,
    pub text: String,
    pub reason: String,
    #[serde(rename = "unrenderable")]
    pub unrenderable: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderReport {
    pub unresolved: Vec<RenderIssue>,
    pub unrenderable: Vec<RenderIssue>,
    /// How many elements have an unresolved style.
    #[serde(skip)]
    pub unresolved_elements: usize,
}

impl RenderReport {
    pub(crate) fn push(&mut self, issue: RenderIssue) {
        if issue.unrenderable {
            self.unrenderable.push(issue);
        } else {
            self.unresolved.push(issue);
        }
    }

    /// Where the issues of the next element start.
    fn mark(&self) -> [usize; 2] {
        [self.unresolved.len(), self.unrenderable.len()]
    }

    /// Keeps each issue since `start` once, so that an element counts once for a reason.
    fn settle_element(&mut self, start: [usize; 2]) {
        for (issues, start) in [&mut self.unresolved, &mut self.unrenderable]
            .into_iter()
            .zip(start)
        {
            for issue in issues.split_off(start) {
                if !issues[start..].contains(&issue) {
                    issues.push(issue);
                }
            }
        }
        self.unresolved_elements += usize::from(self.unresolved.len() > start[0]);
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutBox {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub(crate) fn issue(
    property: &str,
    text: &str,
    reason: impl Into<String>,
    unrenderable: bool,
) -> RenderIssue {
    RenderIssue {
        property: property.to_owned(),
        text: text.to_owned(),
        reason: reason.into(),
        unrenderable,
    }
}

pub(crate) fn unsupported(property: &str, reason: &str) -> RenderIssue {
    issue(property, property, reason, true)
}

/// True when the value is a CSS initial or an equivalent no-op that GPUI's
/// default paint already matches. Non-default values stay unrenderable.
pub(crate) fn css_paint_noop(property: &str, value: &RValue) -> bool {
    match property {
        // `normal` and `0` add no extra advance. Non-zero spacing is not drawn
        // per glyph, so it stays unrenderable.
        "letterSpacing" | "wordSpacing" => letter_spacing_noop(value),
        "textShadow" => matches!(value, RValue::TextShadows(layers) if layers.is_empty()),
        "textTransform" => matches!(value, RValue::Keyword(keyword) if keyword == "none"),
        // Background paint fills the border box, which is the CSS initial clip.
        "backgroundClip" => matches!(value, RValue::Keyword(keyword) if keyword == "border-box"),
        "listStyleImage" | "wrapShape" => {
            matches!(value, RValue::Keyword(keyword) if keyword == "none")
        }
        // `top` is the initial caption side and the default placement. `bottom`
        // is not moved, so it stays unrenderable.
        "captionSide" => matches!(value, RValue::Keyword(keyword) if keyword == "top"),
        _ => false,
    }
}

/// Whether a simple style has its initial value, or belongs to a style that has, such as
/// the color of a divider without a line style.
pub(crate) fn simple_style_shows_nothing(
    values: &BTreeMap<String, RValue>,
    property: &str,
) -> bool {
    use dui_core::source_model::SimpleInitial;
    let Some(style) = crate::computed_style::simple_style(property) else {
        return false;
    };
    let initial = |style: &dui_core::source_model::SimpleStyle| {
        let Some(value) = values.get(style.name) else {
            return true;
        };
        match (style.initial, value) {
            (SimpleInitial::Keyword(initial), RValue::Keyword(value)) => value == initial,
            (SimpleInitial::Number(initial), RValue::Number(value)) => *value == initial,
            (SimpleInitial::Px(initial), RValue::Length(LengthValue::Px(px))) => {
                f64::from(*px) == initial
            }
            (SimpleInitial::Percent(initial), RValue::Length(LengthValue::Fraction(part))) => {
                f64::from(*part) * 100.0 == initial
            }
            _ => false,
        }
    };
    initial(style)
        || dui_layout::activated_by(style.property)
            .and_then(|activator| activator.simple())
            .is_some_and(initial)
}

pub(crate) fn letter_spacing_noop(value: &RValue) -> bool {
    match value {
        RValue::Keyword(keyword) => keyword == "normal",
        RValue::Length(LengthValue::Px(px)) => px.abs() <= 0.001,
        RValue::Length(LengthValue::Fraction(fraction)) => fraction.abs() <= 0.001,
        RValue::Number(number) => number.abs() <= 0.001,
        RValue::Calculation(_)
        | RValue::Color(_)
        | RValue::Tracks(_)
        | RValue::Transforms(_)
        | RValue::Position(_)
        | RValue::Image(_)
        | RValue::TextShadows(_)
        | RValue::FillLayers(_)
        | RValue::NineSlice(_) => false,
    }
}

pub(crate) fn decoration_detail_relevant(property: &str, line_value: Option<&str>) -> bool {
    let lines = line_value
        .map(|value| value.split_ascii_whitespace().collect::<Vec<_>>())
        .unwrap_or_default();
    let any_line = lines
        .iter()
        .any(|line| matches!(*line, "underline" | "overline" | "line-through"));
    let underline = lines.contains(&"underline");
    let underline_or_overline = underline || lines.contains(&"overline");
    match property {
        "textDecorationColor" | "textDecorationStyle" | "textDecorationThickness" => any_line,
        "textUnderlineOffset" | "textUnderlinePosition" => underline,
        "textDecorationSkipInk" => underline_or_overline,
        _ => true,
    }
}

pub(crate) fn report_list_marker(
    node: &Value,
    values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    report: &mut RenderReport,
) {
    let Some(marker) = node.get("marker") else {
        return;
    };
    let content = marker.get("content").unwrap_or(&Value::Null);
    let content_kind = content.get("kind").and_then(Value::as_str).unwrap_or("");
    if content_kind == "unresolved" {
        report.push(issue(
            "listMarkerContent",
            "list marker content",
            content
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("list marker content is unresolved"),
            false,
        ));
        return;
    }
    if content_kind == "image" {
        // `dui-layout` places the image; the painter draws its paint as a fill layer's.
        let reason = match content.pointer("/image/paint") {
            Some(paint)
                if fill_layers::is_gradient(paint)
                    || paint.get("kind").and_then(Value::as_str) == Some("image") =>
            {
                fill_layers::paint_reason(paint, env)
            }
            Some(_) => Some("a list marker image is drawn from a gradient or a picture only"),
            None => Some("list marker image has no paint"),
        };
        if let Some(reason) = reason {
            report.push(issue(
                "listMarkerContent",
                "list marker image",
                reason,
                true,
            ));
        }
        return;
    }
    let visible_text = content_kind == "text"
        && content
            .get("text")
            .and_then(Value::as_str)
            .is_some_and(|text| !text.is_empty());
    if !visible_text {
        return;
    }
    if let Some(position) = marker.get("position")
        && position.get("kind").and_then(Value::as_str) == Some("unresolved")
    {
        report.push(issue(
            "listMarkerPosition",
            "list marker position",
            position
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("list marker position is unresolved"),
            false,
        ));
    }
    report_list_marker_font(marker, values, tokens, env, report);
    report_list_marker_color(marker, values, tokens, env, report);
}

/// A drawn marker's font: unresolved evidence, or a letter-spacing GPUI cannot draw.
fn report_list_marker_font(
    marker: &Value,
    values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    report: &mut RenderReport,
) {
    if let Some(font) = marker.get("font") {
        match font.get("kind").and_then(Value::as_str) {
            Some("unresolved") => report.push(issue(
                "listMarkerFont",
                "list marker font",
                font.get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("list marker font is unresolved"),
                false,
            )),
            Some("resolved") => {
                if let Some(letter_spacing) = font.get("letterSpacing") {
                    match resolve_style_value(
                        letter_spacing,
                        "listMarkerLetterSpacing",
                        values,
                        tokens,
                        env,
                        env.root_font_size,
                        env.width,
                        0,
                    ) {
                        Ok(value) if css_paint_noop("letterSpacing", &value) => {}
                        Ok(_) => report.push(issue(
                            "listMarkerLetterSpacing",
                            "list marker letter-spacing",
                            "nonzero marker letter-spacing is unsupported by the GPUI renderer",
                            true,
                        )),
                        Err(error) => report.push(error),
                    }
                }
            }
            _ => report.push(issue(
                "listMarkerFont",
                "list marker font",
                "list marker font evidence is missing or unsupported",
                false,
            )),
        }
    }
}

/// A drawn marker's colour: a colour or `currentcolor` is drawn; anything else is not.
fn report_list_marker_color(
    marker: &Value,
    values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    report: &mut RenderReport,
) {
    if let Some(color) = marker.get("color") {
        match resolve_style_value(
            color,
            "listMarkerColor",
            values,
            tokens,
            env,
            env.root_font_size,
            env.width,
            0,
        ) {
            Ok(RValue::Color(_)) => {}
            Ok(RValue::Keyword(keyword)) if keyword.eq_ignore_ascii_case("currentcolor") => {}
            Ok(_) => report.push(issue(
                "listMarkerColor",
                "list marker color",
                "list marker color is unsupported by the GPUI renderer",
                true,
            )),
            Err(error) => report.push(error),
        }
    }
}

/// Whether the painter already accounts for `property` on this element without a box
/// style: vector styles are drawn through the SVG rasterizer, and paint nothing on a box
/// outside a drawing.
pub(crate) fn vector_style_handled(
    node: &Value,
    property: &str,
    in_svg: bool,
    env: &RenderEnv,
) -> bool {
    use serde::Deserialize;
    let Ok(parsed) =
        dui_core::source_model::StyleProperty::deserialize(serde::de::value::StrDeserializer::<
            serde::de::value::Error,
        >::new(property))
    else {
        return false;
    };
    if !in_svg {
        return dui_layout::only_affects_vectors(parsed);
    }
    let tag = node["tag"].as_str().unwrap_or_default();
    let (declarations, font_size) = svg_declarations(node, env);
    let mut covered = false;
    for declaration in declarations {
        if declaration["property"] != property {
            continue;
        }
        match svg_declaration(tag, declaration, font_size, env) {
            Some(dui_layout::SvgStyle::Attribute(..) | dui_layout::SvgStyle::Inert) => {
                covered = true;
            }
            Some(dui_layout::SvgStyle::Unsupported(_)) | None => return false,
        }
    }
    covered
}

/// Only a report for the matching live layout can use its calculations.
/// Do not allocate entries for the rest of the page.
type Insets<'a> = BTreeMap<&'a str, &'a dui_layout::InsetExpressions>;

fn resolved_insets<'a>(
    tree: Option<(&'a dui_layout::BoxTree, &'a dui_layout::ResolvedInsets)>,
    env: &RenderEnv,
) -> Insets<'a> {
    fn visit<'a>(
        node: &'a dui_layout::BoxNode,
        solved: &'a dui_layout::ResolvedInsets,
        found: &mut Insets<'a>,
    ) {
        if let Some(expressions) = solved.get(&node.id)
            && [node.x, node.y, node.width, node.height]
                .iter()
                .all(|v| v.is_finite())
        {
            found.insert(&node.id, expressions);
        }
        for child in &node.children {
            visit(child, solved, found);
        }
    }
    let mut found = Insets::new();
    if let Some((tree, solved)) = tree
        && !solved.is_empty()
        && tree.viewport.width == f64::from(env.width)
        && tree.viewport.height == f64::from(env.height)
    {
        visit(&tree.root, solved, &mut found);
    }
    found
}

/// The issues of a node and what is in it, in turns.
pub(crate) fn collect_report_node<'a>(
    in_svg: bool,
    node: &'a Value,
    parent_values: &'a BTreeMap<String, RValue>,
    tokens: &'a BTreeMap<String, Value>,
    env: &'a RenderEnv,
    report: &'a mut RenderReport,
    insets: &'a Insets<'a>,
) -> Pin<Box<dyn Future<Output = ()> + 'a>> {
    Box::pin(async move {
        rest().await;
        if matches!(
            node.get("kind").and_then(Value::as_str),
            Some("element" | "layer")
        ) {
            let around = (in_svg, parent_values);
            let Some((values, outer)) = report_element(around, node, tokens, env, report, insets)
            else {
                return;
            };
            let in_svg = in_svg || node["tag"] == "svg";
            let replaced = shared::replaced_element::replaces(node);
            for child in drawn_children(node).filter(|_| !replaced) {
                collect_report_node(in_svg, child, &values, tokens, env, report, insets).await;
            }
            shared::leave_transform(outer);
        } else {
            let children = node.get("children").and_then(Value::as_array);
            for child in children.into_iter().flatten() {
                collect_report_node(in_svg, child, parent_values, tokens, env, report, insets)
                    .await;
            }
        }
    })
}

/// A rest during which other reports can be made: what is around the element and in the
/// document is put aside.
async fn rest() {
    let (document, around) = (glyph_smoothing::leave_document(), shared::leave_placed());
    turn().await;
    glyph_smoothing::return_to(document);
    shared::leave_transform(around);
}

/// The issues of the element itself. Gives its computed values and what is around the element,
/// or nothing when its content is not reported.
fn report_element(
    (in_svg, parent_values): (bool, &BTreeMap<String, RValue>),
    node: &Value,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    report: &mut RenderReport,
    insets: &Insets<'_>,
) -> Option<(BTreeMap<String, RValue>, shared::Placed)> {
    let start = report.mark();
    // Layout resolves the units of fonts and query containers.
    let units = ElementUnits::Nominal;
    let placed = node["id"].as_str().and_then(|id| insets.get(id)).copied();
    let computed = compute_wanted_style(node, parent_values, tokens, env, units, &|_| true, placed);
    if node.get("tag").and_then(Value::as_str)
        == Some(dui_core::source_model::GENERATED_FIRST_LINE_TAG)
    {
        report_first_line(computed, report);
        return None;
    }
    if let Some(item) = shared::content_limits::issue(node) {
        report.push(item);
    }
    if let Some(item) = shared::content_limits::formula(node, parent_values, env) {
        report.push(item);
    }
    for (name, reason) in shared::drawing::issues(node) {
        report.push(issue("drawing", &name, reason, true));
    }
    if let Some(item) = symbol::issue(node, &computed.values, env) {
        report.push(item);
    }
    if let Some(item) = group_opacity::issue(node, &computed.values) {
        report.push(item);
    }
    if let Some(item) = shared::box_shadow::issue(&computed.values) {
        report.push(item);
    }
    for item in &computed.issues {
        if shared::font_values::layout_resolves(node, &item.property)
            || shared::marker_image::drawn_by_marker(&item.property)
            || svg_files::is_outline_attribute(node, &item.property)
        {
            continue;
        }
        report.push(item.clone());
    }
    report_list_marker(node, &computed.values, tokens, env, report);
    // The painter draws some features directly, outside Div's style API.
    let unrenderable = style_issues::style_issues(&computed.values, env);
    let in_drawing = in_svg;
    let in_svg = in_svg || node["tag"] == "svg";
    if !in_drawing && node["tag"] == "svg" {
        inline_svg::report(node, env, report);
    }
    let vector = in_svg.then(|| {
        let style = shared::vector_values::style(node, &computed, tokens, env, units, !in_drawing);
        serde_json::json!({"tag": node["tag"], "style": style})
    });
    for item in unrenderable {
        let place = StylePlace {
            in_svg,
            in_drawing,
            node,
            vector: vector.as_ref(),
        };
        report_style_issue(&place, &computed, item, env, report);
    }
    if shared::control_text::is_password(node)
        && computed.declared.contains("textMask")
        && matches!(computed.values.get("textMask"), Some(RValue::Keyword(mask)) if mask == "none")
    {
        report.push(unsupported("textMask", text_limits::PASSWORD));
    }
    // Paint transforms of ancestors reach this element's paint too.
    let outer = shared::enter_transform(&computed.values, env, report);
    report.settle_element(start);
    Some((computed.values, outer))
}

/// CSS Pseudo-Elements 4 §2.2: the first-line style changes only the first line. The
/// painter draws its colour there; everything else would change the line layout, which
/// dui-layout does not do for the first line.
fn report_first_line(computed: ComputedStyle, report: &mut RenderReport) {
    for property in &computed.declared {
        // The `background` shorthand resets the clip to its initial value.
        let initial_clip = property == "backgroundClip"
            && matches!(computed.values.get("backgroundClip"),
                Some(RValue::Keyword(clip)) if clip == "border-box");
        if property != "color" && !initial_clip {
            report.push(unsupported(
                property,
                "dui-layout lays out the first line with the element's own style; only the first-line color is drawn",
            ));
        }
    }
    // A value that did not resolve, the colour included, is not drawn.
    for item in computed.issues {
        report.push(item);
    }
}

/// Where a style issue was found, for deciding whether the painter draws it anyway.
struct StylePlace<'a> {
    in_svg: bool,
    in_drawing: bool,
    node: &'a Value,
    vector: Option<&'a Value>,
}

/// Reports one style the box painter cannot draw, unless another part of the painter draws
/// it, explains it, or an ancestor already reported it.
fn report_style_issue(
    place: &StylePlace<'_>,
    computed: &ComputedStyle,
    item: RenderIssue,
    env: &RenderEnv,
    report: &mut RenderReport,
) {
    let StylePlace {
        in_svg,
        in_drawing,
        node,
        vector,
    } = *place;
    // Inside a drawing, not its root: the SVG serializer draws the transform and
    // reports what it cannot draw.
    if in_drawing && inline_svg::transform_property(&item.property) {
        return;
    }
    // Group effects the shared painter draws itself, or explains why it cannot.
    match effects::support(node, &computed.values, &item.property, env) {
        Some(Ok(())) => return,
        Some(Err(reason)) => {
            report.push(RenderIssue {
                reason: reason.to_owned(),
                ..item
            });
            return;
        }
        None => {}
    }
    match shared::support(&computed.values, &item.property, env) {
        Some(Ok(())) => return,
        Some(Err(reason)) => {
            report.push(RenderIssue {
                reason: reason.to_owned(),
                ..item
            });
            return;
        }
        None => {}
    }
    // The element that declares an inherited style reports it once. A vector style
    // from outside a drawing does nothing before it reaches the drawing.
    let vector_style = shared::vector_values::INHERITED.contains(&item.property.as_str());
    let repeated = (simple_inherited(&item.property) || vector_style)
        && !(vector_style && in_svg && !in_drawing)
        && (!computed.declared.contains(item.property.as_str())
            || svg_files::is_inherited_copy(node, &item.property));
    if !(repeated
        || shared::paints_property(&computed.values, &item.property)
        || vector_style_handled(vector.unwrap_or(node), &item.property, in_svg, env))
    {
        report.push(item);
    }
}

pub(crate) fn unproven_root_font_issue() -> RenderIssue {
    issue(
        "rootFontSize",
        "document root font size",
        "Document root font size is unproven; using the visible 16px fallback",
        false,
    )
}

pub(crate) fn unproven_color_scheme_issue() -> RenderIssue {
    issue(
        "colorScheme",
        "document color scheme",
        "Document color scheme is unproven; using the visible light fallback",
        false,
    )
}

/// What the painter cannot draw, or draws only in part, in `model`.
pub fn analyze_model(model: &Value, env: &RenderEnv) -> RenderReport {
    let env = render_env_for_model(model, env);
    finish(report_in_turns(model, &env, true, None))
}

/// The same in turns. A model that is settled already does not `settle`.
pub(crate) async fn report_in_turns(
    model: &Value,
    env: &RenderEnv,
    settles: bool,
    layout: Option<(&dui_layout::BoxTree, &dui_layout::ResolvedInsets)>,
) -> RenderReport {
    let settled = settles.then(|| settled::settled(model)).flatten();
    turn().await;
    let own_env = settled
        .as_ref()
        .map(|model| render_env_for_model(model, env));
    let (model, env) = (
        settled.as_ref().unwrap_or(model),
        own_env.as_ref().unwrap_or(env),
    );
    let mut report = RenderReport::default();
    let tokens = collect_tokens(model);
    if expanded_root_font_size(model).is_none() {
        report.push(unproven_root_font_issue());
    }
    if env.color_scheme_unproven {
        report.push(unproven_color_scheme_issue());
    }
    turn().await;
    glyph_smoothing::enter_document(model_root(model));
    if let Some(root) = model_root(model) {
        rest().await;
        let document_values = document_inherited_values(model, &tokens, env);
        let insets = resolved_insets(layout, env);
        collect_report_node(
            false,
            root,
            &document_values,
            &tokens,
            env,
            &mut report,
            &insets,
        )
        .await;
        rest().await;
        inline_svg::page_references::report(root, &mut report);
    }
    glyph_smoothing::leave_document();
    report
}

#[cfg(test)]
mod inset_tests;
#[cfg(test)]
mod tests;
