//! Inline boxes around blocks (CSS 2.1 §9.2.1.1). Such a box is broken around the block: its
//! first part has the start edges, its last part the end edges, and the block between them
//! takes the lines of the block container. Before layout every part becomes an inline box of
//! its own, and after it the parts are the fragments of one box again.

use super::{
    inline::{
        display::{
            display_contents_flattens_tag, element_inline_display, inline_replaced_element,
            inline_subtree_node_has_block,
        },
        item_bounds::cut_line_parts,
    },
    output::{BoxNode, InlineBoxFragment, LayoutFacts},
    reasons::push_unresolved_once,
    style_values::keyword,
};
use crate::style::{ComputedStyle, LayoutEnvironment};
use dui_core::source_model as sm;
use sm::StyleProperty as P;

#[cfg(test)]
mod tests;

/// Ends the id of the source element in the id of one of its parts.
const PART: char = '\u{1f}';

/// What makes the edges or the area of an inline box visible or moves its text.
const DRAWN: [P; 28] = [
    P::MarginStart,
    P::MarginEnd,
    P::PaddingTop,
    P::PaddingBottom,
    P::PaddingStart,
    P::PaddingEnd,
    P::BorderWidth,
    P::BorderTopWidth,
    P::BorderRightWidth,
    P::BorderBottomWidth,
    P::BorderLeftWidth,
    P::BorderStyle,
    P::BorderTopStyle,
    P::BorderRightStyle,
    P::BorderBottomStyle,
    P::BorderLeftStyle,
    P::Background,
    P::FillLayers,
    P::BoxShadow,
    P::ShadowColor,
    P::ShadowX,
    P::ShadowY,
    P::ShadowBlur,
    P::ShadowSpread,
    P::OutlineColor,
    P::OutlineStyle,
    P::OutlineWidth,
    P::OutlineOffset,
];

/// What works on the box and the blocks in it as one group. The blocks are not in the box here.
const GROUPED: [(P, &str); 6] = [
    (P::Opacity, "opacity"),
    (P::Filter, "filter"),
    (P::BlendMode, "blendMode"),
    (P::MaskLayers, "maskLayers"),
    (P::ClipShape, "clipShape"),
    (P::Position, "position"),
];

/// Whether the children of a box are laid out as blocks and lines. Those of a box without a
/// box of its own are where that box is.
fn flow(display: &str, around: bool) -> bool {
    match display {
        "block" | "flow-root" | "list-item" | "inline-block" | "table-cell" | "table-caption" => {
            true
        }
        "inline" | "contents" => around,
        _ => false,
    }
}

/// These properties do not inherit by default. A directly unresolved value
/// supplies no edge, but another declaration (including explicit inheritance)
/// may still do so. Check the whole tree because display can itself inherit.
fn may_draw(node: &sm::Node) -> bool {
    let children = match node {
        sm::Node::Element(element) => {
            if element.style.iter().any(|declaration| {
                !matches!(declaration.value, sm::StyleValue::Unresolved { .. })
                    && DRAWN.contains(&declaration.property)
            }) {
                return true;
            }
            &element.children
        }
        sm::Node::Fragment(fragment) => &fragment.children,
        _ => return false,
    };
    children.iter().any(may_draw)
}

fn has_drawn_split(node: &sm::Node, env: LayoutEnvironment) -> bool {
    match node {
        sm::Node::Element(element) => {
            (element
                .style
                .iter()
                .any(|entry| DRAWN.contains(&entry.property))
                && element
                    .visual_children()
                    .iter()
                    .any(|child| !matches!(child, sm::Node::Text(_)))
                && element_inline_display(element, &ComputedStyle::default(), env).1 == "inline")
                || element
                    .children
                    .iter()
                    .any(|child| has_drawn_split(child, env))
        }
        _ => node
            .children()
            .into_iter()
            .any(|child| has_drawn_split(child, env)),
    }
}

