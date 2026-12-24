//! Finds the formulas of a component and puts their measured boxes in their places.

use super::{
    super::{
        document_scope::DocumentScope,
        element_style::compute_element_style,
        inline_align::script_raise,
        style_values::{keyword, vertical_align_length_offset},
        text_style::{font_environment, text_style},
        zoom::apply_element_zoom,
    },
    display::is_math,
    edges::{Styled, display_of, out_of_flow},
    enlarge::{Ask, Sign},
    part::{Content, Part, one_line},
    stand_in::{declare, helper, px, word},
    token::is_token,
};
use crate::{
    math_font::MathConstants,
    measure::TextMeasurer,
    style::{ComputedStyle, LayoutEnvironment, RootFontUnits},
};
use dui_core::source_model::{self as sm, StyleProperty as P};
use std::collections::BTreeMap;

/// A component with its formulas as measured boxes, and what the boxes do not say.
pub(in crate::engine) struct Prepared {
    pub(in crate::engine) root: sm::Node,
    pub(super) notes: Notes,
}

/// The bar of a fraction or the line of a root below the top of its content box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PlacedBar {
    pub(super) top: f64,
    pub(super) thickness: f64,
    /// Its start and its width in the content box, when it is not as wide as that.
    pub(super) span: Option<(f64, f64)>,
    /// The start is on the right.
    pub(super) rtl: bool,
}

/// What the finished boxes of formulas still need, by element id.
#[derive(Default)]
pub(super) struct Notes {
    pub(super) baselines: BTreeMap<String, f64>,
    pub(super) bars: BTreeMap<String, PlacedBar>,
    /// The signs drawn in place of text, and whether they start on the right.
    pub(super) signs: BTreeMap<String, (Sign, bool)>,
    pub(super) reasons: BTreeMap<String, Vec<String>>,
    /// The `display` and the `position` the elements have.
    pub(super) declared: BTreeMap<String, (String, Option<String>)>,
}

impl Notes {
    pub(super) fn reason(&mut self, id: &str, reason: &str) {
        let known = self.reasons.entry(id.to_owned()).or_default();
        if !known.iter().any(|entry| entry == reason) {
            known.push(reason.to_owned());
        }
    }

    fn element(&mut self, element: &sm::Element, style: &ComputedStyle, display: &str) {
        let position = keyword(&style.values, P::Position).map(str::to_owned);
        self.declared
            .insert(element.id.clone(), (display.to_owned(), position));
    }
}

pub(super) struct Setter<'a> {
    pub(super) measurer: &'a mut dyn TextMeasurer,
    /// The line height and the font units of the root element, once it is known.
    root: Option<(Option<f64>, RootFontUnits)>,
    pub(super) notes: Notes,
}

/// Whether the node is or holds an element of a formula.
fn holds_formula(node: &sm::Node) -> bool {
    let own = matches!(node, sm::Node::Element(element)
        if element.style.iter().any(|entry| {
            entry.property == P::Display
                && matches!(&entry.value, sm::StyleValue::Keyword { value } if is_math(value))
        }) || is_math(super::super::element_style::default_display(&element.tag)));
    own || node.children().into_iter().any(holds_formula)
}

/// The component with its formulas measured, or nothing when it has none.
pub(in crate::engine) fn prepare(
    root: &sm::Node,
    scope: &DocumentScope,
    measurer: &mut dyn TextMeasurer,
) -> Option<Prepared> {
    if !holds_formula(root) {
        return None;
    }
    let mut setter = Setter {
        measurer,
        root: scope.root,
        notes: Notes::default(),
    };
    let mut root = root.clone();
    let around = Styled {
        style: &scope.inherited,
        env: scope.env,
    };
    setter.node(&mut root, around, false);
    Some(Prepared {
        root,
        notes: setter.notes,
    })
}

