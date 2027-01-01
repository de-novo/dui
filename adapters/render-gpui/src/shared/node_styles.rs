//! Computes the paint styles of all nodes and collects them in the paint context.

use super::{
    broken_image, clip_path,
    context::{SharedPaintContext, is_image},
    controls::{is_control_tag, restyling},
    first_line, media_controls,
    node_table::without_origins,
    paint_units::ElementUnits,
    placeholder, style_table,
    style_values::{Values, color_value, number},
    text_font, vector_values,
};
use crate::{
    ComputedStyle, RenderEnv, apply_ua_defaults, compute_style_in, decoration::DecoratingBox,
    resolve_style_value, top_layer::Opacity,
};
use dui_core::source_model::{self as sm};
use dui_layout::{
    LengthUnitsById,
    drawing_text::DrawingTextLayouts,
    turns::{finish, turn},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    pin::Pin,
    rc::Rc,
    sync::Arc,
};

/// What painting and inspecting an element needs, and what ties a link to it.
pub(super) fn paint_node(node: &Value) -> Value {
    let mut kept = painted_part(node);
    if let Some(address) = crate::viewer::links::own_address(node) {
        kept["address"] = address.into();
    }
    if let Some(id) = crate::string_prop(node, "id") {
        kept["domId"] = id.into();
    }
    kept
}

// Most boxes only need the tag for painting and the location for inspection.
// Cloning every ancestor's children here retains overlapping copies of the tree.
fn painted_part(node: &Value) -> Value {
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    if tag == "video"
        && let Some(poster) = node.pointer("/props/poster")
    {
        // The poster is the picture of a video that does not play.
        let mut shown = node.clone();
        shown["props"]["src"] = poster.clone();
        return shown;
    }
    if is_image(node) || media_controls::has_panel(node) {
        return node.clone();
    }
    if is_control_tag(tag) {
        return control_node(node);
    }
    // The marker carries the image of a `list-style-image` marker.
    // A drawing around its element's content is painted by the element's id.
    let drawn: &[&str] = match node.get("drawing") {
        Some(_) => &["id", "drawing"],
        None => &[],
    };
    let mut kept: serde_json::Map<_, _> =
        ["tag", "location", "marker", "particles", "embeddedDocument"]
            .iter()
            .chain(drawn)
            .filter_map(|key| {
                node.get(*key)
                    .map(|value| ((*key).to_owned(), value.clone()))
            })
            .collect();
    if tag == "fieldset" {
        // A disabled fieldset disables its controls, but not those of its first legend.
        let legend = crate::drawn_children(node)
            .find(|child| child.get("tag").and_then(Value::as_str) == Some("legend"));
        kept.insert("legend".into(), json_id(legend));
        if let Some(props) = node.get("props") {
            kept.insert("props".into(), props.clone());
        }
    }
    Value::Object(kept)
}

/// A control with the text and the options inside it. The elements in it are painted from their
/// own entries, so their styles are left out: on a page of buttons they were most of what a
/// picture held. Of its own styles a control asks only whether one takes its native look away
/// ([`restyling`]), so the first that does stands for all.
fn control_node(node: &Value) -> Value {
    let mut kept = unstyled(node);
    if let Some(property) = restyling(node) {
        kept["style"] = json!([{ "property": property }]);
    }
    kept
}

/// A control and what is in it, without styles and without what says where its values come
/// from.
fn unstyled(node: &Value) -> Value {
    let Value::Object(fields) = node else {
        return node.clone();
    };
    let own = fields
        .iter()
        .filter(|(name, _)| !matches!(name.as_str(), "style" | "children" | "generatedBoxes"));
    let mut kept = without_origins(own);
    if let Some(Value::Array(children)) = fields.get("children") {
        kept.insert("children".into(), children.iter().map(content).collect());
    }
    if let Some(Value::Object(boxes)) = fields.get("generatedBoxes") {
        let boxes = boxes.iter();
        let boxes = boxes.map(|(side, node)| (side.clone(), content(node)));
        kept.insert("generatedBoxes".into(), Value::Object(boxes.collect()));
    }
    Value::Object(kept)
}

/// What is in a control, for its text and its options. A drawing without text has neither.
fn content(node: &Value) -> Value {
    if node["tag"] == "svg" && crate::descendant_text(node).is_ok_and(|text| text.is_empty()) {
        return json!({ "kind": "element", "tag": "svg", "id": node["id"] });
    }
    let mut kept = unstyled(node);
    if let Some(fields) = kept.as_object_mut() {
        fields.retain(|name, _| !matches!(name.as_str(), "location" | "unresolvedStyle"));
    }
    kept
}