/// The component with every drawn inline box around a block in parts, or nothing when it has
/// no such box.
pub(super) fn split(
    root: &sm::Node,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> Option<sm::Node> {
    if !may_draw(root) || !has_drawn_split(root, env) {
        return None;
    }
    let mut root = root.clone();
    let mut splitter = Splitter { env, split: false };
    if let sm::Node::Element(element) = &mut root {
        let (style, display) = element_inline_display(element, inherited, env);
        splitter.element(element, &style, &display, true);
    }
    splitter.split.then_some(root)
}

enum Piece {
    Line(Vec<sm::Node>),
    Block(Box<sm::Node>),
}

struct Splitter {
    env: LayoutEnvironment,
    split: bool,
}

impl Splitter {
    fn element(
        &mut self,
        element: &mut sm::Element,
        style: &ComputedStyle,
        display: &str,
        around: bool,
    ) {
        let around = flow(display, around);
        let children = std::mem::take(&mut element.children);
        element.children = self.children(children, style, around);
    }

    fn children(
        &mut self,
        children: Vec<sm::Node>,
        inherited: &ComputedStyle,
        around: bool,
    ) -> Vec<sm::Node> {
        let mut out = Vec::with_capacity(children.len());
        for mut child in children {
            match &mut child {
                sm::Node::Element(element) => {
                    let (style, display) = element_inline_display(element, inherited, self.env);
                    if around && self.breaks(element, &style, &display, true) {
                        self.split = true;
                        let pieces = self.pieces(element, &style);
                        out.extend(pieces.into_iter().map(|piece| match piece {
                            Piece::Line(mut nodes) => nodes.remove(0),
                            Piece::Block(node) => *node,
                        }));
                        continue;
                    }
                    self.element(element, &style, &display, around);
                }
                sm::Node::Fragment(fragment) => {
                    let inner = std::mem::take(&mut fragment.children);
                    fragment.children = self.children(inner, inherited, around);
                }
                _ => {}
            }
            out.push(child);
        }
        out
    }

    /// Whether a block breaks this inline box, and `drawn` whether the parts would show.
    fn breaks(
        &self,
        element: &sm::Element,
        style: &ComputedStyle,
        display: &str,
        drawn: bool,
    ) -> bool {
        display == "inline"
            && !matches!(
                keyword(&style.values, P::Position),
                Some("absolute" | "fixed")
            )
            && element.shadow_root.is_none()
            && !inline_replaced_element(element)
            && display_contents_flattens_tag(&element.tag)
            && (!drawn
                || DRAWN
                    .iter()
                    .any(|property| style.values.contains_key(property)))
            && element
                .visual_children()
                .iter()
                .any(|child| inline_subtree_node_has_block(child, style, self.env))
    }

    /// The parts of a broken inline box: one node for each run of lines and one for each block.
    fn pieces(&mut self, element: &mut sm::Element, style: &ComputedStyle) -> Vec<Piece> {
        let mut runs = vec![Piece::Line(Vec::new())];
        let children = std::mem::take(&mut element.children);
        self.collect(children, style, &mut runs);
        if let Some(Piece::Block(_)) = runs.last() {
            runs.push(Piece::Line(Vec::new()));
        }
        let last = runs.len() - 1;
        let rtl = keyword(&style.values, P::WritingDirection) == Some("rtl");
        // A cloned box keeps every edge on every part (CSS Fragmentation 3 §5.4).
        let clone = keyword(&style.values, P::BoxDecorationBreak) == Some("clone");
        runs.into_iter()
            .enumerate()
            .map(|(index, piece)| match piece {
                Piece::Line(children) => Piece::Line(vec![sm::Node::Element(part(
                    element,
                    index,
                    children,
                    if clone {
                        Vec::new()
                    } else {
                        trimmed(index == 0, index == last, rtl)
                    },
                ))]),
                Piece::Block(node) => Piece::Block(Box::new(sm::Node::Element(part(
                    element,
                    index,
                    vec![*node],
                    // Only what the block inherits from the inline box is left of it.
                    vec![(P::Display, keyword_value("contents"))],
                )))),
            })
            .collect()
    }

    fn collect(
        &mut self,
        children: Vec<sm::Node>,
        inherited: &ComputedStyle,
        out: &mut Vec<Piece>,
    ) {
        for mut child in children {
            if let sm::Node::Fragment(fragment) = &mut child {
                let inner = std::mem::take(&mut fragment.children);
                self.collect(inner, inherited, out);
                continue;
            }
            let block = inline_subtree_node_has_block(&child, inherited, self.env);
            if let sm::Node::Element(element) = &mut child {
                let (style, display) = element_inline_display(element, inherited, self.env);
                if block && self.breaks(element, &style, &display, false) {
                    for piece in self.pieces(element, &style) {
                        push(out, piece);
                    }
                    continue;
                }
                self.element(element, &style, &display, true);
            }
            push(
                out,
                if block {
                    Piece::Block(Box::new(child))
                } else {
                    Piece::Line(vec![child])
                },
            );
        }
    }
}

fn push(out: &mut Vec<Piece>, piece: Piece) {
    match (out.last_mut(), piece) {
        (Some(Piece::Line(line)), Piece::Line(nodes)) => line.extend(nodes),
        (_, piece) => out.push(piece),
    }
}

fn keyword_value(value: &str) -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: value.to_owned(),
    }
}

