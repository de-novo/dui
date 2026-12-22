//! Generated content: `::before` and `::after` boxes and literal generated text, and the
//! `::first-letter` and `::first-line` boxes (CSS Pseudo-Elements 4 §2), which carry only a
//! style: attaching the boxes wraps the first letter, and readers apply the first-line style.
//!
//! While the cascade runs, a generated box is an element node inside its originating
//! element, so inheritance, `var()`, media and container conditions and every property
//! rule apply unchanged. It has no DOM position: selectors see neither a child nor a
//! sibling. `detach_boxes` moves it to `Element::generated_boxes` afterwards.
use super::counters::Counters;
use super::{
    ClassEvidence, ElementTree, Rank, Tri, Viewport, contribution, rank, rule_state_uncached, sm,
    subject_mismatch,
};
use dui_css::syntax::ContentQuoteUse as QuoteUse;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

const RULE_SUFFIX: &str = "::generated";
const TAGS: [&str; 4] = [
    sm::GENERATED_BEFORE_TAG,
    sm::GENERATED_AFTER_TAG,
    sm::GENERATED_FIRST_LETTER_TAG,
    sm::GENERATED_FIRST_LINE_TAG,
];
const NAMES: [&str; 4] = ["before", "after", "first-letter", "first-line"];

/// Whether the slot is a typographic box, which exists without `content`.
fn typographic(slot: usize) -> bool {
    slot >= 2
}

pub(super) fn is_generated(tag: &str) -> bool {
    TAGS.contains(&tag)
}

/// Whether `compound` cannot match an element with `tag` because exactly one of them is
/// a generated box. Not even `*` matches a pseudo-element (Selectors 4 §3.6.4).
pub(super) fn compound_excluded(compound: &sm::CssSelectorCompound, tag: &str) -> bool {
    let wanted = compound.tag.as_deref().filter(|tag| is_generated(tag));
    (wanted.is_some() || is_generated(tag)) && wanted != Some(tag)
}

/// The generated-box tag this rule's subject requires.
pub(super) fn subject_tag(rule: &sm::BuiltCssRule) -> Option<&'static str> {
    let subject = rule.selector_ast.compounds.last()?.tag.as_deref()?;
    TAGS.into_iter().find(|tag| *tag == subject)
}

fn typographic_tag(tag: &str) -> bool {
    TAGS.iter()
        .position(|known| *known == tag)
        .is_some_and(typographic)
}

pub(super) fn source_childless(element: &sm::Element) -> bool {
    element
        .children
        .iter()
        .all(|child| matches!(child, sm::Node::Element(child) if is_generated(&child.tag)))
}

/// `X::before` as the equivalent child-box rule `X > dui:before`, keeping the declared
/// specificity, order, layer and conditions.
fn child_box_rule(rule: &sm::BuiltCssRule) -> Option<sm::BuiltCssRule> {
    let subject = rule.selector_ast.compounds.last()?;
    let pseudo = subject.pseudo_classes.last()?;
    let slot = side(&pseudo.name)?;
    if pseudo.argument.is_some() {
        return None;
    }
    let mut out = rule.clone();
    out.selector_ast.compounds.last_mut()?.pseudo_classes.pop();
    if dui_css::rule_targets_pseudo_element(&out) {
        return None;
    }
    out.selector_ast.compounds.push(sm::CssSelectorCompound {
        tag: Some(TAGS[slot].to_owned()),
        ..Default::default()
    });
    out.selector_ast.combinators.push(sm::CssCombinator::Child);
    out.id.push_str(RULE_SUFFIX);
    Some(out)
}

fn declares_content(rule: &sm::BuiltCssRule) -> bool {
    rule.declarations
        .iter()
        .any(|declaration| declaration.css_property == "content")
}

/// Add the child-box form of every `::before` and `::after` rule. Returns whether a box can
/// exist: some rule declares `content`, or the document has default boxes. Otherwise the
/// table stays untouched.
pub(super) fn extend_table(table: &mut sm::BuiltCssCascade, root: &sm::Node) -> bool {
    let rules: Vec<_> = table.rules.iter().filter_map(child_box_rule).collect();
    let generates = rules
        .iter()
        .any(|rule| declares_content(rule) || subject_tag(rule).is_some_and(typographic_tag))
        || default_boxes(root);
    if generates {
        table.rules.extend(rules);
    }
    generates
}

/// Elements whose content is replaced or built by the engine generate no `::before` or
/// `::after` box (HTML §15.4). Checkboxes and radios do in Chromium and WebKit.
fn can_generate(record: &super::ElementRecord) -> bool {
    if record.svg_namespace || record.opaque_component || is_generated(&record.tag) {
        return false;
    }
    match record.tag.as_str() {
        "img" | "br" | "wbr" | "textarea" | "select" | "option" | "optgroup" | "video"
        | "audio" | "canvas" | "iframe" | "frame" | "object" | "embed" | "svg" | "math"
        | "meter" | "progress" | "script" | "style" | "template" | "noscript" | "head"
        | "title" | "meta" | "link" | "base" | "source" | "track" | "param" | "col"
        | "colgroup" | "area" | "map" | "slot" => false,
        "input" => record.attrs.get("type").is_some_and(|kind| {
            kind.eq_ignore_ascii_case("checkbox") || kind.eq_ignore_ascii_case("radio")
        }),
        _ => true,
    }
}