fn json_id(node: Option<&Value>) -> Value {
    node.and_then(|node| node.get("id"))
        .cloned()
        .unwrap_or(Value::Null)
}

fn collect_parents(child: &Value, parent: &str, context: &mut SharedPaintContext) {
    if let Some(id) = child.get("id").and_then(Value::as_str) {
        context.parents.insert(id.to_owned(), parent.to_owned());
    }
    if child.get("kind").and_then(Value::as_str) == Some("fragment") {
        for child in child
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            collect_parents(child, parent, context);
        }
    }
}

/// `node` with its generated boxes attached (`Node::attach_generated_boxes`), the tree
/// layout draws, or `None` when it is not a source model node.
fn attached_first_letter(node: &Value) -> Option<Value> {
    let mut node: sm::Node = serde_json::from_value(node.clone()).ok()?;
    node.attach_generated_boxes();
    serde_json::to_value(node).ok()
}

/// The tree with the markers of a text system's lists in it (`Node::attach_list_markers`),
/// as layout draws it, or `None` when it has none.
fn with_list_markers(root: &Value) -> Option<Value> {
    let formatted = crate::model_nodes::declares(root, "listMarkerFormat");
    let mut root: sm::Node = formatted
        .then(|| serde_json::from_value(root.clone()).ok())
        .flatten()?;
    root.attach_list_markers();
    serde_json::to_value(root).ok()
}

/// What a node gets from the nodes around it.
#[derive(Clone, Copy)]
struct Inherited<'a> {
    opacity: Opacity,
    values: &'a Arc<Values>,
    decorations: &'a [Rc<DecoratingBox>],
}

/// What the values of every node of the tree resolve against.
#[derive(Clone, Copy)]
struct Document<'a> {
    tokens: &'a BTreeMap<String, Value>,
    env: &'a RenderEnv,
}

/// Collects a node and what is in it, in turns.
fn collect_shared_styles<'a>(
    node: &'a Value,
    inherited: Inherited<'a>,
    document: Document<'a>,
    context: &'a mut SharedPaintContext,
) -> Pin<Box<dyn Future<Output = ()> + 'a>> {
    Box::pin(async move {
        turn().await;
        // The first letter sits inside the element that holds the first text, as layout puts
        // it, and inherits colour, opacity and decorations from there (CSS Pseudo 4 §2.3).
        if node.pointer("/generatedBoxes/firstLetter").is_some()
            && let Some(attached) = attached_first_letter(node)
        {
            return collect_shared_styles(&attached, inherited, document, context).await;
        }
        match node.get("kind").and_then(Value::as_str).unwrap_or_default() {
            "element" | "layer" => collect_element(node, inherited, document, context).await,
            "text" | "placeholder" => collect_leaf(node, inherited, context),
            "fragment" => {
                for child in node
                    .get("children")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    collect_shared_styles(child, inherited, document, context).await;
                }
            }
            _ => {}
        }
    })
}

fn collect_leaf(node: &Value, inherited: Inherited<'_>, context: &mut SharedPaintContext) {
    let Some(id) = node.get("id").and_then(Value::as_str) else {
        return;
    };
    if !context.effect_chain.is_empty() {
        let chain = context.effect_chain.clone();
        context.inline_effects.insert(id.to_owned(), chain);
    }
    context
        .opacities
        .insert(id.into(), inherited.opacity.parent);
    context
        .styles
        .insert(id.to_owned(), inherited.values.clone());
    if !inherited.decorations.is_empty() {
        context
            .decorations
            .insert(id.to_owned(), inherited.decorations.to_vec());
    }
    context.nodes.insert(id.to_owned(), paint_node(node));
}

fn element_units<'u>(units: &'u LengthUnitsById, node: &Value) -> ElementUnits<'u> {
    node.get("id")
        .and_then(Value::as_str)
        .and_then(|id| units.get(id))
        .map_or(ElementUnits::Unknown, ElementUnits::Layout)
}