/// The edges a part does not have because another part has them.
fn trimmed(first: bool, last: bool, rtl: bool) -> Vec<(P, sm::StyleValue)> {
    let zero = || sm::StyleValue::Length {
        value: 0.0,
        unit: sm::LengthUnit::Px,
    };
    let (start, end) = if rtl {
        (P::BorderRightStyle, P::BorderLeftStyle)
    } else {
        (P::BorderLeftStyle, P::BorderRightStyle)
    };
    let mut out = Vec::new();
    if !first {
        out.extend([
            (P::MarginStart, zero()),
            (P::PaddingStart, zero()),
            (start, keyword_value("none")),
        ]);
    }
    if !last {
        out.extend([
            (P::MarginEnd, zero()),
            (P::PaddingEnd, zero()),
            (end, keyword_value("none")),
        ]);
    }
    out
}

fn part(
    element: &sm::Element,
    index: usize,
    children: Vec<sm::Node>,
    style: Vec<(P, sm::StyleValue)>,
) -> sm::Element {
    let mut part = element.clone();
    part.id = format!("{}{PART}{index}", element.id);
    part.children = children;
    part.marker = None;
    for (property, value) in style {
        part.style.retain(|entry| entry.property != property);
        part.style.push(sm::StyleDeclaration {
            property,
            value,
            when: None,
            important: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: String::new(),
                location: element.location.clone(),
            },
        });
    }
    part
}

fn source_id(id: &str) -> Option<&str> {
    id.split_once(PART).map(|(source, _)| source)
}

/// Joins the parts of every broken inline box in the finished tree into one box. It stands
/// where its first part was, and its area also covers the blocks between the parts.
pub(super) fn join(root: &mut BoxNode, model: &sm::Node) {
    while join_one(root, model) {}
}

fn join_one(node: &mut BoxNode, model: &sm::Node) -> bool {
    if let Some((line, item)) = first_part(node) {
        let id = node.children[line].children[item].id.clone();
        if let Some(source) = source_id(&id) {
            join_parts(node, line, item, source, model);
            return true;
        }
    }
    node.children.iter_mut().any(|child| join_one(child, model))
}

/// The place of the first part among the boxes of the lines in this block.
fn first_part(node: &BoxNode) -> Option<(usize, usize)> {
    node.children.iter().enumerate().find_map(|(line, lines)| {
        let item = lines
            .children
            .iter()
            .position(|item| source_id(&item.id).is_some())?;
        Some((line, item))
    })
}

