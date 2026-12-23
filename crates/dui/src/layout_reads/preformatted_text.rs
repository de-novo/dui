//! Bounds the height of plain preformatted text from its line count.

use super::{
    context::Context,
    elements::{horizontal_axis, literal_text},
    own_geometry::{may_transform_overflow, unresolved_style_may_affect_layout},
    proof::Taint,
    rects::EPSILON,
    style_values::{
        final_declaration, keyword_is_auto, same_concrete_winner, style_value, value_unresolved,
    },
};
use dui_core::source_model as sm;
use dui_layout::{BoxNode, TextLineFragment};
use std::collections::BTreeSet;

fn vertical_align_length_value(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Length { .. } | sm::StyleValue::Clamp { .. } => true,
        sm::StyleValue::Token {
            resolved: Some(resolved),
            ..
        } => vertical_align_length_value(resolved),
        _ => false,
    }
}

/// `dui-layout` currently proves vertical-align lengths only for inline-level replaced
/// elements whose object box participates as one atomic inline item. The same value on a
/// non-replaced inline box, an atomic inline container, or a table cell follows different
/// baseline/alignment rules and must stay unknown rather than being silently ignored.
fn vertical_align_length_unproven(display: &str, tag: &str) -> bool {
    let applies = matches!(
        display,
        "inline" | "inline-block" | "inline-flex" | "inline-grid" | "inline-table" | "table-cell"
    );
    let implemented =
        matches!(tag, "img" | "canvas" | "svg") && matches!(display, "inline" | "inline-block");
    applies && !implemented
}

/// A font-independent line height in the expanded computed-style evidence. A hard-break
/// line with no text has no fragment whose metrics can be checked, so its height is
/// evidence only when the computed line height is an absolute length or a number applied
/// to an absolute font size (CSS 2.1 §10.8). Other unit dependencies stay unknown here.
fn explicit_text_independent_line_height(element: &sm::Element) -> Option<f64> {
    let declaration = final_declaration(element, sm::StyleProperty::LineHeight)?;
    if declaration.when.is_some() || value_unresolved(&declaration.value) {
        return None;
    }
    match &declaration.value {
        sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        } if value.is_finite() && *value > 0.0 => Some(*value),
        sm::StyleValue::Number { value } if value.is_finite() && *value > 0.0 => {
            let font_size = final_declaration(element, sm::StyleProperty::FontSize)?;
            if font_size.when.is_some() || value_unresolved(&font_size.value) {
                return None;
            }
            let sm::StyleValue::Length {
                value: size,
                unit: sm::LengthUnit::Px,
            } = &font_size.value
            else {
                return None;
            };
            (size.is_finite() && *size > 0.0).then_some(value * size)
        }
        _ => None,
    }
}

/// The first direct line-box baseline of the list item's principal box. Text from
/// descendant block boxes is deliberately not evidence: CSS aligns an outside marker
/// with the first baseline of the item's contents, and the nested-block cases are not
/// yet a proven subset here.
pub(super) fn direct_first_line_baseline(node: &BoxNode) -> Option<f64> {
    let first = node.text_lines.iter().map(|line| line.line).min()?;
    let mut baseline = 0.0f64;
    let mut content = false;
    for fragment in node.text_lines.iter().filter(|line| line.line == first) {
        if !fragment.baseline.is_finite() {
            return None;
        }
        baseline = baseline.max(fragment.baseline);
        content |= fragment
            .text
            .chars()
            .any(|character| !character.is_whitespace());
    }
    (content && baseline.is_finite() && baseline > 0.0).then_some(baseline)
}