async fn collect_element(
    node: &Value,
    inherited: Inherited<'_>,
    document: Document<'_>,
    context: &mut SharedPaintContext,
) {
    let Document { tokens, env } = document;
    let units = context.units.clone();
    let mut computed: ComputedStyle = compute_style_in(
        node,
        inherited.values,
        tokens,
        env,
        element_units(&units, node),
    );
    apply_ua_defaults(node, &mut computed);
    broken_image::cut_words(node, &mut computed.values);
    if !computed.values.contains_key("visibility")
        && let Some(visibility) = inherited.values.get("visibility")
    {
        computed
            .values
            .insert("visibility".into(), visibility.clone());
    }
    let clips = clip_path::clips(&computed.values).unwrap_or_default();
    let opacity = if clips.iter().any(always_empty) {
        0.
    } else {
        inherited.opacity.reaching(&computed.values)
    } * number(&computed.values, "opacity")
        .unwrap_or(1.)
        .clamp(0., 1.) as f32;
    let id = node.get("id").and_then(Value::as_str);
    let values = style_table::share(computed.values);
    if let Some(id) = id {
        if !clips.is_empty() {
            context.clips.insert(id.into(), clips);
        }
        record_colors(node, id, (&values, &computed.declared), context);
        record_marker_color(node, id, &values, document, context);
        record_boxes(node, id, &values, opacity, context);
        // The later steps of the context change only corner radii and first-line colours,
        // which the words of a placeholder do not have.
        let own = element_units(&units, node);
        if let Some(style) = placeholder::style(node, &values, tokens, env, own) {
            context.placeholders.insert(id.to_owned(), style);
        }
        // SVG painting walks the children of the drawing.
        if node["tag"] == "svg" {
            if env.executed
                && let Some(missing) = crate::inline_svg::missing_with_tokens(
                    node,
                    env,
                    tokens,
                    super::painter::hidden(&values),
                )
            {
                context.missing_drawings.insert(id.to_owned(), missing);
            }
            let drawing = vector_values::Drawing {
                tokens,
                env,
                units: &|node: &Value| element_units(&units, node),
            };
            context.keep_drawing(id, drawing.copy(node, inherited.values));
        } else {
            context.nodes.insert(id.to_owned(), paint_node(node));
        }
    }
    let decorations = crate::decoration::propagate(
        inherited.decorations,
        id.unwrap_or_default(),
        &values,
        node.get("tag")
            .and_then(Value::as_str)
            .is_some_and(is_control_tag),
    );
    let effect = id.filter(|_| crate::effects::glyph_effect(&values, env));
    if let Some(id) = effect {
        context.effect_chain.push(id.to_owned());
    }
    let handed_down = Inherited {
        opacity: inherited.opacity.inside(&values, opacity),
        values: &values,
        decorations: &decorations,
    };
    for child in crate::drawn_children(node) {
        if let Some(id) = id {
            collect_parents(child, id, context);
        }
        collect_shared_styles(child, handed_down, document, context).await;
    }
    if effect.is_some() {
        context.effect_chain.pop();
    }
}

/// Remember which elements have a colour of their own, and the colour of a first line.
fn record_colors(
    node: &Value,
    id: &str,
    (values, declared): (&Values, &BTreeSet<String>),
    context: &mut SharedPaintContext,
) {
    // The UA link colour is the element's own too: `::first-line` does not
    // recolour a link (Chrome 160 keeps it #0000ee).
    if crate::is_link(node) {
        context.declared_colors.insert(id.to_owned());
    }
    if !declared.contains("color") {
        return;
    }
    context.declared_colors.insert(id.to_owned());
    if node.get("tag").and_then(Value::as_str) == Some(sm::GENERATED_FIRST_LINE_TAG)
        && let Some(host) = context.parents.get(id).cloned()
        && let Some(color) = color_value(values, "color")
    {
        let entry = first_line::FirstLine {
            color,
            host: host.clone(),
        };
        context.first_line_colors.insert(host, entry);
    }
}

fn record_marker_color(
    node: &Value,
    id: &str,
    values: &Values,
    Document { tokens, env }: Document<'_>,
    context: &mut SharedPaintContext,
) {
    let Some(color) = node.get("marker").and_then(|marker| marker.get("color")) else {
        return;
    };
    match resolve_style_value(
        color,
        "color",
        values,
        tokens,
        env,
        env.root_font_size,
        env.width,
        0,
    ) {
        Ok(crate::RValue::Color(color)) => {
            context.marker_color_overrides.insert(id.to_owned(), color);
        }
        Ok(crate::RValue::Keyword(keyword)) if keyword.eq_ignore_ascii_case("currentcolor") => {}
        _ => {
            context.unresolved_marker_colors.insert(id.to_owned());
        }
    }
}

/// The styles of the element and of the boxes that layout makes inside it.
fn record_boxes(
    node: &Value,
    id: &str,
    values: &Arc<Values>,
    opacity: f32,
    context: &mut SharedPaintContext,
) {
    context.opacities.insert(id.into(), opacity);
    context.styles.insert(id.to_owned(), values.clone());
    // Attaching the boxes moves the first letter into a text child named after
    // the box (`Node::attach_generated_boxes`); an unattached model has none.
    if node.get("tag").and_then(Value::as_str) == Some(sm::GENERATED_FIRST_LETTER_TAG) {
        let text = format!("{id}/text");
        context.opacities.insert(text.clone(), opacity);
        context.parents.insert(text.clone(), id.to_owned());
        context.styles.insert(text, values.clone());
    }
    if node["tag"] == "fieldset" {
        let content = dui_layout::fieldset_content_id(id);
        let handed_down = values
            .iter()
            .filter(|(name, _)| crate::is_inherited(name))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        let handed_down = style_table::share(handed_down);
        context.styles.insert(content.clone(), handed_down);
        context.opacities.insert(content.clone(), opacity);
        context.parents.insert(content, id.to_owned());
    }
}

