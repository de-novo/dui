//! What a generated box holds: text, counters, quotes and images.

use super::plain_element;
use crate::cascade::candidates::Candidates;
use crate::cascade::counters::{Counters, Inputs};
use crate::cascade::element_ctx::ElementCascadeCtx;
use crate::cascade::element_tree::ElementRecord;
use crate::cascade::element_tree::ElementTree;
use crate::cascade::evidence::Decision;
use crate::cascade::evidence::Tri;
use crate::cascade::generated_tags::{TAGS, is_generated, typographic_tag};
use crate::cascade::substitution::property_text;
use crate::cascade::value_text::raw_text;
use crate::cascade::{custom_properties, rule_lookup};
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

enum BoxContent {
    None,
    Text(String, Option<sm::Location>),
    /// Text and `url()` images in order (CSS Generated Content 3 §1.1).
    Pieces(Vec<Piece>, Option<sm::Location>),
    Unproven {
        text: String,
        reason: String,
        location: Option<sm::Location>,
    },
}

enum Piece {
    Text(String),
    Image(sm::FillImageReference),
}

/// An anonymous replaced box for a `url()` image of generated content. It is an `img`
/// element, so the image resource evidence, replaced-element sizing from the natural
/// size, and image painting apply to it unchanged; an image whose size is not proven
/// leaves the box unresolved in layout.
fn image_box(
    generated: &sm::Element,
    index: usize,
    reference: &sm::FillImageReference,
) -> sm::Node {
    let literal = |value: &str| sm::Expr::Literal {
        value: value.into(),
    };
    let mut props = BTreeMap::new();
    match reference {
        sm::FillImageReference::Project { path } => {
            props.insert("src".to_owned(), literal(path));
        }
        sm::FillImageReference::Asset { asset, .. } => {
            props.insert("assetSrc".to_owned(), literal(asset));
        }
        sm::FillImageReference::External { url } => {
            props.insert("src".to_owned(), literal(url));
        }
    }
    props.insert("alt".to_owned(), literal(""));
    let id = format!("{}/image-{index}", generated.id);
    let location = generated.location.clone();
    sm::Node::Element(sm::Element {
        props,
        ..plain_element(id, "img", location, Vec::new())
    })
}

/// Compute `content` for every candidate box, fill in its text and drop boxes that do
/// not exist. A winner that is not proven stays on the originating element as an
/// unresolved `content` value, so the missing box is visible instead of silent.
pub(in super::super) fn resolve_content(
    root: &mut sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
) -> Inputs {
    let ctx = ElementCascadeCtx {
        table,
        tree,
        element: 0,
        viewport,
        color_scheme: scheme,
    };
    let mut counters = Counters::new(table);
    resolve_node(root, ctx, &mut counters, Tri::Yes);
    counters.inputs
}

/// Whether an element has a box of its own, and whether its contents can have boxes.
/// `display: contents` removes only its own.
pub(super) fn boxes(ctx: ElementCascadeCtx<'_>, parent: Tri) -> (Tri, Tri) {
    if parent == Tri::No {
        return (Tri::No, Tri::No);
    }
    match property_text(ctx, "display") {
        Ok(None) => (parent, parent),
        Ok(Some(display)) => match display.trim().to_ascii_lowercase().as_str() {
            "none" => (Tri::No, Tri::No),
            "contents" => (Tri::No, parent),
            _ => (parent, parent),
        },
        Err(_) => (Tri::Maybe, Tri::Maybe),
    }
}