/// Whether a winning declaration cannot make the vertical size of a non-atomic inline
/// box depend on approximate horizontal advances. Some allowed typographic values still
/// change the line-box height directly; the fragments carry those vertical metrics. The
/// proof relies on ordinary inline text being unable to change line breaking in
/// `white-space: pre`.
fn plain_inline_height_neutral_declaration(declaration: &sm::StyleDeclaration) -> bool {
    use sm::StyleProperty as P;
    // Paint-only values never move or size a box, whatever condition or resolution the
    // winner carries; only geometry-affecting properties need a proven unconditional value.
    if !dui_layout::property_affects_geometry(declaration.property) {
        return true;
    }
    if declaration.when.is_some() || value_unresolved(&declaration.value) {
        return false;
    }
    match declaration.property {
        P::Display => matches!(
            &declaration.value,
            sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("inline")
        ),
        P::Position => matches!(
            &declaration.value,
            sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("static")
        ),
        P::Float | P::Clear => matches!(
            &declaration.value,
            sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("none")
        ),
        P::VerticalAlign => matches!(
            &declaration.value,
            sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("baseline")
        ),
        // Typographic values can change the exact height of the line box, but never
        // through approximate horizontal advances while wrapping is forbidden. The
        // fragments below carry the resulting vertical metrics. `caption-side`,
        // `border-spacing` and the list-style properties inherit into every element
        // but apply only to table captions, tables and list items, none of which a
        // plain inline box can be. `white-space` itself is different: anything other
        // than `pre` can reintroduce width-dependent soft wrapping and is rejected.
        // Conditional or unresolved winners were discarded before this match. The
        // shaped feature and variation-axis unions belong to the same class: soft
        // wrapping is suppressed in `pre` (CSS Text 3 section 4.1) and shaping never
        // changes the character sequence, so no break opportunity can appear or
        // disappear with the advance width, and with the explicit uniform line height
        // the fragments verify below the logical inline box height is the line height
        // itself regardless of what the shaped font metrics are (CSS 2.1 section 10.8).
        P::FontFamily
        | P::FontSize
        | P::FontWeight
        | P::FontStyle
        | P::FontFeatures
        | P::FontVariationAxes
        | P::LineHeight
        | P::LetterSpacing
        | P::WordSpacing
        | P::TextAlign
        | P::TextTransform
        | P::CaptionSide
        | P::BorderSpacing
        | P::ListStyleType
        | P::ListStyleImage
        | P::ListStylePosition => true,
        P::WhiteSpace => matches!(
            &declaration.value,
            sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("pre")
        ),
        P::OverflowWrap | P::WordBreak => matches!(
            &declaration.value,
            sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("normal")
        ),
        P::MarginTop
        | P::MarginBottom
        | P::MarginStart
        | P::MarginEnd
        | P::PaddingTop
        | P::PaddingBottom
        | P::PaddingStart
        | P::PaddingEnd
        | P::BorderTopWidth
        | P::BorderRightWidth
        | P::BorderBottomWidth
        | P::BorderLeftWidth
        | P::BorderWidth => matches!(
            &declaration.value,
            sm::StyleValue::Length { value, .. } if value.abs() <= EPSILON
        ),
        _ => false,
    }
}