/// Insert an empty box for every side of every element that some `content` rule may
/// match. `resolve_content` later removes the ones whose content is `none` or unproven.
pub(super) fn insert_candidates(
    root: &mut sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
) -> bool {
    let mut index = [
        Index::default(),
        Index::default(),
        Index::default(),
        Index::default(),
    ];
    for (rule_index, rule) in table.rules.iter().enumerate() {
        let Some(slot) = rule
            .selector_ast
            .compounds
            .last()
            .and_then(|subject| subject.pseudo_classes.last())
            .and_then(|pseudo| side(&pseudo.name))
            .filter(|slot| typographic(*slot) || declares_content(rule))
        else {
            continue;
        };
        let candidate = Candidate {
            rule_index,
            owner: OnceCell::new(),
        };
        let subject = rule.selector_ast.compounds.last();
        match subject.and_then(|subject| subject.classes.first()) {
            Some(name) => index[slot].classes.entry(name).or_default().push(candidate),
            None => index[slot].common.push(candidate),
        }
    }
    let possible = |element: usize, index: &Index<'_>| {
        let record = tree.element(element);
        if quotes_itself(record) {
            return true;
        }
        let named: Vec<&Candidate> = match &record.classes {
            ClassEvidence::Closed(classes) => classes
                .iter()
                .filter_map(|name| index.classes.get(name.as_str()))
                .flatten()
                .collect(),
            ClassEvidence::Finite { .. } | ClassEvidence::PartiallyKnown(_) => {
                index.classes.values().flatten().collect()
            }
        };
        index.common.iter().chain(named).any(|candidate| {
            let rule = &table.rules[candidate.rule_index];
            if subject_mismatch(&rule.selector_ast, tree, element, 0) {
                return false;
            }
            candidate
                .owner
                .get_or_init(|| owner_rule(rule))
                .as_ref()
                .is_none_or(|owner| {
                    rule_state_uncached(
                        owner,
                        table.rules.len() + candidate.rule_index,
                        table,
                        tree,
                        element,
                        viewport,
                        scheme,
                    )
                    .0 != Tri::No
                })
        })
    };
    fn visit(
        node: &mut sm::Node,
        tree: &ElementTree,
        possible: &dyn Fn(usize, usize) -> bool,
    ) -> bool {
        let mut inserted = false;
        for child in node.children_mut() {
            inserted |= visit(child, tree, possible);
        }
        if let sm::Node::Element(host) = node
            && let Some(&element) = tree.by_id.get(&host.id)
            && can_generate(tree.element(element))
        {
            for slot in [0, 1, 2, 3] {
                if !possible(element, slot) {
                    continue;
                }
                let at = if slot == 0 { 0 } else { host.children.len() };
                host.children.insert(at, empty_box(host, slot));
                inserted = true;
            }
        }
        inserted
    }
    visit(root, tree, &|element, slot| possible(element, &index[slot]))
}

fn empty_box(host: &sm::Element, slot: usize) -> sm::Node {
    sm::Node::Element(sm::Element {
        id: format!("{}::{}", host.id, NAMES[slot]),
        tag: TAGS[slot].to_owned(),
        role: None,
        role_provenance: None,
        prop_sources: Vec::new(),
        module: None,
        package: None,
        props: BTreeMap::new(),
        class_evidence: None,
        style: Vec::new(),
        unresolved_style: Vec::new(),
        unmodeled_style: Vec::new(),
        generated_text: None,
        generated_boxes: None,
        marker: None,
        omitted_component_ancestors: Vec::new(),
        drawing: None,
        children: Vec::new(),
        shadow_root: None,
        location: host.location.clone(),
    })
}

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
    sm::Node::Element(sm::Element {
        id: format!("{}/image-{index}", generated.id),
        tag: "img".to_owned(),
        role: None,
        role_provenance: None,
        prop_sources: Vec::new(),
        module: None,
        package: None,
        props,
        class_evidence: None,
        style: Vec::new(),
        unresolved_style: Vec::new(),
        unmodeled_style: Vec::new(),
        generated_text: None,
        generated_boxes: None,
        marker: None,
        omitted_component_ancestors: Vec::new(),
        drawing: None,
        children: Vec::new(),
        shadow_root: None,
        location: generated.location.clone(),
    })
}

/// Compute `content` for every candidate box, fill in its text and drop boxes that do
/// not exist. A winner that is not proven stays on the originating element as an
/// unresolved `content` value, so the missing box is visible instead of silent.
pub(super) fn resolve_content(
    root: &mut sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
) {
    let ctx = super::ElementCascadeCtx {
        table,
        tree,
        element: 0,
        viewport,
        color_scheme: scheme,
    };
    resolve_node(root, ctx, &mut Counters::new(table), Tri::Yes);
}