pub fn shared_paint_context(model: &Value, env: &RenderEnv) -> Option<SharedPaintContext> {
    shared_component_paint_context(model, env, None)
}

pub fn shared_component_paint_context(
    model: &Value,
    env: &RenderEnv,
    component: Option<&str>,
) -> Option<SharedPaintContext> {
    paint_context(model, env, component, (Rc::default(), Rc::default()))
}

pub(super) fn paint_context(
    model: &Value,
    env: &RenderEnv,
    component: Option<&str>,
    (units, drawing_text): (Rc<LengthUnitsById>, Rc<DrawingTextLayouts>),
) -> Option<SharedPaintContext> {
    let settled = crate::settled::settled(model);
    let model = settled.as_ref().unwrap_or(model);
    finish(settled_paint_context(
        model,
        env,
        component,
        (units, drawing_text),
    ))
}

/// The same for a model that is settled already, in turns.
pub(super) async fn settled_paint_context(
    model: &Value,
    env: &RenderEnv,
    component: Option<&str>,
    (units, drawing_text): (Rc<LengthUnitsById>, Rc<DrawingTextLayouts>),
) -> Option<SharedPaintContext> {
    let tokens = crate::collect_tokens(model);
    let inherited = crate::document_inherited_values(model, &tokens, env);
    let root = model
        .get("components")
        .and_then(Value::as_array)
        .and_then(|components| {
            components
                .iter()
                .find(|entry| component.is_none_or(|id| entry["id"] == id))
        })
        .and_then(|component| component.get("root"))?;
    let marked = with_list_markers(root);
    let root = marked.as_ref().unwrap_or(root);
    let mut context = SharedPaintContext {
        web: text_font::is_web(model),
        units,
        drawing_text,
        ..Default::default()
    };
    collect_shared_styles(
        root,
        Inherited {
            opacity: Opacity::FULL,
            values: &Arc::new(inherited),
            decorations: &[],
        },
        Document {
            tokens: &tokens,
            env,
        },
        &mut context,
    )
    .await;
    Some(context)
}