impl<'a> Context<'a> {
    pub(super) fn vertical_align_length_unproven(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return false;
        };
        let Some(value) = style_value(entry.element, sm::StyleProperty::VerticalAlign) else {
            return false;
        };
        if !vertical_align_length_value(value) {
            return false;
        }
        let display = self
            .display_value(id)
            .unwrap_or_else(|| "inline".to_owned())
            .to_ascii_lowercase();
        vertical_align_length_unproven(&display, &entry.element.tag.to_ascii_lowercase())
    }

    /// Validate one non-atomic inline subtree whose text participates in the parent
    /// preformatted line. Such a subtree has no CSS principal border box of its own;
    /// an engine bookkeeping box is only consistency evidence. With no geometry-affecting
    /// declarations beyond vertical text metrics, it cannot alter line breaking or the
    /// parent block's vertical bounds when only horizontal advances are approximate.
    fn collect_plain_preformatted_inline_text(
        &self,
        id: &str,
        element: &sm::Element,
        text_ids: &mut BTreeSet<String>,
        break_count: &mut usize,
        line_bounds: Option<(f64, f64)>,
        break_reference: &sm::Element,
    ) -> bool {
        use sm::StyleProperty as P;
        let is_break = element.tag.eq_ignore_ascii_case("br");
        if may_transform_overflow(element)
            || !horizontal_axis(&self.elements, id)
            || self.position(id) != "static"
            || self.may_float(id)
            || element.generated_text.is_some()
        {
            return false;
        }
        let display = self
            .style_keyword(id, P::Display)
            .unwrap_or_else(|| dui_layout::default_display(&element.tag));
        if display != "inline" {
            return false;
        }
        // A break has no text fragment whose metrics can be checked. Keep its font and
        // line height identical to the block's so an empty break line cannot silently
        // use a different height.
        if is_break
            && ![P::FontSize, P::LineHeight]
                .into_iter()
                .all(|property| same_concrete_winner(element, break_reference, property))
        {
            return false;
        }
        if is_break {
            if !element.children.is_empty() || self.boxes.contains_key(id) {
                return false;
            }
        } else {
            if self.fact(id).and_then(|fact| fact.inline_item) != Some(false) {
                return false;
            }
            if let Some(item) = self.boxes.get(id) {
                let Some((line_top, line_bottom)) = line_bounds else {
                    return false;
                };
                if !item.y.is_finite()
                    || !item.height.is_finite()
                    || item.y < line_top - EPSILON
                    || item.y + item.height > line_bottom + EPSILON
                {
                    return false;
                }
            }
        }
        if self.fact(id).is_some_and(|fact| fact.moved)
            || !element
                .style
                .iter()
                .all(plain_inline_height_neutral_declaration)
            || element.unmodeled_style.iter().any(|style| {
                dui_css::property_effects::classify(&style.css_property).affects_layout
            })
            || element
                .unresolved_style
                .iter()
                .any(|style| unresolved_style_may_affect_layout(style, false))
        {
            return false;
        }
        if is_break {
            *break_count += 1;
            return true;
        }
        for child in &element.children {
            match child {
                sm::Node::Text(text) => {
                    let Some(content) = literal_text(&text.parts) else {
                        return false;
                    };
                    if content.contains(['\n', '\r', '\u{000c}']) {
                        return false;
                    }
                    if !content.is_empty() {
                        text_ids.insert(text.id.clone());
                    }
                }
                sm::Node::Element(child_element) => {
                    if !self.collect_plain_preformatted_inline_text(
                        &child_element.id,
                        child_element,
                        text_ids,
                        break_count,
                        line_bounds,
                        break_reference,
                    ) {
                        return false;
                    }
                }
                _ => return false,
            }
        }
        true
    }

    /// In a non-wrapping preformatted block, plain inline text cannot acquire extra
    /// line boxes when approximate glyph advances change. When every inline descendant
    /// is height-neutral, the block border-box bottom is therefore vertical evidence even
    /// though its inline overflow width is not. Keep the proof deliberately narrower
    /// than the single-run replacement-image path below: every text-carrying fragment
    /// must be on explicit line zero, with no generated or atomic inline content. Hard
    /// breaks may add empty lines because their count is independent of inline width,
    /// but only when their height is independent of font metrics too.
    fn plain_preformatted_text_height_bounded(&self, id: &str, node: &BoxNode) -> bool {
        use sm::StyleProperty as P;
        if self.display(id) != Some("block")
            || !horizontal_axis(&self.elements, id)
            || self.style_keyword(id, P::WhiteSpace) != Some("pre")
        {
            return false;
        }
        let content_top = node.border.top + node.padding.top;
        let content_bottom = node.height - node.border.bottom - node.padding.bottom;
        let mut fragment_text_ids = BTreeSet::new();
        for fragment in &node.text_lines {
            if fragment.line != 0
                || fragment.text.is_empty()
                || fragment.text.contains(['\n', '\r', '\u{000c}'])
                || fragment.style.white_space != "pre"
                || fragment.style.line_height.is_none_or(|height| {
                    !height.is_finite()
                        || height <= 0.0
                        || (height - fragment.height).abs() > EPSILON
                })
                || !fragment.y.is_finite()
                || !fragment.height.is_finite()
                || fragment.y < content_top - EPSILON
                || fragment.y + fragment.height > content_bottom + EPSILON
            {
                return false;
            }
            let Some(text_id) = fragment.node_id.as_deref() else {
                return false;
            };
            fragment_text_ids.insert(text_id.to_owned());
        }
        let line_bounds = (!node.text_lines.is_empty()).then(|| {
            let top = node.y
                + node
                    .text_lines
                    .iter()
                    .map(|fragment| fragment.y)
                    .fold(f64::INFINITY, f64::min);
            let bottom = node.y
                + node
                    .text_lines
                    .iter()
                    .map(|fragment| fragment.y + fragment.height)
                    .fold(f64::NEG_INFINITY, f64::max);
            (top, bottom)
        });
        let mut source_text_ids = BTreeSet::new();
        let mut break_count = 0usize;
        let Some(entry) = self.elements.get(id) else {
            return false;
        };
        let block_element = entry.element;
        let empty_line_height = explicit_text_independent_line_height(block_element).is_some();
        for child in &block_element.children {
            match child {
                sm::Node::Text(text) => {
                    let Some(content) = literal_text(&text.parts) else {
                        return false;
                    };
                    if content.contains(['\n', '\r', '\u{000c}']) {
                        return false;
                    }
                    if !content.is_empty() {
                        source_text_ids.insert(text.id.clone());
                    }
                }
                sm::Node::Element(element) => {
                    if !self.collect_plain_preformatted_inline_text(
                        &element.id,
                        element,
                        &mut source_text_ids,
                        &mut break_count,
                        line_bounds,
                        block_element,
                    ) {
                        return false;
                    }
                }
                _ => return false,
            }
        }
        if source_text_ids != fragment_text_ids {
            return false;
        }
        if break_count > 0 && !empty_line_height {
            return false;
        }
        !source_text_ids.is_empty() || break_count > 0
    }

    // A single preformatted line cannot gain a second line when glyph
    // advances change. Its block bounds can be proven without trusting its
    // measured inline extent. Never use this for wrapping or multiline text.
    pub(super) fn bounded_text_line(&mut self, id: &str, node: &BoxNode, contained: bool) -> bool {
        if self.plain_preformatted_text_height_bounded(id, node) {
            return true;
        }
        let nested_run;
        let run = match node.text_lines.as_slice() {
            [run] => run,
            [] => {
                nested_run = self.nested_text_run(id, node);
                match &nested_run {
                    Some(run) => run,
                    None => return false,
                }
            }
            _ => return false,
        };
        if !self.single_preformatted_line(id, node, run) {
            return false;
        }
        let children = &self.elements[id].element.children;
        let mut text_seen = false;
        for (index, child) in children.iter().enumerate() {
            match child {
                sm::Node::Text(t)
                    if !text_seen && literal_text(&t.parts).as_deref() == Some(&run.text) =>
                {
                    text_seen = true
                }
                sm::Node::Element(el) => {
                    if index + 1 == children.len() && self.plain_final_break(el) {
                        continue;
                    }
                    let Some(item) = self.item_inside_line(el, node, run) else {
                        return false;
                    };
                    if !text_seen && self.holds_line_text(el, item, run) {
                        text_seen = true;
                    } else if !self.zero_width_image(el, item, contained) {
                        return false;
                    }
                }
                _ => return false,
            }
        }
        text_seen
    }

    /// The only text line of the only atomic inline child that has one, in the coordinates of
    /// the box.
    fn nested_text_run(&mut self, id: &str, node: &BoxNode) -> Option<TextLineFragment> {
        let mut nested_run = None;
        for child in &self.elements[id].element.children {
            let sm::Node::Element(element) = child else {
                continue;
            };
            let key = &element.id;
            let inline_atomic = self
                .fact(key)
                .is_some_and(|fact| fact.inline_item == Some(true));
            if !inline_atomic {
                continue;
            }
            let Some(item) = self.proven_box(key) else {
                continue;
            };
            let [fragment] = item.text_lines.as_slice() else {
                continue;
            };
            if nested_run.is_some() {
                return None;
            }
            let mut fragment = fragment.clone();
            fragment.x += item.x - node.x;
            fragment.y += item.y - node.y;
            fragment.baseline += item.y - node.y;
            nested_run = Some(fragment);
        }
        nested_run
    }

    /// The run is the first and only line of a `white-space: pre` block and lies in its
    /// content box.
    fn single_preformatted_line(&self, id: &str, node: &BoxNode, run: &TextLineFragment) -> bool {
        use sm::StyleProperty as P;
        let broken = self.display(id) != Some("block")
            || !horizontal_axis(&self.elements, id)
            || self.style_keyword(id, P::WhiteSpace) != Some("pre")
            || run.style.white_space != "pre"
            || run.line != 0
            || run.text.is_empty()
            || run.text.contains(['\n', '\r', '\u{000c}'])
            || run
                .style
                .line_height
                .is_none_or(|h| !h.is_finite() || h <= 0.0 || (h - run.height).abs() > EPSILON)
            || !run.y.is_finite()
            || !run.height.is_finite()
            || run.y < node.border.top + node.padding.top - EPSILON
            || run.y + run.height
                > node.height - node.border.bottom - node.padding.bottom + EPSILON;
        !broken
    }

    /// A final break terminates the existing line. It has no independent rectangle and
    /// cannot stand for another line.
    fn plain_final_break(&mut self, el: &sm::Element) -> bool {
        use sm::StyleProperty as P;
        el.tag == "br"
            && !self.boxes.contains_key(&el.id)
            && self.local_proof(&el.id).taints == Taint::None
            && el.children.is_empty()
            && !may_transform_overflow(el)
            && [P::Position, P::Display, P::VerticalAlign]
                .into_iter()
                .all(|p| style_value(el, p).is_none())
    }

    /// The proven box of a child that cannot reach outside the line.
    fn item_inside_line(
        &mut self,
        el: &sm::Element,
        node: &BoxNode,
        run: &TextLineFragment,
    ) -> Option<&'a BoxNode> {
        let key = &el.id;
        let item = self.proven_box(key)?;
        let fact = self.fact(key)?;
        let outside = fact.moved
            || may_transform_overflow(el)
            // An out-of-flow box is a block, never an inline item.
            || (fact.inline_item != Some(true) && self.position(key) != "absolute")
            || fact.margin.top != 0.0
            || fact.margin.bottom != 0.0
            || item.y < node.y + run.y - EPSILON
            || item.y + item.height > node.y + run.y + run.height + EPSILON
            || !horizontal_axis(&self.elements, key)
            || self.may_float(key);
        (!outside).then_some(item)
    }

    /// A preformatted inline block of the height of the line that holds exactly its text.
    fn holds_line_text(&self, el: &sm::Element, item: &BoxNode, run: &TextLineFragment) -> bool {
        use sm::StyleProperty as P;
        let key = &el.id;
        let [sm::Node::Text(t)] = el.children.as_slice() else {
            return false;
        };
        self.position(key) == "static"
            && self.display(key) == Some("inline-block")
            && self.style_keyword(key, P::WhiteSpace) == Some("pre")
            && self.style_keyword(key, P::VerticalAlign) == Some("top")
            && (item.height - run.height).abs() <= EPSILON
            && literal_text(&t.parts).as_deref() == Some(&run.text)
    }

    /// A dimensioned zero-width inline image with no insets can stay inside the measured line.
    fn zero_width_image(&self, el: &sm::Element, item: &BoxNode, contained: bool) -> bool {
        use sm::StyleProperty as P;
        let key = &el.id;
        el.children.is_empty()
            && el.tag == "img"
            && item.width == 0.0
            && self.display(key) == Some("inline")
            && self.style_keyword(key, P::VerticalAlign) == Some("text-top")
            && [P::Top, P::Bottom, P::Left, P::Right]
                .into_iter()
                .all(|p| keyword_is_auto(style_value(el, p)))
            && matches!(
                style_value(el, P::Width),
                Some(sm::StyleValue::Length { value: 0.0, .. })
            )
            && matches!(
                style_value(el, P::Height),
                Some(sm::StyleValue::Length {
                    unit: sm::LengthUnit::Px | sm::LengthUnit::Em | sm::LengthUnit::Rem,
                    ..
                })
            )
            && (self.position(key) == "static" || (contained && self.position(key) == "absolute"))
    }
}