/// Whether an element has a box of its own, and whether its contents can have boxes.
/// `display: contents` removes only its own.
fn boxes(ctx: super::ElementCascadeCtx<'_>, parent: Tri) -> (Tri, Tri) {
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
    ctx: super::ElementCascadeCtx<'_>,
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
        let ctx = super::ElementCascadeCtx { element, ..ctx };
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
                let ctx = super::ElementCascadeCtx { element, ..ctx };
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

/// The winning value text of a property on this element, with `var()` substituted. `None`
/// when nothing declares it.
pub(super) fn property_text(
    ctx: super::ElementCascadeCtx<'_>,
    property: &str,
) -> Result<Option<String>, String> {
    let rule_ids = super::exact_rule_ids(ctx.table, ctx.tree.table_identity, property);
    if rule_ids.is_empty() {
        return Ok(None);
    }
    let decision = super::decide_simple(
        ctx,
        &rule_ids,
        &super::singleton_cached(property),
        None,
        None,
        Some(rule_ids.identity),
    );
    let unproven = || format!("the {property} value is not proven");
    let value = match decision {
        super::Decision::Absent => return Ok(None),
        super::Decision::Unresolved { reason, .. } => return Err(reason),
        super::Decision::Winner { value, .. } => value,
    };
    let raw = raw_text(&value).ok_or_else(unproven)?;
    if super::find_var_call(raw).is_none() {
        return Ok(Some(raw.to_owned()));
    }
    match super::substitute_vars(raw, ctx, &mut BTreeSet::new(), 0) {
        super::Substitution::Value { text, .. } => Ok(Some(text)),
        super::Substitution::Invalid => Ok(Some("unset".to_owned())),
        super::Substitution::Unknown => Err(unproven()),
    }
}

fn box_content(
    ctx: super::ElementCascadeCtx<'_>,
    counters: &mut Counters,
    host_rendered: Tri,
) -> BoxContent {
    let rule_ids = super::exact_rule_ids(ctx.table, ctx.tree.table_identity, "content");
    let decision = super::decide_simple(
        ctx,
        &rule_ids,
        &super::singleton_cached("content"),
        None,
        None,
        Some(rule_ids.identity),
    );
    let (value, from) = match decision {
        super::Decision::Absent => return default_content(ctx, counters, host_rendered),
        super::Decision::Unresolved {
            reason,
            winner_from,
            ..
        } => {
            return BoxContent::Unproven {
                text: winner_from
                    .as_ref()
                    .map_or_else(|| "content".to_owned(), |from| from.text.clone()),
                reason,
                location: winner_from.map(|from| from.location),
            };
        }
        super::Decision::Winner { value, from, .. } => (value, from),
    };
    let unproven = |reason: String| BoxContent::Unproven {
        text: from.text.clone(),
        reason,
        location: Some(from.location.clone()),
    };
    let Some(raw) = raw_text(&value) else {
        return unproven("the content value is not text".into());
    };
    let substituted = if super::find_var_call(raw).is_some() {
        match super::substitute_vars(raw, ctx, &mut BTreeSet::new(), 0) {
            super::Substitution::Value { text, .. } => text,
            // Invalid at computed-value time: `content` falls back to its initial
            // `normal`, which generates no box (CSS Variables 1 §3.3).
            super::Substitution::Invalid => return BoxContent::None,
            super::Substitution::Unknown => {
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
    counters.enter(ctx, &[], boxes(ctx, host_rendered).0);
    let mut text = String::new();
    let mut pieces = Vec::new();
    for item in items {
        match item {
            dui_css::content::Item::Text(part) => text.push_str(&part),
            dui_css::content::Item::Url(component) => {
                match dui_css::fill::parse_image_paint(&component) {
                    Some(sm::FillPaint::Image { reference }) => {
                        if !text.is_empty() {
                            pieces.push(Piece::Text(std::mem::take(&mut text)));
                        }
                        pieces.push(Piece::Image(reference));
                    }
                    _ => return unproven(format!("{component} is not a proven image")),
                }
            }
            dui_css::content::Item::Attribute { name, fallback } => {
                let Some(host) = host else {
                    return unproven("the originating element is missing".into());
                };
                match host.attrs.get(&name) {
                    Some(value) => text.push_str(value),
                    None if host.attrs_open || host.unknown_attrs.contains(&name) => {
                        return unproven(format!("attribute {name} is not proven"));
                    }
                    None => text.push_str(fallback.as_deref().unwrap_or_default()),
                }
            }
            dui_css::content::Item::Counter { name, style } => {
                match counters.text(ctx, &name, None, &style) {
                    Ok(value) => text.push_str(&value),
                    Err(reason) => return unproven(reason),
                }
            }
            dui_css::content::Item::Counters {
                name,
                separator,
                style,
            } => match counters.text(ctx, &name, Some(&separator), &style) {
                Ok(value) => text.push_str(&value),
                Err(reason) => return unproven(reason),
            },
            dui_css::content::Item::Quote { open, drawn } => {
                match counters.quote(ctx, open, drawn) {
                    Ok(value) => text.push_str(&value),
                    Err(reason) => return unproven(reason),
                }
            }
            dui_css::content::Item::Unsupported(what) => {
                return unproven(format!("{what} content is not modeled"));
            }
        }
    }
    if text.contains('\0') {
        text = text.replace('\0', "\u{fffd}");
    }
    if pieces.is_empty() {
        return BoxContent::Text(text, Some(from.location));
    }
    if !text.is_empty() {
        pieces.push(Piece::Text(text));
    }
    for piece in &mut pieces {
        if let Piece::Text(text) = piece
            && text.contains('\0')
        {
            *text = text.replace('\0', "\u{fffd}");
        }
    }
    BoxContent::Pieces(pieces, Some(from.location))
}

/// Without an author rule only `q` has generated content: `q::before { content: open-quote }`
/// and `q::after { content: close-quote }` (HTML §15.3.4).
fn default_content(
    ctx: super::ElementCascadeCtx<'_>,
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

fn quotes_itself(record: &super::ElementRecord) -> bool {
    record.tag == "q" && !record.svg_namespace
}

/// Whether the document has an element that generates a box without any author rule.
fn default_boxes(node: &sm::Node) -> bool {
    matches!(node, sm::Node::Element(element) if element.tag == "q")
        || node.children().into_iter().any(default_boxes)
}

/// Rows name the author's rule, not its child-box copy.
pub(super) fn restore_rule_ids(report: &mut super::BuiltCssCascadeReport) {
    for row in &mut report.rows {
        if let Some(id) = &mut row.rule_id
            && let Some(source) = id.strip_suffix(RULE_SUFFIX)
        {
            *id = source.to_owned();
        }
    }
    for rule in report.undecided_container_rules.values_mut().flatten() {
        if let Some(source) = rule.rule_id.strip_suffix(RULE_SUFFIX) {
            rule.rule_id = source.to_owned();
        }
    }
}

/// Move the cascade's generated boxes out of the DOM child lists.
pub(crate) fn detach_boxes(node: &mut sm::Node) {
    detach_boxes_in(node, Ok(None));
}

/// The winning keyword of `property` on `element`: `Ok(None)` when nothing declares it,
/// `Err` when the winner is not a keyword.
fn declared_keyword(
    element: &sm::Element,
    property: sm::StyleProperty,
) -> Result<Option<&str>, ()> {
    match element
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
    {
        None => Ok(None),
        Some(sm::StyleValue::Keyword { value }) => Ok(Some(value.as_str())),
        Some(_) => Err(()),
    }
}

/// Whether `host` is a block container, the only box `::first-letter` and `::first-line`
/// apply to (CSS Pseudo-Elements 4 §2.1, §2.3). The user-agent sheet declares `block`,
/// `list-item` and the table displays, so a host without a `display` winner is inline.
/// An inline host is blockified by a float, by absolute or fixed position, or as a flex or
/// grid item (CSS Display 3 §2.7), which Chrome 160 confirms by drawing the letter for a
/// floated span and a span in a flex container but not for a plain span or a flex host.
fn block_container(host: &sm::Element, parent: Result<Option<&str>, ()>) -> Result<bool, ()> {
    let display = declared_keyword(host, sm::StyleProperty::Display)?.unwrap_or("inline");
    let tokens: Vec<&str> = display.split_ascii_whitespace().collect();
    let container = |token: &str| {
        matches!(
            token,
            "block" | "flow-root" | "list-item" | "inline-block" | "table-cell" | "table-caption"
        )
    };
    if tokens.iter().any(|token| {
        matches!(
            *token,
            "flex"
                | "grid"
                | "inline-flex"
                | "inline-grid"
                | "contents"
                | "none"
                | "ruby"
                | "math"
                | "table"
                | "inline-table"
        ) || token.starts_with("table-") && !container(token)
    }) {
        return Ok(false);
    }
    // `inline flow-root` and `block flow` are block containers; `inline flow` is not.
    if tokens.iter().any(|token| container(token))
        || tokens.contains(&"flow-root")
        || (tokens.contains(&"block") && !tokens.contains(&"inline"))
    {
        return Ok(true);
    }
    let floated =
        declared_keyword(host, sm::StyleProperty::Float)?.is_some_and(|side| side != "none");
    let out_of_flow = matches!(
        declared_keyword(host, sm::StyleProperty::Position)?,
        Some("absolute" | "fixed")
    );
    let item = parent?.is_some_and(|parent| {
        parent
            .split_ascii_whitespace()
            .any(|token| matches!(token, "flex" | "grid" | "inline-flex" | "inline-grid"))
    });
    Ok(floated || out_of_flow || item)
}

fn detach_boxes_in(node: &mut sm::Node, parent: Result<Option<&str>, ()>) {
    if let sm::Node::Element(host) = node
        && host
            .children
            .iter()
            .any(|child| matches!(child, sm::Node::Element(child) if is_generated(&child.tag)))
    {
        let mut boxes = sm::GeneratedBoxes::default();
        let host_block = block_container(host, parent);
        let mut unproven = Vec::new();
        for mut child in std::mem::take(&mut host.children) {
            let slot = match &mut child {
                sm::Node::Element(generated) if is_generated(&generated.tag) => {
                    // The computed content is the box's child text now.
                    generated
                        .unmodeled_style
                        .retain(|style| style.css_property != "content");
                    generated
                        .unresolved_style
                        .retain(|style| style.css_property.as_deref() != Some("content"));
                    if typographic_tag(&generated.tag) {
                        match host_block {
                            Ok(true) => {}
                            // Chrome draws no first letter or first line here either.
                            Ok(false) => continue,
                            Err(()) => {
                                let pseudo = generated.tag.trim_start_matches("dui:");
                                unproven.push(sm::UnresolvedStyle {
                                    css_property: Some("display".into()),
                                    syntax: sm::StyleSyntax::Stylesheet,
                                    text: format!("::{pseudo}"),
                                    reason: format!(
                                        "::{pseudo} box is not drawn: whether the element is a block container is not proven"
                                    ),
                                    location: generated.location.clone(),
                                });
                                continue;
                            }
                        }
                        generated.style.retain(|declaration| {
                            typographic_property(&generated.tag, declaration.property)
                        });
                        // An unresolved value of a property that does not apply here is
                        // not drawn either way, so it is not reported.
                        let tag = generated.tag.clone();
                        generated.unresolved_style.retain(|style| {
                            style
                                .css_property
                                .as_deref()
                                .is_none_or(|property| typographic_css(&tag, property))
                        });
                        // A box no rule styles does not exist.
                        if generated.style.is_empty()
                            && generated.unresolved_style.is_empty()
                            && generated.unmodeled_style.is_empty()
                        {
                            continue;
                        }
                    }
                    if generated.tag == TAGS[0] {
                        &mut boxes.before
                    } else if generated.tag == TAGS[1] {
                        &mut boxes.after
                    } else if generated.tag == TAGS[2] {
                        &mut boxes.first_letter
                    } else {
                        &mut boxes.first_line
                    }
                }
                _ => {
                    host.children.push(child);
                    continue;
                }
            };
            *slot = Some(child);
        }
        if boxes != sm::GeneratedBoxes::default() {
            host.generated_boxes = Some(Box::new(boxes));
        }
        host.unresolved_style.extend(unproven);
    }
    let display = match node {
        sm::Node::Element(element) => declared_keyword(element, sm::StyleProperty::Display)
            .map(|display| display.map(str::to_owned)),
        _ => parent.map(|display| display.map(str::to_owned)),
    };
    for child in node.children_mut() {
        detach_boxes_in(
            child,
            match &display {
                Ok(display) => Ok(display.as_deref()),
                Err(()) => Err(()),
            },
        );
    }
}

/// Index by a required class in the subject. Icon fonts frequently ship
/// thousands of rules even when a page uses just a handful of glyphs.
#[derive(Default)]
struct Index<'a> {
    common: Vec<Candidate>,
    classes: BTreeMap<&'a str, Vec<Candidate>>,
}

// A broad selector may match every host. Prepare its owner at most once,
// and avoid copying rules for unused icon classes.
struct Candidate {
    rule_index: usize,
    owner: OnceCell<Option<Box<sm::BuiltCssRule>>>,
}

fn owner_rule(rule: &sm::BuiltCssRule) -> Option<Box<sm::BuiltCssRule>> {
    pseudo_owner_rule(rule).map(|(_, owner)| owner)
}

/// Strip one trailing generated-content pseudo-element from the selector and
/// return its content slot together with the originating-element selector.
/// The cascade evaluator has no pseudo-element boxes: `before`, `after` and
/// `marker` all compete on their originating element here, while remaining
/// pseudo-elements or a parse error make the owner unproven.
pub(super) fn pseudo_owner_rule(rule: &sm::BuiltCssRule) -> Option<(usize, Box<sm::BuiltCssRule>)> {
    let mut owner = rule.clone();
    owner.declarations.clear();
    let subject = owner.selector_ast.compounds.last_mut()?;
    let pseudo = subject.pseudo_classes.pop()?;
    let slot = match pseudo.name.as_str() {
        "before" => 0,
        "after" => 1,
        "marker" => 2,
        _ => return None,
    };
    if pseudo.argument.is_some()
        || dui_css::rule_targets_pseudo_element(&owner)
        || owner.selector_ast.parse_error
    {
        return None;
    }
    Some((slot, Box::new(owner)))
}

fn side(name: &str) -> Option<usize> {
    match name {
        "before" => Some(0),
        "after" => Some(1),
        "first-letter" => Some(2),
        "first-line" => Some(3),
        _ => None,
    }
}

/// The properties that apply to `::first-letter` and `::first-line` (CSS Pseudo-Elements
/// 4 §2.2 and §2.3): fonts, colour, opacity, backgrounds, text decoration and spacing,
/// line layout, and for the first letter also its box edges, float and initial letter.
/// Any other winner does not apply and is dropped.
/// [`typographic_property`] for a CSS property name, longhand or shorthand.
fn typographic_css(tag: &str, property: &str) -> bool {
    let property = property.trim_start_matches("-webkit-");
    let mut camel = String::new();
    let mut upper = false;
    for c in property.chars() {
        if c == '-' {
            upper = true;
        } else if upper {
            camel.extend(c.to_uppercase());
            upper = false;
        } else {
            camel.push(c);
        }
    }
    camel.starts_with("background")
        || serde_json::from_value::<sm::StyleProperty>(serde_json::Value::String(camel.clone()))
            .is_ok_and(|known| typographic_property(tag, known))
        || typographic_name(tag, &camel)
}

fn typographic_property(tag: &str, property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    let name = serde_json::to_value(property)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default();
    let shared = matches!(
        property,
        P::Color
            | P::Opacity
            | P::Background
            | P::FillLayers
            | P::BackgroundClip
            | P::Visibility
            | P::LetterSpacing
            | P::WordSpacing
            | P::LineHeight
            | P::TextTransform
            | P::VerticalAlign
    );
    let letter =
        tag == sm::GENERATED_FIRST_LETTER_TAG && matches!(property, P::Float | P::BoxShadow);
    shared || letter || typographic_name(tag, &name)
}

/// The property families, by camel-case name prefix, that apply to `::first-letter`
/// and `::first-line` (CSS Pseudo-Elements 4 §2.3, §2.2).
fn typographic_name(tag: &str, name: &str) -> bool {
    let shared = [
        "font",
        "textDecoration",
        "textUnderline",
        "textEmphasis",
        "textShadow",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix));
    let letter = tag == sm::GENERATED_FIRST_LETTER_TAG
        && ["margin", "padding", "border", "corner", "initialLetter"]
            .iter()
            .any(|prefix| name.starts_with(prefix));
    shared || letter
}

struct Query<'a> {
    table: &'a sm::BuiltCssCascade,
    tree: &'a ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
    index: [Index<'a>; 2],
    properties: BTreeSet<String>,
}

impl Query<'_> {
    fn resolve(&self, element: usize, index: &Index<'_>) -> Option<sm::GeneratedString> {
        let record = self.tree.element(element);
        let classes = match &record.classes {
            ClassEvidence::Closed(classes) => classes,
            ClassEvidence::Finite { yes, maybe } if maybe.is_empty() => yes,
            ClassEvidence::Finite { .. } | ClassEvidence::PartiallyKnown(_) => return None,
        };
        let rules = index.common.iter().chain(
            classes
                .iter()
                .filter_map(|name| index.classes.get(name.as_str()))
                .flatten(),
        );
        let mut winner: Option<(Rank, &sm::StyleValue, &sm::Location)> = None;
        for candidate in rules {
            let i = candidate.rule_index;
            let rule = &self.table.rules[i];
            if subject_mismatch(&rule.selector_ast, self.tree, element, 0) {
                continue;
            }
            // Test the originating element, but rank the original selector.
            // Keep these selector-cache identities separate from host rules.
            let owner = candidate.owner.get_or_init(|| owner_rule(rule)).as_ref()?;
            let state = rule_state_uncached(
                owner,
                self.table.rules.len() + i,
                self.table,
                self.tree,
                element,
                self.viewport,
                self.scheme,
            )
            .0;
            if state == Tri::No {
                continue;
            }
            // With a separate box or font, inherited inline text alone would
            // be misleading. Box sizing has no effect on an auto inline box.
            if state != Tri::Yes
                || rule
                    .declarations
                    .iter()
                    .any(|d| !matches!(d.css_property.as_str(), "content" | "box-sizing"))
            {
                return None;
            }
            if !rule
                .declarations
                .iter()
                .any(|d| d.css_property == "content")
            {
                continue;
            }
            let candidate = contribution(rule, &self.properties, None)?;
            let priority = rank(self.table, rule, &candidate);
            let value = &rule.declarations[candidate.declaration_index]
                .longhands
                .iter()
                .find(|l| l.css_property == "content")?
                .value;
            if winner.as_ref().is_none_or(|(best, _, _)| priority > *best) {
                winner = Some((priority, value, &candidate.from.location));
            }
        }
        let (_, sm::StyleValue::Unresolved { text, .. }, location) = winner? else {
            return None;
        };
        Some(sm::GeneratedString {
            text: dui_css::syntax::literal_content(text)?,
            location: location.clone(),
        })
    }

    fn visit(&self, node: &mut sm::Node) {
        if let sm::Node::Element(host) = node
            && let Some(&idx) = self.tree.by_id.get(&host.id)
        {
            let record = self.tree.element(idx);
            if !record.svg_namespace
                && !record.opaque_component
                && matches!(
                    record.tag.as_str(),
                    "i" | "span"
                        | "b"
                        | "em"
                        | "a"
                        | "strong"
                        | "small"
                        | "div"
                        | "p"
                        | "label"
                        | "button"
                        | "li"
                )
            {
                let before = self.resolve(idx, &self.index[0]);
                let after = self.resolve(idx, &self.index[1]);
                if before.is_some() || after.is_some() {
                    host.generated_text = Some(Box::new(sm::GeneratedText { before, after }));
                }
            }
        }
        for child in node.children_mut() {
            self.visit(child);
        }
    }
}

pub(super) fn raw_text(value: &sm::StyleValue) -> Option<&str> {
    match value {
        sm::StyleValue::Keyword { value } => Some(value.as_str()),
        sm::StyleValue::Unresolved { text, .. } => Some(text.as_str()),
        sm::StyleValue::Token { resolved, .. } => resolved.as_deref().and_then(raw_text),
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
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
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::Position { .. } => None,
    }
}

fn quote_content_use(value: &sm::StyleValue) -> QuoteUse {
    raw_text(value).map_or(QuoteUse::Unknown, dui_css::syntax::content_quote_use)
}

fn standalone_var_inner(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if trimmed.len() < 5 || !trimmed[..4].eq_ignore_ascii_case("var(") || !trimmed.ends_with(')') {
        return None;
    }
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in trimmed.char_indices().skip(3) {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if character == mark {
                quote = None;
            }
            continue;
        }
        match character {
            '"' | '\'' => quote = Some(character),
            '(' => depth += 1,
            ')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return (index == trimmed.len() - 1).then_some(&trimmed[4..index]);
                }
            }
            _ => {}
        }
    }
    None
}