fn resolve_node(
    node: &mut sm::Node,
    ctx: ElementCascadeCtx<'_>,
    counters: &mut Counters,
    parent_rendered: Tri,
) {
    let sm::Node::Element(host) = node else {
        for child in node.children_mut() {
            resolve_node(child, ctx, counters, parent_rendered);
        }
        return;
    };
    let mut rendered = parent_rendered;
    if let Some(&element) = ctx.tree.by_id.get(&host.id) {
        let ctx = ElementCascadeCtx { element, ..ctx };
        let (own, contents) = boxes(ctx, parent_rendered);
        rendered = contents;
        counters.enter(ctx, &host.unmodeled_style, own);
    }
    let mut unproven = Vec::new();
    host.children.retain_mut(|child| {
        let generated = match child {
            // A typographic box has no content; its style decides later whether it exists.
            sm::Node::Element(generated) if typographic_tag(&generated.tag) => return true,
            sm::Node::Element(generated) if is_generated(&generated.tag) => generated,
            _ => {
                resolve_node(child, ctx, counters, rendered);
                return true;
            }
        };
        let content = ctx
            .tree
            .by_id
            .get(&generated.id)
            .map_or(BoxContent::None, |&element| {
                let ctx = ElementCascadeCtx { element, ..ctx };
                box_content(ctx, counters, rendered)
            });
        match content {
            BoxContent::None => false,
            BoxContent::Text(text, location) => {
                let location = location.unwrap_or_else(|| generated.location.clone());
                generated.location = location.clone();
                if !text.is_empty() {
                    generated.children.push(sm::Node::Text(sm::Text {
                        id: format!("{}/text", generated.id),
                        parts: vec![sm::Expr::Literal { value: text.into() }],
                        location,
                    }));
                }
                true
            }
            BoxContent::Pieces(pieces, location) => {
                let location = location.unwrap_or_else(|| generated.location.clone());
                generated.location = location.clone();
                for (index, piece) in pieces.iter().enumerate() {
                    let node = match piece {
                        Piece::Text(text) => sm::Node::Text(sm::Text {
                            id: format!("{}/text-{index}", generated.id),
                            parts: vec![sm::Expr::Literal {
                                value: text.as_str().into(),
                            }],
                            location: location.clone(),
                        }),
                        Piece::Image(reference) => image_box(generated, index, reference),
                    };
                    generated.children.push(node);
                }
                true
            }
            BoxContent::Unproven {
                text,
                reason,
                location,
            } => {
                counters.content_unproven();
                let pseudo = generated.tag.trim_start_matches("dui:");
                unproven.push(sm::UnresolvedStyle {
                    css_property: Some("content".into()),
                    syntax: sm::StyleSyntax::Stylesheet,
                    text,
                    reason: format!("::{pseudo} box is not drawn: {reason}"),
                    location: location.unwrap_or_else(|| generated.location.clone()),
                });
                false
            }
        }
    });
    host.unresolved_style.extend(unproven);
}

// If the pseudo-element might not exist, its counter operations cannot
// be assumed either to have run or to have been skipped.
fn uncertain_box(ctx: ElementCascadeCtx<'_>, counters: &mut Counters, parent: Tri) {
    if boxes(ctx, parent).0 != Tri::No {
        counters.enter(ctx, &[], Tri::Maybe);
    }
}

fn box_content(
    ctx: ElementCascadeCtx<'_>,
    counters: &mut Counters,
    host_rendered: Tri,
) -> BoxContent {
    let rule_ids = rule_lookup::exact_rule_ids(ctx.table, ctx.tree.table_identity, "content");
    let decision = ctx.decide_simple(Candidates::interned(
        &rule_ids,
        &rule_lookup::singleton_cached("content"),
    ));
    let (value, from) = match decision {
        Decision::Absent => {
            return default_content(ctx, counters, host_rendered);
        }
        Decision::Unresolved {
            reason,
            winner_from,
            ..
        } => {
            uncertain_box(ctx, counters, host_rendered);
            return BoxContent::Unproven {
                text: winner_from
                    .as_ref()
                    .map_or_else(|| "content".to_owned(), |from| from.text.clone()),
                reason,
                location: winner_from.map(|from| from.location),
            };
        }
        Decision::Winner { value, from, .. } => (value, from),
    };
    let unproven = |reason: String| BoxContent::Unproven {
        text: from.text.clone(),
        reason,
        location: Some(from.location.clone()),
    };
    let Some(raw) = raw_text(&value) else {
        return unproven("the content value is not text".into());
    };
    let substituted = if custom_properties::find_var_call(raw).is_some() {
        match custom_properties::substitute_vars(raw, ctx, &mut BTreeSet::new(), 0) {
            custom_properties::Substitution::Value { text, .. } => text,
            // Invalid at computed-value time: `content` falls back to its initial
            // `normal`, which generates no box (CSS Variables 1 §3.3).
            custom_properties::Substitution::Invalid => return BoxContent::None,
            custom_properties::Substitution::Unknown => {
                uncertain_box(ctx, counters, host_rendered);
                return unproven("a custom property in content is not proven".into());
            }
        }
    } else {
        raw.to_owned()
    };
    let items = match dui_css::content::parse(&substituted) {
        Ok(dui_css::content::Content::None) => return BoxContent::None,
        Ok(dui_css::content::Content::Items(items)) => items,
        Err(reason) => return unproven(reason),
    };
    let host = ctx
        .tree
        .element(ctx.element)
        .parent
        .map(|parent| ctx.tree.element(parent));
    let (own, contents) = boxes(ctx, host_rendered);
    counters.enter(ctx, &[], own);
    let mut pieces = match content_pieces(items, ctx, host, counters, contents == Tri::Yes) {
        Ok(pieces) => pieces,
        Err(reason) => return unproven(reason),
    };
    match pieces.as_mut_slice() {
        [] => BoxContent::Text(String::new(), Some(from.location)),
        [Piece::Text(text)] => BoxContent::Text(std::mem::take(text), Some(from.location)),
        _ => BoxContent::Pieces(pieces, Some(from.location)),
    }
}