// A flattened inline owner may have no independent box. Only propagate a clip
// through those owners when it is empty for every possible reference size.
fn always_empty(clip: &sm::ClipShapeClip) -> bool {
    use sm::{ClipShape, ClipShapeRectEdge::Length};
    match &clip.shape {
        ClipShape::Inset(shape) => {
            let closed = |a: &sm::LengthSum, b: &sm::LengthSum| {
                a.plus(b)
                    .single()
                    .is_some_and(|both| both.unit == sm::LengthUnit::Percent && both.value >= 100.0)
            };
            let i = &shape.inset;
            closed(&i.left, &i.right) || closed(&i.top, &i.bottom)
        }
        ClipShape::Rect(shape) => {
            let closed = |a: &sm::ClipShapeRectEdge, b: &sm::ClipShapeRectEdge| match (a, b) {
                (Length(start), Length(end)) => start
                    .plus(&end.clone().map(|value| -value))
                    .single()
                    .is_some_and(|past| past.value >= 0.0),
                _ => false,
            };
            let r = &shape.rect;
            closed(&r.left, &r.right) || closed(&r.top, &r.bottom)
        }
        ClipShape::Xywh(shape) => shape.xywh.width.is_zero() || shape.xywh.height.is_zero(),
        ClipShape::Box(_)
        | ClipShape::Circle(_)
        | ClipShape::Ellipse(_)
        | ClipShape::Polygon(_)
        | ClipShape::Path(_)
        | ClipShape::BoxPath(_)
        | ClipShape::Ray(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        always_empty, attached_first_letter, paint_node, shared_component_paint_context,
        shared_paint_context,
    };
    use crate::{
        RenderEnv,
        shared::{
            context::first_line_color,
            style_values::{color_value, keyword},
        },
    };
    use dui_core::source_model::{self as sm};
    use dui_layout::BoxNode;
    use serde_json::{Value, json};

    #[test]
    fn selected_component_clips_flattened_text_only_for_proven_empty_insets() {
        let inset = |percent| {
            let edge = json!({"value":percent,"unit":"percent"});
            json!({"kind":"clipShape","clips":[{"shape":{"inset":{"left":edge,"right":edge,"top":edge,"bottom":edge}}}]})
        };
        for (value, expected) in [
            (inset(50), 0.),
            (inset(49), 1.),
            (
                json!({"kind":"unresolved","text":"inset(50%)","reason":"unknown winner"}),
                1.,
            ),
        ] {
            let model = json!({"components":[{"id":"other","root":{"kind":"element","id":"other"}},
                {"id":"selected","root":{"kind":"element","id":"parent","children":[
                    {"kind":"element","id":"inline","style":[{"property":"clipShape","value":value}],
                    "children":[{"kind":"text","id":"leaf"}]},
                    {"kind":"text","id":"sibling"}]}}]});
            let context =
                shared_component_paint_context(&model, &RenderEnv::default(), Some("selected"))
                    .expect("selected");
            assert_eq!(context.opacities["leaf"], expected);
            assert_eq!(context.opacities["sibling"], 1.);
            assert!(context.nodes.get("other").is_none());
        }
    }

    #[test]
    fn a_drawn_shadow_tree_has_the_color_of_its_host() {
        let place = json!({"file":"a","line":1,"column":1,"start":0,"end":0});
        let leaf = |id: &str| {
            json!({"kind":"text","id":id,"location":place,
            "parts":[{"kind":"literal","value":"2 hours ago"}]})
        };
        let shadow = |sheets: Value| {
            json!({"version":1,"mode":"open","slotAssignment":"named","projection":"represented",
                "slots":[],"styleSheets":sheets,"children":[{"kind":"element","id":"span",
                "tag":"span","location":place,"children":[leaf("in the tree")]}]})
        };
        let context = |sheets: Value| {
            let red = json!({"kind":"color","value":"#ff0000"});
            let model = json!({"components":[{"root":{"kind":"element","id":"host",
                "tag":"relative-time","style":[{"property":"color","value":red}],
                "children":[leaf("light")],"shadowRoot":shadow(sheets)}}]});
            shared_paint_context(&model, &RenderEnv::default()).expect("context")
        };
        let drawn = context(json!([]));
        assert!(drawn.styles.get("light").is_none());
        let color = |id: &str| color_value(&drawn.styles[id], "color");
        assert!(color("host").is_some());
        assert_eq!(color("in the tree"), color("host"));
        let sheet = json!([{"kind":"adopted","status":"readable","cssText":""}]);
        assert!(context(sheet).styles.get("in the tree").is_none());
    }

    #[test]
    fn a_rect_clip_without_a_width_hides_a_flattened_owner() {
        let zero = json!({"value":0,"unit":"px"});
        let clip: sm::ClipShapeClip = serde_json::from_value(
            json!({"shape":{"rect":{"left":zero,"right":zero,"top":"auto","bottom":"auto"}}}),
        )
        .expect("rect");
        assert!(always_empty(&clip));
    }

    /// The text of the drawing `d`, as it is painted.
    fn painted_drawing(outer: Value, part: Value) -> String {
        let model = json!({"components":[{"root":{"kind":"element","id":"p","tag":"p","style":outer,
            "children":[{"kind":"element","id":"d","tag":"svg","children":[part]}]}}]});
        let env = RenderEnv::default();
        let context = shared_paint_context(&model, &env).expect("context");
        let text = crate::inline_svg::RootText::new();
        let whole = context.whole_drawing("d", &context.nodes["d"]);
        crate::serialized_inline_svg_in_box(&whole, None, &env, (None, text)).expect("text")
    }

    #[test]
    fn a_painted_drawing_keeps_an_authored_transform_that_has_no_type() {
        let turned = |source: &str| {
            let style = json!([{"property":"transform","value":{"kind":"unresolved",
                "text":"rotate(180 16 8)","reason":"test"},"from":{"syntax":"inline","text":source}}]);
            painted_drawing(
                json!([]),
                json!({"kind":"element","id":"r","tag":"rect","style":style,"props":{
                    "transform":{"kind":"literal","value":"rotate(180 16 8)"}}}),
            )
        };
        assert!(turned("transform:rotate(180 16 8);").contains("rotate(180 16 8)"));
        assert!(!turned("transform:rotate(var(--turn));").contains("rotate("));
    }

    #[test]
    fn painted_drawings_that_differ_in_an_inherited_color_differ() {
        let drawing = |color: &str| {
            painted_drawing(
                json!([{"property":"fillPaint","value":{"kind":"color","value":color}}]),
                json!({"kind":"element","id":"r","tag":"rect"}),
            )
        };
        assert_ne!(drawing("#ff0000"), drawing("#0000ff"));
    }

    #[test]
    fn the_first_line_colour_reaches_the_first_line_and_the_first_letter() {
        let color = |hex: &str| json!([{"property":"color","value":{"kind":"color","value":hex}}]);
        let model = json!({"components":[{"root":{"kind":"element","id":"p","tag":"p","children":[
            {"kind":"text","id":"t"},
            {"kind":"element","id":"own","tag":"span","style":color("#00ff00"),"children":[{"kind":"text","id":"u"}]}],
            "generatedBoxes":{
                "firstLetter":{"kind":"element","id":"p::first-letter","tag":"dui:first-letter","children":[]},
                "firstLine":{"kind":"element","id":"p::first-line","tag":"dui:first-line","style":color("#0000ff"),"children":[]}}}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        let node: BoxNode = serde_json::from_value(
            json!({"id":"p","kind":"element","x":0,"y":0,"width":100,"height":24}),
        )
        .expect("box");
        let fragment = |line: usize| -> dui_layout::TextLineFragment {
            serde_json::from_value(json!({"line":line,"text":"a","x":0,"y":0,"width":5,"height":12,
                "baseline":10,"style":{"font":{"family":"sans-serif","size":10,"weight":400,"italic":false,"letterSpacing":0,"wordSpacing":0},
                "whiteSpace":"normal","overflowWrap":"normal"}}))
            .expect("fragment")
        };
        let blue = color_value(&context.styles["p::first-line"], "color");
        assert!(blue.is_some());
        assert_eq!(first_line_color(&context, &node, &fragment(0), "t"), blue);
        assert_eq!(
            first_line_color(&context, &node, &fragment(0), "p::first-letter/text"),
            blue
        );
        // Not the second line, and not an element that declares its own colour.
        assert_eq!(first_line_color(&context, &node, &fragment(1), "t"), None);
        assert_eq!(first_line_color(&context, &node, &fragment(0), "u"), None);
    }

    #[test]
    fn the_first_letter_inherits_from_the_element_that_holds_the_text() {
        // Chrome 160: `<p><b style="color:blue;opacity:.3">Hello</b> x</p>` with
        // `p::first-letter{font-size:30px}` and `p::first-line{color:red}` paints a faded
        // blue H: the letter sits in the <b>, and the <b>'s colour beats the first line's.
        let at = json!({"file":"app.html","line":1,"column":1,"start":0,"end":0});
        let text = |id: &str, value: &str| json!({"kind":"text","id":id,"location":at,"parts":[{"kind":"literal","value":value}]});
        let declare = |property: &str, value: Value| {
            json!({"property":property,"value":value,
            "from":{"syntax":"inline","text":"","location":at}})
        };
        let bold = json!({"kind":"element","id":"b","tag":"b","location":at,
            "style":[declare("color", json!({"kind":"color","value":"#0000ff"})),
                declare("opacity", json!({"kind":"number","value":0.3}))],
            "children":[text("hello", "Hello")]});
        let letter = json!({"kind":"element","id":"p::first-letter","tag":sm::GENERATED_FIRST_LETTER_TAG,
            "location":at,"children":[]});
        let line = json!({"kind":"element","id":"p::first-line","tag":sm::GENERATED_FIRST_LINE_TAG,
            "location":at,"style":[declare("color", json!({"kind":"color","value":"#ff0000"}))],"children":[]});
        let host = json!({"kind":"element","id":"p","tag":"p","location":at,
            "children":[bold, text("x", " x")],
            "generatedBoxes":{"firstLetter":letter,"firstLine":line}});
        assert!(
            attached_first_letter(&host).is_some(),
            "a source model node"
        );
        let model = json!({"components":[{"root":host}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        let letter_text = "p::first-letter/text";
        assert_eq!(context.parents["p::first-letter"], "b");
        assert_eq!(
            color_value(&context.styles[letter_text], "color"),
            color_value(&context.styles["b"], "color")
        );
        assert!((context.opacities[letter_text] - 0.3).abs() < 1e-6);
        let node: BoxNode = serde_json::from_value(
            json!({"id":"p","kind":"element","x":0,"y":0,"width":100,"height":24}),
        )
        .expect("box");
        let fragment: dui_layout::TextLineFragment = serde_json::from_value(json!({"line":0,"text":"H","x":0,"y":0,"width":5,"height":12,
            "baseline":10,"style":{"font":{"family":"sans-serif","size":10,"weight":400,"italic":false,"letterSpacing":0,"wordSpacing":0},
            "whiteSpace":"normal","overflowWrap":"normal"}}))
        .expect("fragment");
        assert_eq!(
            first_line_color(&context, &node, &fragment, letter_text),
            None
        );
        assert!(first_line_color(&context, &node, &fragment, "x").is_some());
    }

    #[test]
    fn the_first_line_colour_does_not_recolour_a_link() {
        // Chrome 160: `p::first-line{color:red}` on `<p><a href=x>Link</a> after</p>` keeps
        // the link #0000ee and paints only ` after` red.
        let model = json!({"components":[{"root":{"kind":"element","id":"p","tag":"p","children":[
            {"kind":"element","id":"a","tag":"a","props":{"href":{"kind":"literal","value":"x"}},
                "children":[{"kind":"text","id":"link"}]},
            {"kind":"text","id":"after"}],
            "generatedBoxes":{"firstLine":{"kind":"element","id":"p::first-line","tag":"dui:first-line",
                "style":[{"property":"color","value":{"kind":"color","value":"#ff0000"}}],"children":[]}}}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        let node: BoxNode = serde_json::from_value(
            json!({"id":"p","kind":"element","x":0,"y":0,"width":100,"height":24}),
        )
        .expect("box");
        let fragment: dui_layout::TextLineFragment = serde_json::from_value(json!({"line":0,"text":"a","x":0,"y":0,"width":5,"height":12,
            "baseline":10,"style":{"font":{"family":"sans-serif","size":10,"weight":400,"italic":false,"letterSpacing":0,"wordSpacing":0},
            "whiteSpace":"normal","overflowWrap":"normal"}}))
        .expect("fragment");
        assert_eq!(first_line_color(&context, &node, &fragment, "link"), None);
        assert!(first_line_color(&context, &node, &fragment, "after").is_some());
    }

    #[test]
    fn text_visibility_inherits_but_descendants_can_restore_it() {
        let style = |v| json!([{"property":"visibility","value":{"kind":"keyword","value":v}}]);
        let model = json!({"components":[{"root":{"kind":"element","id":"parent","style":style("hidden"),"children":[
            {"kind":"element","id":"span","children":[{"kind":"text","id":"hidden"}]},
            {"kind":"element","id":"override","style":style("visible"),"children":[{"kind":"text","id":"shown"}]}]}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        assert_eq!(
            keyword(&context.styles["hidden"], "visibility"),
            Some("hidden")
        );
        assert_eq!(
            keyword(&context.styles["shown"], "visibility"),
            Some("visible")
        );
    }

    #[test]
    fn paint_cache_preserves_inspection_and_control_content_without_copying_ancestors() {
        let location = json!({"file":"app.tsx","line":7,"column":3});
        let leaf = json!({"kind":"text","id":"leaf","location":location});
        let select = json!({"kind":"element","id":"control","tag":"select","children":[leaf]});
        let svg = json!({"kind":"element","id":"icon","tag":"svg","children":[]});
        let model = json!({"components":[{"root":{"kind":"element","id":"parent","tag":"div",
            "location":location,"children":[select,svg]}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        assert_eq!(
            context.nodes["parent"],
            json!({"tag":"div","location":location})
        );
        assert_eq!(context.nodes["leaf"]["location"], location);
        // A control has the place of the text in it only in the entry of the text.
        let words = json!({"kind":"text","id":"leaf"});
        assert_eq!(
            context.nodes["control"],
            json!({"kind":"element","id":"control","tag":"select","children":[words]})
        );
        assert_eq!(context.whole_drawing("icon", &context.nodes["icon"]), svg);
    }

    #[test]
    fn a_control_keeps_its_content_without_the_styles_in_it() {
        let style = |syntax: &str| {
            json!([{"property":"boxShadow","from":{"syntax":syntax}},
                {"property":"backgroundColor","value":{"kind":"color","value":"#ff0000"},
                "from":{"syntax":syntax,"text":"background: red"}}])
        };
        let label = json!({"kind":"text","id":"label","parts":[{"kind":"literal","value":"Save"}]});
        let props = json!({"value":{"kind":"literal","value":"a"}});
        let button = |style: Value, inner: Value, before: Value| {
            json!({"kind":"element","id":"save","tag":"button","props":props,"style":style,
                "children":[inner],"generatedBoxes":{"before":before}})
        };
        let part =
            |id: &str| json!({"kind":"element","id":id,"tag":"b","props":props,"children":[label]});
        let styled = |id: &str| {
            let mut part = part(id);
            part["style"] = style("stylesheet");
            part
        };
        let kept = paint_node(&button(style("userAgent"), styled("in"), styled("before")));
        let mut native = button(Value::Null, part("in"), part("before"));
        native.as_object_mut().expect("a node").remove("style");
        assert_eq!(kept, native);
        // The first author style that takes the native look away stands for all of them.
        let kept_too = paint_node(&button(style("stylesheet"), styled("in"), styled("before")));
        let restyled = json!([{"property":"backgroundColor"}]);
        assert_eq!(kept_too, button(restyled, part("in"), part("before")));
        assert_eq!(crate::descendant_text(&kept), Ok("Save".to_owned()));
    }

    #[test]
    fn a_control_keeps_no_drawing_but_the_text_of_one() {
        let path = json!({"kind":"element","id":"p","tag":"path","props":{"d":"M0 0"}});
        let words = json!({"kind":"text","id":"t","parts":[{"kind":"literal","value":"7"}]});
        let button = |inner: &Value| {
            json!({"kind":"element","id":"b","tag":"button","children":[
                {"kind":"element","id":"s","tag":"svg","children":[inner]}]})
        };
        let kept = paint_node(&button(&path));
        let empty = json!([{"kind":"element","id":"s","tag":"svg"}]);
        assert_eq!(kept["children"], empty);
        assert_eq!(paint_node(&button(&words)), button(&words));
    }

    #[test]
    fn a_top_layer_box_and_its_content_drop_the_opacity_of_their_ancestors() {
        // Chrome 159: a shown popover inside an `opacity: .5` or `opacity: 0` wrapper is drawn
        // opaque; its red child reads (255, 0, 0).
        let faded = json!([{"property":"opacity","value":{"kind":"number","value":0.5}}]);
        let top = json!([{"property":"topLayer","value":{"kind":"keyword","value":"auto"}}]);
        let model = json!({"components":[{"root":{"kind":"element","id":"wrapper","style":faded,
        "children":[{"kind":"element","id":"pop","style":top,"children":[
            {"kind":"element","id":"child","children":[]},
            {"kind":"text","id":"leaf"}
        ]}]}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        assert_eq!(context.opacities["wrapper"], 0.5);
        for id in ["pop", "child", "leaf"] {
            assert_eq!(context.opacities[id], 1., "{id}");
        }
    }

    #[test]
    fn a_painted_box_has_the_opacity_of_the_box_that_holds_it() {
        // Compose 1.13 (`sharedNesting`): the overlay in a layout with half its opacity is half
        // transparent, whatever the opacity of the screen inside it.
        let style = |more: Value| {
            let mut style = vec![json!(
                {"property":"opacity","value":{"kind":"number","value":0.5}}
            )];
            style.extend(more.as_array().expect("a style").clone());
            style
        };
        let keyword = |property: &str| json!([{"property":property,"value":{"kind":"keyword","value":"painted"}}]);
        let child = json!({"kind":"element","id":"red","style":keyword("topLayer"),"children":[]});
        let part =
            json!({"kind":"element","id":"part","style":style(json!([])),"children":[child]});
        let model = json!({"components":[{"root":{"kind":"element","id":"layout",
            "style":style(keyword("topLayerScope")),"children":[part]}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        assert_eq!(
            ["layout", "part", "red"].map(|id| context.opacities[id]),
            [0.5, 0.25, 0.5]
        );
    }

    #[test]
    fn nested_opacity_follows_inline_owners_without_double_applying_text_styles() {
        let style = json!([{"property":"opacity","value":{"kind":"number","value":0.5}}]);
        let model = json!({"components":[{"root":{"kind":"element","id":"parent","style":style,
            "children":[{"kind":"element","id":"span","style":style,"children":[{"kind":"text","id":"leaf"}]}]}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        assert_eq!(context.opacities["parent"], 0.5);
        assert_eq!(context.opacities["span"], 0.25);
        assert_eq!(context.opacities["leaf"], 0.25);
    }

    #[test]
    fn inline_text_clips_and_filters_reach_the_text_their_block_paints() {
        let clip = json!([
            {"property":"backgroundClip","value":{"kind":"keyword","value":"text"}}
        ]);
        let grey = json!([{"property":"filter","value":{"kind":"filters",
            "operations":[{"kind":"grayscale","amount":1}]}}]);
        let model = json!({"components":[{"root":{"kind":"element","id":"h1","tag":"h1",
        "children":[
            {"kind":"text","id":"build","value":"Build "},
            {"kind":"element","id":"span","tag":"span","style":clip,"children":[
                {"kind":"element","id":"inner","tag":"b","style":grey,"children":[
                    {"kind":"text","id":"fast","value":"fast"}
                ]}
            ]}
        ]}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        assert_eq!(
            context.inline_effects.get("fast"),
            Some(&vec!["span".to_owned(), "inner".to_owned()])
        );
        assert!(!context.inline_effects.contains_key("build"));
        assert!(context.effect_chain.is_empty());
    }
}