struct QuoteCandidate {
    rule_index: usize,
    owner: OnceCell<Option<(usize, Box<sm::BuiltCssRule>)>>,
}

#[derive(Default)]
struct QuoteIndex<'a> {
    common: Vec<QuoteCandidate>,
    classes: BTreeMap<&'a str, Vec<QuoteCandidate>>,
}

struct QuoteScan<'a> {
    table: &'a sm::BuiltCssCascade,
    tree: &'a ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
    index: QuoteIndex<'a>,
    properties: BTreeSet<String>,
    pseudo_custom_rules: BTreeMap<String, [Vec<QuoteCandidate>; 3]>,
    unstrippable_pseudo_custom_props: BTreeSet<String>,
    animated_custom_props: BTreeSet<String>,
    any_supported_quote_candidate: bool,
    global_unknown: bool,
}

impl QuoteScan<'_> {
    fn resolve_pseudo_custom_var(&self, element: usize, slot: usize, raw: &str) -> QuoteUse {
        if self.pseudo_custom_rules.is_empty() && self.unstrippable_pseudo_custom_props.is_empty() {
            return match super::substitute_vars(
                raw,
                super::ElementCascadeCtx {
                    table: self.table,
                    tree: self.tree,
                    element,
                    viewport: self.viewport,
                    color_scheme: self.scheme,
                },
                &mut BTreeSet::new(),
                0,
            ) {
                super::Substitution::Value { text, .. } => {
                    dui_css::syntax::content_quote_use(&text)
                }
                super::Substitution::Invalid | super::Substitution::Unknown => QuoteUse::Unknown,
            };
        }
        let Some(inner) = standalone_var_inner(raw) else {
            return QuoteUse::Unknown;
        };
        let Some((name, fallback)) = super::split_var_content(inner) else {
            return QuoteUse::Unknown;
        };
        if !name.starts_with("--")
            || !dui_css::syntax::is_css_ident_with_escapes(name)
            || self.animated_custom_props.contains(name)
            || self.unstrippable_pseudo_custom_props.contains(name)
        {
            return QuoteUse::Unknown;
        }
        if let Some(slot_rules) = self.pseudo_custom_rules.get(name).map(|slots| &slots[slot]) {
            let prop_set = BTreeSet::from([name.to_owned()]);
            let mut yes: Vec<(Rank, QuoteUse)> = Vec::new();
            for candidate in slot_rules {
                let i = candidate.rule_index;
                let rule = &self.table.rules[i];
                if subject_mismatch(&rule.selector_ast, self.tree, element, 0) {
                    continue;
                }
                let Some(contribution) = contribution(rule, &prop_set, None) else {
                    continue;
                };
                let Some((_, owner)) = candidate.owner.get().and_then(Option::as_ref) else {
                    return QuoteUse::Unknown;
                };
                let state = rule_state_uncached(
                    owner,
                    self.table.rules.len() + i,
                    self.table,
                    self.tree,
                    element,
                    self.viewport,
                    self.scheme,
                )
                .0;
                match state {
                    Tri::No => {}
                    Tri::Maybe => return QuoteUse::Unknown,
                    Tri::Yes => {
                        let value_use = super::custom_declaration_raw_text(&contribution.from.text)
                            .map_or(QuoteUse::Unknown, dui_css::syntax::content_quote_use);
                        yes.push((rank(self.table, rule, &contribution), value_use));
                    }
                }
            }
            if !yes.is_empty() {
                let Some(best) = yes.iter().map(|(priority, _)| *priority).max() else {
                    return QuoteUse::Unknown;
                };
                let mut result = QuoteUse::No;
                for (priority, value_use) in yes {
                    if priority != best {
                        continue;
                    }
                    match value_use {
                        QuoteUse::Yes => return QuoteUse::Yes,
                        QuoteUse::Unknown => result = QuoteUse::Unknown,
                        QuoteUse::No => {}
                    }
                }
                return result;
            }
        }
        // CSS Custom Properties 1 §2: no matching rule targets this pseudo-element for
        // `name`, so its value inherits directly from the originating element.
        match super::custom_property_value_for_substitution(
            self.table,
            self.tree,
            element,
            name,
            self.viewport,
            self.scheme,
        ) {
            super::CustomEnvironmentValue::Value { raw: inherited, .. } => {
                if inherited.to_ascii_lowercase().contains("var(") {
                    QuoteUse::Unknown
                } else {
                    dui_css::syntax::content_quote_use(&inherited)
                }
            }
            super::CustomEnvironmentValue::Missing | super::CustomEnvironmentValue::Invalid => {
                fallback
                    .filter(|text| !text.to_ascii_lowercase().contains("var("))
                    .map_or(QuoteUse::Unknown, dui_css::syntax::content_quote_use)
            }
            super::CustomEnvironmentValue::Unknown => QuoteUse::Unknown,
        }
    }

    fn resolved_quote_content_use(
        &self,
        element: usize,
        slot: usize,
        value: &sm::StyleValue,
    ) -> QuoteUse {
        let direct = quote_content_use(value);
        if direct != QuoteUse::Unknown {
            return direct;
        }
        let Some(raw) = raw_text(value) else {
            return QuoteUse::Unknown;
        };
        if !raw.to_ascii_lowercase().contains("var(") {
            return QuoteUse::Unknown;
        }
        self.resolve_pseudo_custom_var(element, slot, raw)
    }

    fn possible(&self, element: usize) -> bool {
        if self.global_unknown {
            return true;
        }
        let record = self.tree.element(element);
        let classes = match &record.classes {
            ClassEvidence::Closed(classes) => Some(classes),
            ClassEvidence::Finite { yes, maybe } if maybe.is_empty() => Some(yes),
            ClassEvidence::Finite { .. } | ClassEvidence::PartiallyKnown(_) => None,
        };
        let Some(classes) = classes else {
            // The class index is only a performance structure. When class membership
            // is open we cannot enumerate the missing classes, so a quote-capable
            // pseudo rule anywhere remains possible on this host.
            return self.any_supported_quote_candidate;
        };
        let rules = self.index.common.iter().chain(
            classes
                .iter()
                .filter_map(|name| self.index.classes.get(name.as_str()))
                .flatten(),
        );
        let mut yes: [Vec<(Rank, QuoteUse)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for candidate in rules {
            let i = candidate.rule_index;
            let rule = &self.table.rules[i];
            if subject_mismatch(&rule.selector_ast, self.tree, element, 0) {
                continue;
            }
            let Some(contribution) = contribution(rule, &self.properties, None) else {
                continue;
            };
            let Some((slot, owner)) = candidate.owner.get().and_then(Option::as_ref) else {
                if quote_content_use(&contribution.value).creates_quote() {
                    return true;
                }
                continue;
            };
            let use_ = self.resolved_quote_content_use(element, *slot, &contribution.value);
            let state = rule_state_uncached(
                owner,
                self.table.rules.len() + i,
                self.table,
                self.tree,
                element,
                self.viewport,
                self.scheme,
            )
            .0;
            match state {
                Tri::No => {}
                Tri::Maybe => {
                    if use_.creates_quote() {
                        return true;
                    }
                }
                Tri::Yes => {
                    yes[*slot].push((rank(self.table, rule, &contribution), use_));
                }
            }
        }
        // HTML Standard 15.3.4 expects q::before/after to generate open/close
        // quotes in the UA origin. Those rules are not part of the embedded UA
        // cascade because `content` is otherwise unmodeled; represent them here
        // as the lowest-origin fallback, not as positive generated text.
        let html_q = !record.svg_namespace && record.tag == "q";
        yes.into_iter().enumerate().any(|(slot, candidates)| {
            if candidates.is_empty() {
                return html_q && slot < 2;
            }
            let Some(best) = candidates.iter().map(|(priority, _)| *priority).max() else {
                return false;
            };
            candidates
                .iter()
                .filter(|(priority, _)| *priority == best)
                .any(|(_, use_)| use_.creates_quote())
        })
    }

    fn visit(&self, node: &sm::Node, out: &mut BTreeSet<String>) {
        if let sm::Node::Element(host) = node
            && let Some(&idx) = self.tree.by_id.get(&host.id)
        {
            let record = self.tree.element(idx);
            if !record.svg_namespace && self.possible(idx) {
                out.insert(host.id.clone());
            }
        }
        for child in node.children() {
            self.visit(child, out);
        }
    }
}