impl Setter<'_> {
    pub(super) fn style(
        &mut self,
        element: &sm::Element,
        parent: &ComputedStyle,
        env: LayoutEnvironment,
    ) -> (ComputedStyle, LayoutEnvironment) {
        let mut style = compute_element_style(element, parent, env);
        let zoomed = apply_element_zoom(&mut style, env);
        let is_root = self.root.is_none();
        let (env, line_height) = font_environment(
            &mut style,
            parent,
            zoomed,
            &mut *self.measurer,
            self.root.unwrap_or((None, RootFontUnits::default())),
            is_root,
        );
        if is_root {
            self.root = Some((line_height, env.font.root));
        }
        (style, env)
    }

    /// The formula constants of the first available font of a box.
    pub(super) fn font(&mut self, own: Styled<'_>) -> MathConstants {
        let style = text_style(own.style, own.env);
        self.measurer
            .math_constants(&style)
            .unwrap_or(MathConstants::NONE)
    }

    /// Measures the formulas in a node. `items` tells whether the children of the box around
    /// it are flex or grid items.
    fn node(&mut self, node: &mut sm::Node, around: Styled<'_>, items: bool) {
        if !holds_formula(node) {
            return;
        }
        match node {
            sm::Node::Element(element) => {
                let (style, env) = self.style(element, around.style, around.env);
                let own = Styled { style: &style, env };
                let display = display_of(element, &style);
                if display == "none" {
                    return;
                }
                if is_math(&display) {
                    *element = self.formula(element, own, around, items);
                    return;
                }
                if element.tag == "mtd" {
                    *element = one_formula(element, own);
                }
                self.children(element, own);
            }
            _ => {
                for child in node.children_mut() {
                    self.node(child, around, items);
                }
            }
        }
    }

    /// Measures the formulas in the children of a box that is not part of one.
    pub(super) fn children(&mut self, element: &mut sm::Element, own: Styled<'_>) {
        let display = display_of(element, own.style);
        let items = matches!(
            display.as_str(),
            "flex" | "inline-flex" | "grid" | "inline-grid"
        );
        for child in &mut element.children {
            self.node(child, own, items);
        }
    }

    /// The outermost box of a formula.
    fn formula(
        &mut self,
        element: &sm::Element,
        own: Styled<'_>,
        around: Styled<'_>,
        items: bool,
    ) -> sm::Element {
        let display = display_of(element, own.style);
        self.notes.element(element, own.style, &display);
        let on_line = display == "math" && !items && !out_of_flow(own.style);
        let content = self
            .content(element, own, Ask::default())
            .unwrap_or_default();
        if on_line {
            self.on_line(element, own, around, content)
        } else if out_of_flow(own.style) {
            let position = own.word(P::Position).unwrap_or("absolute").to_owned();
            let mut out = content.boxed(element, own, &mut self.notes).element;
            declare(&mut out, P::Position, word(&position));
            let insets = [P::Left, P::Right, P::Top, P::Bottom];
            let kept = |entry: &&sm::StyleDeclaration| insets.contains(&entry.property);
            out.style.extend(element.style.iter().filter(kept).cloned());
            out
        } else {
            self.on_its_own_lines(element, own, content)
        }
    }

    /// A formula in a line of text: an atomic box on the baseline of the line.
    fn on_line(
        &mut self,
        element: &sm::Element,
        own: Styled<'_>,
        around: Styled<'_>,
        content: Content,
    ) -> sm::Element {
        let part = content.boxed(element, own, &mut self.notes);
        let mut out = part.element;
        let zoom = part.zoom;
        declare(&mut out, P::Display, word("inline-block"));
        let raised = match own.word(P::VerticalAlign) {
            None | Some("baseline") => {
                vertical_align_length_offset(own.style, own.env, own.font_size())
                    .unwrap_or_else(|reason| {
                        let reason = format!("verticalAlign: {reason}");
                        self.notes.reason(&element.id, &reason);
                        0.0
                    })
                    .into()
            }
            Some(script @ ("sub" | "super")) => {
                let size = text_style(around.style, around.env).font.size;
                Some(script_raise(script == "super", size.max(0.0)))
            }
            Some(_) => None,
        };
        if let Some(raised) = raised {
            // A box without lines stands on its bottom edge.
            let value = px(raised - part.metrics.descent, zoom);
            declare(&mut out, P::VerticalAlign, value);
        }
        keep_position(element, &mut out);
        out
    }

    /// A formula on lines of its own: the box is as wide as its surroundings make it, and its
    /// content is in a box of its own in the middle or at the start.
    fn on_its_own_lines(
        &mut self,
        element: &sm::Element,
        own: Styled<'_>,
        content: Content,
    ) -> sm::Element {
        content.note(&element.id, own.rtl(), &mut self.notes);
        let size = content.arrangement.size;
        let zoom = own.env.zoom;
        let mut out = element.clone();
        declare(&mut out, P::Display, word("block"));
        let height = size.ascent + size.descent;
        if content.baseline.is_some() {
            one_line(&mut out, own);
            if !own.style.values.contains_key(&P::Height) {
                declare(&mut out, P::Height, px(height, zoom));
            }
            return out;
        }
        let mut inner = helper(element, "div");
        let margin = if element.tag == "math" || content.arrangement.centred {
            word("auto")
        } else {
            px(0.0, zoom)
        };
        for (property, value) in [
            (P::Display, word("block")),
            (P::Position, word("relative")),
            (P::Width, px(size.width, zoom)),
            (P::Height, px(height, zoom)),
            (P::MarginStart, margin.clone()),
            (P::MarginEnd, margin),
        ] {
            declare(&mut inner, property, value);
        }
        let frame = super::part::Frame {
            width: size.width,
            height,
            ascent: size.ascent,
        };
        inner.children = content.placed(frame, (0.0, 0.0), own.rtl());
        out.children = if element.tag == "math" {
            between_edges(own, inner)
        } else {
            vec![inner]
        }
        .into_iter()
        .map(sm::Node::Element)
        .collect();
        out
    }

    /// The parts of a box in the formula with the elements they are, and the children that
    /// are not in it. Text between the parts is not drawn.
    pub(super) fn parts<'e>(
        &mut self,
        nodes: &'e [sm::Node],
        own: Styled<'_>,
    ) -> (Vec<Part>, Vec<&'e sm::Element>, Vec<sm::Node>) {
        let mut out = (Vec::new(), Vec::new(), Vec::new());
        for node in nodes {
            match node {
                sm::Node::Element(element) => match self.part(element, own, Ask::default()) {
                    Some(part) => {
                        out.0.push(part);
                        out.1.push(element);
                    }
                    None => {
                        let mut aside = node.clone();
                        self.node(&mut aside, own, false);
                        out.2.push(aside);
                    }
                },
                sm::Node::Fragment(fragment) => {
                    let inner = self.parts(&fragment.children, own);
                    out.0.extend(inner.0);
                    out.1.extend(inner.1);
                    out.2.extend(inner.2);
                }
                _ => {}
            }
        }
        out
    }

    /// An element as a part of the box around it, or nothing when it takes no place there.
    pub(super) fn part(
        &mut self,
        element: &sm::Element,
        around: Styled<'_>,
        ask: Ask,
    ) -> Option<Part> {
        let (style, env) = self.style(element, around.style, around.env);
        let own = Styled { style: &style, env };
        let display = display_of(element, &style);
        if matches!(display.as_str(), "none" | "contents") || out_of_flow(&style) {
            return None;
        }
        self.notes.element(element, &style, &display);
        if own.has_percentage() {
            let reason = "a percentage inside a formula counts as zero or as not declared";
            self.notes.reason(&element.id, reason);
        }
        let content = if is_math(&display) {
            self.content(element, own, ask)
        } else {
            None
        };
        Some(match content {
            Some(content) => content.boxed(element, own, &mut self.notes),
            None => self.foreign(element, own, around),
        })
    }

    /// The content of an element of a formula, or nothing for a token that is laid out as a
    /// block because it holds elements.
    fn content(&mut self, element: &sm::Element, own: Styled<'_>, ask: Ask) -> Option<Content> {
        if is_token(&element.tag) {
            self.token(element, own, ask)
        } else if element.tag == "mspace" {
            Some(self.space(element, own))
        } else {
            Some(self.arranged(element, own, ask.target))
        }
    }
}