#[cfg(test)]
mod tests {
    use super::plain_inline_height_neutral_declaration;
    use crate::layout_reads::{
        proof::Proof,
        tests::{dependency_context, display, element, length_style, location, test_box},
    };
    use dui_core::source_model as sm;
    use dui_layout::LayoutFacts;

    #[test]
    fn preformatted_inline_proof_accepts_inapplicable_inherited_declarations() {
        // Inherited properties materialize on every element as computed winners,
        // including `border-spacing` and `caption-side`, which apply only to table
        // and table-caption boxes, and the list-style properties, which apply only
        // to list items. A plain inline box is never any of those, so carrying the
        // declaration cannot change the line height.
        let zero = sm::LengthExpressionNode::Dimension {
            value: 0.0,
            unit: sm::LengthUnit::Px,
        };
        let declaration =
            |property: sm::StyleProperty, value: sm::StyleValue| sm::StyleDeclaration {
                important: None,
                property,
                value,
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: sm::StyleSource {
                    syntax: sm::StyleSyntax::Stylesheet,
                    text: "test".to_owned(),
                    location: location(),
                },
            };
        for (property, value) in [
            (
                sm::StyleProperty::BorderSpacing,
                sm::StyleValue::BorderSpacing {
                    horizontal: zero.clone(),
                    vertical: zero.clone(),
                },
            ),
            (
                sm::StyleProperty::CaptionSide,
                sm::StyleValue::Keyword {
                    value: "top".to_owned(),
                },
            ),
            (
                sm::StyleProperty::ListStyleType,
                sm::StyleValue::Keyword {
                    value: "disc".to_owned(),
                },
            ),
        ] {
            assert!(
                plain_inline_height_neutral_declaration(&declaration(property, value)),
                "{property:?} is inapplicable to a plain inline box"
            );
        }
        assert!(
            !plain_inline_height_neutral_declaration(&declaration(
                sm::StyleProperty::Height,
                sm::StyleValue::Length {
                    value: 10.0,
                    unit: sm::LengthUnit::Px,
                },
            )),
            "an applicable geometry declaration still rejects"
        );
    }