/// Elements whose before/after/marker generated content can contain a quote
/// keyword, plus whether the negative proof itself is unavailable. A content
/// value that is only uncertain counts as possible: the layout proof may use
/// the set only as an absence proof, never as positive generated text.
fn quote_content_evidence(
    root: &sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
) -> (BTreeSet<String>, bool) {
    let properties = BTreeSet::from(["content".into()]);
    let mut index = QuoteIndex::default();
    let mut pseudo_custom_rules: BTreeMap<String, [Vec<QuoteCandidate>; 3]> = BTreeMap::new();
    let mut unstrippable_pseudo_custom_props = BTreeSet::new();
    let mut any_supported_quote_candidate = false;
    // CSS Content 3 gives `content` discrete animation type. Keyframe values are
    // not represented in the built cascade, so any possibly animated `content`
    // (or an incomplete keyframe property census) closes the negative proof.
    let mut global_unknown = table.keyframes.iter().any(|frame| {
        frame.properties_unknown
            || frame
                .properties
                .iter()
                .any(|property| property == "content")
    });
    let animated_custom_props: BTreeSet<String> = table
        .keyframes
        .iter()
        .flat_map(|frame| frame.properties.iter())
        .filter(|property| property.starts_with("--"))
        .cloned()
        .collect();
    for (i, rule) in table.rules.iter().enumerate() {
        let targets_pseudo = dui_css::rule_targets_pseudo_element(rule);
        let owner = targets_pseudo.then(|| pseudo_owner_rule(rule)).flatten();
        if targets_pseudo {
            for declaration in &rule.declarations {
                if !declaration.css_property.starts_with("--") {
                    continue;
                }
                if let Some((slot, ref owner_rule)) = owner {
                    let cell = OnceCell::new();
                    let _ = cell.set(Some((slot, owner_rule.clone())));
                    pseudo_custom_rules
                        .entry(declaration.css_property.clone())
                        .or_default()[slot]
                        .push(QuoteCandidate {
                            rule_index: i,
                            owner: cell,
                        });
                } else {
                    unstrippable_pseudo_custom_props.insert(declaration.css_property.clone());
                }
            }
        }
        let Some(contribution) = contribution(rule, &properties, None) else {
            continue;
        };
        let use_ = quote_content_use(&contribution.value);
        if owner.is_some() {
            any_supported_quote_candidate |= use_.creates_quote();
            let cell = OnceCell::new();
            let _ = cell.set(owner);
            let candidate = QuoteCandidate {
                rule_index: i,
                owner: cell,
            };
            if let Some(name) = rule
                .selector_ast
                .compounds
                .last()
                .and_then(|subject| subject.classes.first())
            {
                index.classes.entry(name).or_default().push(candidate);
            } else {
                index.common.push(candidate);
            }
        } else if use_.creates_quote() && targets_pseudo {
            // A pseudo-element whose originating selector cannot be stripped is
            // not assignable to one host here. Keep every negative proof closed.
            global_unknown = true;
        }
    }
    let scan = QuoteScan {
        table,
        tree,
        viewport,
        scheme,
        index,
        properties,
        pseudo_custom_rules,
        unstrippable_pseudo_custom_props,
        animated_custom_props,
        any_supported_quote_candidate,
        global_unknown,
    };
    let mut elements = BTreeSet::new();
    scan.visit(root, &mut elements);
    (elements, global_unknown)
}

