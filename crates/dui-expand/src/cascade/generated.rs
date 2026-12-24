//! Generated content: `::before` and `::after` boxes and literal generated text, and the
//! `::first-letter` and `::first-line` boxes (CSS Pseudo-Elements 4 §2), which carry only a
//! style: attaching the boxes wraps the first letter, and readers apply the first-line style.
//!
//! While the cascade runs, a generated box is an element node inside its originating
//! element, so inheritance, `var()`, media and container conditions and every property
//! rule apply unchanged. It has no DOM position: selectors see neither a child nor a
//! sibling. `detach_boxes` moves it to `Element::generated_boxes` afterwards.

mod content;
mod query;
mod quotes;

use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::{ClassEvidence, Tri};
use super::generated_tags::{NAMES, TAGS, is_generated, subject_tag, typographic, typographic_tag};
use super::rule_state::rule_state_uncached;
use super::subject_index::subject_mismatch;
use crate::options::Viewport;
pub(super) use content::resolve_content;
use content::{default_boxes, quotes_itself};
use dui_core::source_model as sm;
use query::{Candidate, Index, Query, owner_rule, side, typographic_css, typographic_property};
use quotes::quote_content_evidence;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

const RULE_SUFFIX: &str = "::generated";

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
/// `::after` box (HTML §15.4). Checkboxes and radios do in Chromium and WebKit. Only fields have
/// a placeholder.
fn can_generate(record: &super::element_tree::ElementRecord, slot: usize) -> bool {
    if record.namespace.is_svg() || record.opaque_component || is_generated(&record.tag) {
        return false;
    }
    if TAGS[slot] == super::selection_box::PLACEHOLDER_TAG {
        return super::selection_box::holds_placeholder(&record.tag);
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
    let mut index: [Index<'_>; TAGS.len()] = std::array::from_fn(|_| Index::default());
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
                        ElementCascadeCtx {
                            table,
                            tree,
                            element,
                            viewport,
                            color_scheme: scheme,
                        },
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
        {
            for slot in 0..TAGS.len() {
                if !can_generate(tree.element(element), slot) || !possible(element, slot) {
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
    sm::Node::Element(plain_element(
        format!("{}::{}", host.id, NAMES[slot]),
        TAGS[slot],
        host.location.clone(),
        Vec::new(),
    ))
}

/// An element the document does not have, without attributes and styles.
pub(crate) fn plain_element(
    id: String,
    tag: &str,
    location: sm::Location,
    children: Vec<sm::Node>,
) -> sm::Element {
    sm::Element {
        id,
        tag: tag.to_owned(),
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
        control: None,
        symbol: None,
        particles: None,
        embedded_document: None,
        children,
        shadow_root: None,
        location,
    }
}

/// Rows name the author's rule, not its child-box copy.
pub(super) fn restore_rule_ids(report: &mut super::report::BuiltCssCascadeReport) {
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
        detach_host_boxes(host, parent);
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

fn detach_host_boxes(host: &mut sm::Element, parent: Result<Option<&str>, ()>) {
    let mut boxes = sm::GeneratedBoxes::default();
    let host_block = block_container(host, parent);
    let mut unproven = Vec::new();
    let mut highlights = Vec::new();
    for child in std::mem::take(&mut host.children) {
        let mut generated = match child {
            sm::Node::Element(generated)
                if let Some(part) = super::selection_box::part(&generated.tag) =>
            {
                highlights.push((part, generated));
                continue;
            }
            sm::Node::Element(generated) if is_generated(&generated.tag) => generated,
            other => {
                host.children.push(other);
                continue;
            }
        };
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
                    unproven.push(undrawn_typographic_box(&generated));
                    continue;
                }
            }
            keep_typographic_style(&mut generated);
            // A box no rule styles does not exist.
            if generated.style.is_empty()
                && generated.unresolved_style.is_empty()
                && generated.unmodeled_style.is_empty()
            {
                continue;
            }
        }
        let slot = if generated.tag == TAGS[0] {
            &mut boxes.before
        } else if generated.tag == TAGS[1] {
            &mut boxes.after
        } else if generated.tag == TAGS[2] {
            &mut boxes.first_letter
        } else {
            &mut boxes.first_line
        };
        *slot = Some(sm::Node::Element(generated));
    }
    if boxes != sm::GeneratedBoxes::default() {
        host.generated_boxes = Some(Box::new(boxes));
    }
    host.unresolved_style.extend(unproven);
    for (part, highlight) in highlights {
        super::selection_box::fold(host, part, highlight);
    }
}

fn undrawn_typographic_box(generated: &sm::Element) -> sm::UnresolvedStyle {
    let pseudo = generated.tag.trim_start_matches("dui:");
    sm::UnresolvedStyle {
        css_property: Some("display".into()),
        syntax: sm::StyleSyntax::Stylesheet,
        text: format!("::{pseudo}"),
        reason: format!(
            "::{pseudo} box is not drawn: whether the element is a block container is not proven"
        ),
        location: generated.location.clone(),
    }
}

/// Keep what applies to a first letter or first line. An unresolved value of a property that
/// does not apply is not drawn either way, so it is not reported.
fn keep_typographic_style(generated: &mut sm::Element) {
    let tag = generated.tag.as_str();
    generated
        .style
        .retain(|declaration| typographic_property(tag, declaration.property));
    generated.unresolved_style.retain(|style| {
        style
            .css_property
            .as_deref()
            .is_none_or(|property| typographic_css(tag, property))
    });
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
