//! Builds an element whose children are all inline content, or that has none, as one leaf.

use super::{builder::Builder, element_box::ElementBox, leaf::LeafSpec};
use crate::{
    engine::{
        atomic_baseline::Replaced,
        balance, ink_width,
        inline::{
            content::inline_content_for,
            edges::inline_box_extras,
            exclusion::Exclusion,
            item_bounds::inline_item_inside_laid_out_subtree,
            items::{InlineItem, InlineToken},
        },
        list_marker::list_marker_token,
        model_text::subtree_text,
        pretty,
        replaced::lengths::REPLACED_SIZE_UNKNOWN,
        style_values::keyword,
        text_fit,
        text_style::{specified_font_size_of, text_style},
        zoom::positive_zoom,
    },
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use taffy::{NodeId, prelude::Size};

/// CSS 2.1 §10.6.3 and §9.4.2: a box without children lays out no line box, so a
/// non-replaced block container, flex or grid container (block-level or atomic
/// inline) has zero content size. An empty inline box keeps its font's line, a
/// list item its marker line, and `br` its line break. Replaced elements and form
/// controls have intrinsic or UA-defined content and are left as they are.
fn has_no_content(boxed: &ElementBox<'_>) -> bool {
    let element = boxed.element;
    element.visual_children().is_empty()
        && boxed.intrinsic.is_none()
        && ![
            "br", "img", "svg", "video", "audio", "canvas", "iframe", "object", "embed", "input",
            "textarea", "select", "button", "meter", "progress",
        ]
        .iter()
        .any(|tag| element.tag.eq_ignore_ascii_case(tag))
        && boxed.list_marker.is_none()
        && matches!(
            boxed.display(),
            "block"
                | "flow-root"
                | "flex"
                | "grid"
                | "inline-block"
                | "inline-flex"
                | "inline-grid"
                | "table-cell"
                | "table-caption"
        )
}

/// Marks the tokens of a block whose lines are balanced or broken with an eye on the last one.
fn choose_line_breaks(
    boxed: &ElementBox<'_>,
    font_size: f64,
    items: &[InlineItem],
    tokens: &mut [InlineToken],
) {
    // Multi-column layout fragments these lines into column boxes whose
    // per-column breaking this pass does not model, so no strategy applies.
    let multicol = [
        sm::StyleProperty::ColumnCount,
        sm::StyleProperty::ColumnWidth,
    ]
    .iter()
    .any(|property| boxed.style.values.contains_key(property));
    if boxed.display() != "block" || multicol {
        return;
    }
    let pretty = pretty::eligible(&boxed.style, items, tokens);
    let balance = balance::eligible(&boxed.style, tokens)
        .then(|| balance::line_cost(&boxed.style, font_size));
    if pretty || balance.is_some() {
        for token in tokens {
            token.pretty = pretty;
            token.balance = balance;
        }
    }
}

/// A requested line-break strategy that this line builder cannot apply must
/// not silently fall back to greedy geometry: Chrome would break those lines
/// differently, so the box stays unresolved with the reason. A mode that
/// never soft-wraps makes the strategy inert, and a run whose hard-break
/// segments each hold at most one word offers no break choice, so greedy
/// and balanced lines coincide there.
fn unsupported_line_breaks(style: &ComputedStyle, tokens: &[InlineToken]) -> Option<String> {
    let strategy = keyword(&style.values, sm::StyleProperty::LineBreakStrategy)
        .filter(|value| matches!(*value, "balance" | "pretty"))?;
    let wrap_allowed = !matches!(
        keyword(&style.values, sm::StyleProperty::WhiteSpace),
        Some("nowrap" | "pre")
    );
    let applied = tokens
        .first()
        .is_some_and(|token| token.pretty || token.balance.is_some());
    let mut words_in_segment = 0usize;
    let break_choice_exists = tokens.iter().any(|token| {
        if token.hard_break {
            words_in_segment = 0;
            return false;
        }
        if !token.space {
            words_in_segment += 1;
        }
        words_in_segment > 1
    });
    (wrap_allowed && !applied && break_choice_exists).then(|| {
        format!(
            "lineBreakStrategy: line-break strategy {strategy} is not supported for this inline content"
        )
    })
}

/// A line box holding a replaced box of unknown size has an unknown height.
fn holds_replaced_of_unknown_size(items: &[InlineItem]) -> bool {
    items.iter().enumerate().any(|(index, item)| {
        !inline_item_inside_laid_out_subtree(items, index)
            && item
                .unresolved
                .iter()
                .any(|reason| reason.starts_with(REPLACED_SIZE_UNKNOWN))
    })
}

impl Builder<'_> {
    /// The items and tokens of inline nodes. Text in an element with `display: none` has no
    /// lines (CSS Display 3 §2.5), and a page can hold its whole style sheet in one.
    pub(super) fn inline_content(
        &mut self,
        nodes: &[sm::Node],
        style: &ComputedStyle,
    ) -> (Vec<InlineItem>, Vec<InlineToken>) {
        let only_text = nodes.iter().all(|node| matches!(node, sm::Node::Text(_)));
        if self.undisplayed && only_text {
            return (Vec::new(), Vec::new());
        }
        inline_content_for(nodes, style, self.env, self.measurer, self.known)
    }

    pub(super) fn build_inline_leaf(&mut self, mut boxed: ElementBox<'_>, inline: bool) -> NodeId {
        let element = boxed.element;
        let mut text = subtree_text(element.visual_children());
        if let Some(marker) = boxed.list_marker.as_ref().filter(|marker| !marker.outside) {
            text.insert_str(0, &marker.text);
        }
        let text_style = text_style(&boxed.style, self.env);
        let (items, mut tokens) = if inline {
            self.inline_content(element.visual_children(), &boxed.style)
        } else {
            (Vec::new(), Vec::new())
        };
        if let Some(marker) = boxed.list_marker.as_ref() {
            tokens.insert(0, list_marker_token(marker, &boxed.style, self.measurer));
        }
        text_fit::plan(
            text_fit::Rule::of(&boxed.style, self.env),
            &items,
            &mut tokens,
            self.measurer,
        );
        if let Some(first) = tokens.first_mut() {
            first.exclusion = Exclusion::of(&boxed.style).map(std::sync::Arc::new);
        }
        ink_width::plan(&boxed.style, &mut tokens, self.measurer);
        if !text_fit::limits_height(&boxed.style, self.env) {
            boxed.style.unresolved.push(text_fit::HEIGHT.to_owned());
        }
        choose_line_breaks(&boxed, text_style.font.size, &items, &mut tokens);
        let unsupported = unsupported_line_breaks(&boxed.style, &tokens);
        boxed.style.unresolved.extend(unsupported);
        if holds_replaced_of_unknown_size(&items) {
            let reason = format!("inline content: {REPLACED_SIZE_UNKNOWN}");
            if !boxed.style.unresolved.contains(&reason) {
                boxed.style.unresolved.push(reason);
            }
        }
        let align = keyword(&boxed.style.values, sm::StyleProperty::TextAlign).map(str::to_owned);
        let no_content = has_no_content(&boxed);
        let node = self.leaf(LeafSpec {
            id: element.id.clone(),
            kind: "element".to_owned(),
            tag: Some(element.tag.clone()),
            style: &boxed.style,
            text,
            text_style,
            intrinsic: boxed.intrinsic,
            inline_items: items,
            inline_tokens: tokens,
            list_marker: boxed.list_marker,
            inline_align: align,
            parent: boxed.parent,
            measure_insets: Size {
                width: 0.0,
                height: 0.0,
            },
        });
        if no_content && let Some(context) = self.tree.get_node_context_mut(node) {
            context.no_content = true;
        }
        if boxed.intrinsic.is_some() {
            self.note_control_baseline(element, &boxed.style, node);
        }
        self.record_image_view_box(element, &boxed.style, node);
        if let Some(part) = boxed.part {
            self.table_parts.insert(u64::from(node), part);
        }
        node
    }

    /// A row or a grid stands a form control on the text in it.
    fn note_control_baseline(
        &mut self,
        element: &sm::Element,
        style: &ComputedStyle,
        node: NodeId,
    ) {
        let font_size = specified_font_size_of(style, self.env, self.env.root_font_size);
        let (_, _, top, bottom) = inline_box_extras(style, self.env, font_size);
        let baseline = Replaced::of(
            element,
            &text_style(style, self.env),
            (top, bottom),
            positive_zoom(self.env.zoom),
            self.measurer,
        );
        if let Some(context) = self.tree.get_node_context_mut(node) {
            context.control_baseline = Some(baseline);
        }
    }
}