pub(super) fn apply(
    root: &mut sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
) -> (BTreeSet<String>, bool) {
    let quote_evidence = quote_content_evidence(root, table, tree, viewport, scheme);
    let mut index = [Index::default(), Index::default()];
    let mut has_content = false;
    for (i, rule) in table.rules.iter().enumerate() {
        let Some(subject) = rule.selector_ast.compounds.last() else {
            continue;
        };
        for pseudo in &subject.pseudo_classes {
            // Typographic boxes have no content.
            let Some(slot) = side(&pseudo.name).filter(|slot| !typographic(*slot)) else {
                continue;
            };
            if rule
                .declarations
                .iter()
                .all(|d| d.css_property == "box-sizing")
            {
                continue;
            }
            has_content |= rule
                .declarations
                .iter()
                .any(|d| d.css_property == "content");
            let candidate = Candidate {
                rule_index: i,
                owner: OnceCell::new(),
            };
            if let Some(name) = subject.classes.first() {
                index[slot].classes.entry(name).or_default().push(candidate);
            } else {
                index[slot].common.push(candidate);
            }
        }
    }
    if has_content {
        Query {
            table,
            tree,
            viewport,
            scheme,
            index,
            properties: BTreeSet::from(["content".into()]),
        }
        .visit(root);
    }
    quote_evidence
}