    fn conditional_paint_only_declaration(
        property: sm::StyleProperty,
        css_property: &str,
        unresolved: bool,
        conditional: bool,
    ) -> sm::StyleDeclaration {
        sm::StyleDeclaration {
            important: None,
            property,
            value: if unresolved {
                sm::StyleValue::Unresolved {
                    text: format!("{css_property}: unproven cascade winner"),
                    reason: "test unresolved value".to_owned(),
                    refinement: None,
                }
            } else {
                sm::StyleValue::Keyword {
                    value: "solid".to_owned(),
                }
            },
            when: conditional.then_some(sm::Condition {
                min_width: None,
                max_width: None,
                interaction: Some(sm::Interaction::Focus),
                color_scheme: None,
                expr: None,
                equals: None,
                highlight: None,
            }),
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Stylesheet,
                text: format!("{css_property}:solid"),
                location: location(),
            },
        }
    }

    #[test]
    fn paint_only_condition_or_resolution_never_blocks_inline_height_proofs() {
        use sm::StyleProperty as P;
        // CSS Basic User Interface 4 §5: outlines paint outside the border box and never
        // move or size a box. A conditional or unresolved outline winner therefore stays
        // neutral to the inline-height proof, exactly like a resolved paint-only value;
        // only geometry-affecting properties may demand a proven unconditional winner.
        for unresolved in [false, true] {
            for conditional in [false, true] {
                for paint_only in [
                    P::OutlineStyle,
                    P::OutlineColor,
                    P::OutlineWidth,
                    P::OutlineOffset,
                ] {
                    let declaration = conditional_paint_only_declaration(
                        paint_only,
                        "outline-style",
                        unresolved,
                        conditional,
                    );
                    assert!(
                        plain_inline_height_neutral_declaration(&declaration),
                        "paint-only unresolved={unresolved} conditional={conditional}"
                    );
                }
            }
        }
        // The same evidence on a geometry-affecting property must still discard the proof.
        for (unresolved, conditional, expect_neutral) in [
            (false, false, true),
            (true, false, false),
            (false, true, false),
            (true, true, false),
        ] {
            let declaration = conditional_paint_only_declaration(
                P::FontSize,
                "font-size",
                unresolved,
                conditional,
            );
            assert_eq!(
                plain_inline_height_neutral_declaration(&declaration),
                expect_neutral,
                "font-size unresolved={unresolved} conditional={conditional}"
            );
        }
    }

    #[test]
    fn vertical_align_length_outside_inline_replaced_elements_is_not_proven() {
        let mut inline_block = element("inline-block", "span", Vec::new());
        display(&mut inline_block, "inline-block");
        length_style(
            &mut inline_block,
            sm::StyleProperty::VerticalAlign,
            "vertical-align",
            2.0,
            sm::LengthUnit::Px,
        );
        let mut icon = element("icon", "svg", Vec::new());
        display(&mut icon, "inline-block");
        length_style(
            &mut icon,
            sm::StyleProperty::VerticalAlign,
            "vertical-align",
            2.0,
            sm::LengthUnit::Px,
        );
        let mut block = element("block", "div", Vec::new());
        display(&mut block, "block");
        length_style(
            &mut block,
            sm::StyleProperty::VerticalAlign,
            "vertical-align",
            2.0,
            sm::LengthUnit::Px,
        );
        let mut root_element = element(
            "root",
            "main",
            vec![
                sm::Node::Element(inline_block),
                sm::Node::Element(icon),
                sm::Node::Element(block),
            ],
        );
        display(&mut root_element, "block");
        let root = sm::Node::Element(root_element);
        let facts = LayoutFacts::new();
        let root_box = test_box("root", "main", 0.0, 0.0, 100.0, 100.0, Vec::new());
        let inline_box = test_box("inline-block", "span", 0.0, 0.0, 10.0, 10.0, Vec::new());
        let icon_box = test_box("icon", "svg", 0.0, 10.0, 10.0, 10.0, Vec::new());
        let block_box = test_box("block", "div", 0.0, 20.0, 10.0, 10.0, Vec::new());
        let mut context = dependency_context(&root, &facts);
        context.boxes.insert("root".to_owned(), &root_box);
        context.boxes.insert("inline-block".to_owned(), &inline_box);
        context.boxes.insert("icon".to_owned(), &icon_box);
        context.boxes.insert("block".to_owned(), &block_box);
        assert!(
            matches!(
                context.compute_local_proof("inline-block").proof,
                Proof::Unproven(ref reason) if reason.contains("vertical-align length")
            ),
            "inline-block proof: {:?}",
            context.compute_local_proof("inline-block")
        );
        assert_eq!(context.compute_local_proof("icon").proof, Proof::Proven);
        assert_eq!(context.compute_local_proof("block").proof, Proof::Proven);
    }
}