/// The parts of a formula in it are placed from its corner.
fn keep_position(element: &sm::Element, out: &mut sm::Element) {
    let insets = [P::Position, P::Left, P::Right, P::Top, P::Bottom];
    let own: Vec<_> = element
        .style
        .iter()
        .filter(|entry| insets.contains(&entry.property))
        .cloned()
        .collect();
    if !own.iter().any(|entry| entry.property == P::Position) {
        declare(out, P::Position, word("relative"));
        return;
    }
    out.style.extend(own);
}

/// The content of a formula in a box as wide as the border box around it. Chrome 161 finds the
/// middle in that width, but counts it from the start of the content box.
fn between_edges(own: Styled<'_>, content: sm::Element) -> Vec<sm::Element> {
    let edges = own.edges();
    let wider = edges.before() + edges.after() - edges.margin.left - edges.margin.right;
    if wider == 0.0 {
        return vec![content];
    }
    let mut around = helper(&content, "div");
    declare(&mut around, P::Display, word("block"));
    declare(&mut around, P::MarginEnd, px(-wider, own.env.zoom));
    // The formula is still as wide as its content where that decides its width.
    let mut width = helper(&around, "div");
    width.style = content.style.clone();
    declare(&mut width, P::Height, px(0.0, own.env.zoom));
    around.children = vec![sm::Node::Element(content)];
    vec![around, width]
}

/// A cell of a table with its children in one row (§3.5.3). The row is on a line of its own
/// that is only as large as the row. That line is a block, which the `-webkit-` values of
/// `text-align` place in the cell and the others leave at its start.
fn one_formula(cell: &sm::Element, own: Styled<'_>) -> sm::Element {
    let zoom = own.env.zoom;
    let mut line = helper(cell, "div");
    declare(&mut line, P::Display, word("block"));
    declare(&mut line, P::Width, word("max-content"));
    declare(&mut line, P::FontSize, px(0.0, zoom));
    declare(&mut line, P::LineHeight, px(0.0, zoom));
    let mut row = helper(&line, "mrow");
    declare(&mut row, P::Display, word("math"));
    declare(&mut row, P::FontSize, px(own.font_size(), zoom));
    let line_height = own.style.values.get(&P::LineHeight).cloned();
    declare(
        &mut row,
        P::LineHeight,
        line_height.unwrap_or_else(|| word("normal")),
    );
    row.children = cell.children.clone();
    line.children = vec![sm::Node::Element(row)];
    let mut out = cell.clone();
    out.children = vec![sm::Node::Element(line)];
    out
}