/// The text and images of the content in order, neighbouring text joined, or why one of them
/// is not proven.
fn content_pieces(
    items: Vec<dui_css::content::Item>,
    ctx: ElementCascadeCtx<'_>,
    host: Option<&ElementRecord>,
    counters: &mut Counters,
    visible: bool,
) -> Result<Vec<Piece>, String> {
    let mut pieces = Vec::new();
    for item in items {
        let part = match item {
            dui_css::content::Item::Text(part) => part,
            dui_css::content::Item::Url(component) => {
                let Some(sm::FillPaint::Image { reference, .. }) =
                    dui_css::fill::parse_image_paint(&component)
                else {
                    return Err(format!("{component} is not a proven image"));
                };
                pieces.push(Piece::Image(reference));
                continue;
            }
            dui_css::content::Item::Attribute { name, fallback } => {
                let host = host.ok_or("the originating element is missing")?;
                match host.attrs.get(&name) {
                    Some(value) => value.clone(),
                    None if host.attrs_open || host.unknown_attrs.contains(&name) => {
                        return Err(format!("attribute {name} is not proven"));
                    }
                    None => fallback.unwrap_or_default(),
                }
            }
            dui_css::content::Item::Counter { name, style } => {
                counters.text(ctx, &name, None, &style, visible)?
            }
            dui_css::content::Item::Counters {
                name,
                separator,
                style,
            } => counters.text(ctx, &name, Some(&separator), &style, visible)?,
            dui_css::content::Item::Quote { open, drawn } => counters.quote(ctx, open, drawn)?,
            dui_css::content::Item::Unsupported(what) => {
                return Err(format!("{what} content is not modeled"));
            }
        };
        let part = part.replace('\0', "\u{fffd}");
        match pieces.last_mut() {
            _ if part.is_empty() => {}
            Some(Piece::Text(text)) => text.push_str(&part),
            Some(Piece::Image(_)) | None => pieces.push(Piece::Text(part)),
        }
    }
    Ok(pieces)
}

/// Without an author rule only `q` has generated content: `q::before { content: open-quote }`
/// and `q::after { content: close-quote }` (HTML §15.3.4).
fn default_content(
    ctx: ElementCascadeCtx<'_>,
    counters: &mut Counters,
    host_rendered: Tri,
) -> BoxContent {
    let record = ctx.tree.element(ctx.element);
    let host = record.parent.map(|parent| ctx.tree.element(parent));
    if !host.is_some_and(quotes_itself) {
        return BoxContent::None;
    }
    counters.enter(ctx, &[], boxes(ctx, host_rendered).0);
    match counters.quote(ctx, record.tag == TAGS[0], true) {
        Ok(text) => BoxContent::Text(text, None),
        Err(reason) => BoxContent::Unproven {
            text: "content".to_owned(),
            reason,
            location: None,
        },
    }
}

pub(super) fn quotes_itself(record: &ElementRecord) -> bool {
    record.tag == "q" && !record.namespace.is_svg()
}

/// Whether the document has an element that generates a box without any author rule.
pub(super) fn default_boxes(node: &sm::Node) -> bool {
    matches!(node, sm::Node::Element(element) if element.tag == "q")
        || node.children().into_iter().any(default_boxes)
}