fn join_parts(node: &mut BoxNode, line: usize, item: usize, source: &str, model: &sm::Node) {
    let mut parts = vec![node.children[line].children.remove(item)];
    let (mut end, mut next) = (line, item);
    for index in line..node.children.len() {
        let children = &mut node.children[index].children;
        while let Some(at) = children
            .iter()
            .skip(next)
            .position(|child| source_id(&child.id) == Some(source))
        {
            parts.push(children.remove(next + at));
            end = index;
        }
        next = 0;
    }
    let mut out = parts[0].clone();
    out.id = source.to_owned();
    // The first part only has the edge the box starts with.
    let rtl = out.border.right + out.padding.right > 0.0
        && out.border.left + out.padding.left == 0.0
        && parts.len() > 1;
    if let Some(last) = parts.last() {
        // Which side the start is on follows from the edges the parts have left.
        for (own, other) in [
            (&mut out.border.left, last.border.left),
            (&mut out.border.right, last.border.right),
            (&mut out.padding.left, last.padding.left),
            (&mut out.padding.right, last.padding.right),
        ] {
            *own = own.max(other);
        }
    }
    let lines = (node.children[line].x, node.children[line].width);
    let mut fragments: Vec<InlineBoxFragment> = Vec::new();
    let (mut left, mut top) = (f64::INFINITY, f64::INFINITY);
    let (mut right, mut bottom) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut cover = |x: f64, y: f64, width: f64, height: f64| {
        left = left.min(x);
        top = top.min(y);
        right = right.max(x + width);
        bottom = bottom.max(y + height);
    };
    let mut children = Vec::new();
    for part in parts {
        let first_line = fragments.last().map_or(0, |fragment| fragment.line + 1);
        cover(part.x, part.y, part.width, part.height);
        fragments.extend(part.inline_fragments.iter().map(|rect| InlineBoxFragment {
            line: first_line + rect.line,
            x: part.x + rect.x,
            y: part.y + rect.y,
            ..*rect
        }));
        for reason in &part.unresolved {
            push_unresolved_once(&mut out.unresolved, reason);
        }
        children.extend(part.children);
    }
    for between in &node.children[line..=end] {
        if between.kind != "anonymous-block" && end > line {
            cover(lines.0, between.y, lines.1, between.height);
        }
    }
    for fragment in &mut fragments {
        fragment.x -= left;
        fragment.y -= top;
    }
    cut_line_parts(&mut fragments, rtl);
    (out.x, out.y) = (left, top);
    (out.width, out.height) = (right - left, bottom - top);
    out.inline_fragments = fragments;
    out.children = children;
    if let Some(element) = find(model, source) {
        for (property, name) in GROUPED {
            if groups(element, property) {
                push_unresolved_once(
                    &mut out.unresolved,
                    &format!("{name}: the blocks in this inline box are laid out outside it"),
                );
            }
        }
    }
    node.children[line].children.insert(item, out);
}

fn groups(element: &sm::Element, property: P) -> bool {
    let has = |wanted: P| element.style.iter().any(|entry| entry.property == wanted);
    if property == P::Position {
        return [P::Top, P::Right, P::Bottom, P::Left].into_iter().any(has) && has(property);
    }
    element.style.iter().any(|entry| {
        entry.property == property
            && match &entry.value {
                sm::StyleValue::Keyword { value } => value != "none" && value != "normal",
                sm::StyleValue::Number { value } => *value != 1.0,
                _ => true,
            }
    })
}

/// The facts of a broken inline box are those of its first part.
pub(super) fn join_facts(facts: &mut LayoutFacts) {
    let parts: Vec<String> = facts
        .keys()
        .filter(|id| source_id(id).is_some())
        .cloned()
        .collect();
    for id in parts {
        if let (Some(fact), Some(source)) = (facts.remove(&id), source_id(&id)) {
            facts.entry(source.to_owned()).or_insert(fact);
        }
    }
}

fn find<'n>(node: &'n sm::Node, id: &str) -> Option<&'n sm::Element> {
    if let sm::Node::Element(element) = node
        && element.id == id
    {
        return Some(element);
    }
    node.children()
        .into_iter()
        .find_map(|child| find(child, id))
}
