//! Decides whether wrapping rules can change the lines of an element.

use super::{
    context::Context,
    elements::{ElementEntry, horizontal_axis, literal_text},
    own_geometry::{may_transform_overflow, unresolved_style_may_affect_layout},
    rects::EPSILON,
    style_values::style_value,
    unmodeled_values::simple_css_keyword,
};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
struct OverflowWrapTextScan {
    relevant_text: bool,
    wrappable_text: bool,
    overflow: bool,
    unknown: bool,
}

pub(super) fn overflow_wrap_property(property: &str) -> bool {
    matches!(property, "overflow-wrap" | "word-wrap")
}

fn text_line_content_right(node: &BoxNode) -> f64 {
    let content_left = node.border.left + node.padding.left;
    let content_width = (node.width
        - node.border.left
        - node.border.right
        - node.padding.left
        - node.padding.right)
        .max(0.0);
    content_left + content_width
}

fn text_has_line_overflow(node: &BoxNode) -> bool {
    if node.text_lines.is_empty() {
        return false;
    }
    let content_right = text_line_content_right(node);
    node.text_lines
        .iter()
        .any(|fragment| fragment.x + fragment.width > content_right + EPSILON)
}

/// Whether overflowing text on a line is already reduced to a single ASCII unit. At that
/// point `overflow-wrap: break-word` cannot create any further useful break: even in Chrome
/// the unit must overflow a content box narrower than one glyph. Several nonempty fragments
/// on the same line are reducible because emergency breaks may occur inside the word even
/// across inline formatting boundaries.
fn text_line_overflow_is_irreducible(line: &[dui_layout::TextLineFragment]) -> bool {
    let mut units = line.iter().flat_map(|fragment| fragment.text.chars());
    let Some(ch) = units.next() else {
        return false;
    };
    units.next().is_none() && ch.is_ascii() && !ch.is_whitespace()
}

fn text_has_unproven_line_overflow(node: &BoxNode) -> bool {
    let content_right = text_line_content_right(node);
    // Layout emits contiguous lines. Never treat separated parts of one line as
    // independent irreducible glyphs if a producer breaks that invariant.
    if !content_right.is_finite() || !node.text_lines.is_sorted_by_key(|fragment| fragment.line) {
        return true;
    }
    node.text_lines
        .chunk_by(|a, b| a.line == b.line)
        .any(|line| {
            line.iter()
                .any(|f| !f.x.is_finite() || !f.width.is_finite() || f.width < 0.0)
                || (line.iter().any(|f| f.x + f.width > content_right + EPSILON)
                    && !text_line_overflow_is_irreducible(line))
        })
}

impl<'a> Context<'a> {
    fn overflow_wrap_winner(entry: &ElementEntry<'_>, inherited: Option<String>) -> Option<String> {
        // Expanded models carry the inherited computed value on every element. Prefer that
        // compiler fact over reconstructing the legacy `word-wrap` alias cascade here.
        if entry
            .element
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::OverflowWrap)
        {
            let keyword = entry
                .element
                .style
                .iter()
                .filter(|declaration| declaration.property == sm::StyleProperty::OverflowWrap)
                .rev()
                .find_map(|declaration| match &declaration.value {
                    sm::StyleValue::Keyword { value } => Some(value.as_str()),
                    _ => None,
                })?;
            return matches!(keyword, "normal" | "break-word" | "anywhere")
                .then(|| keyword.to_owned());
        }
        let mut winner = None::<String>;
        let mut conflicting = false;
        for unmodeled in entry
            .element
            .unmodeled_style
            .iter()
            .filter(|unmodeled| overflow_wrap_property(&unmodeled.css_property))
        {
            let raw = simple_css_keyword(&unmodeled.text)?;
            let next = match raw.as_str() {
                "initial" => Some("normal".to_owned()),
                "inherit" | "unset" => inherited.clone(),
                "revert" | "revert-layer" => return None,
                "normal" | "break-word" | "anywhere" => Some(raw),
                _ => return None,
            };
            if let Some(previous) = winner.as_ref()
                && *previous != next.clone().unwrap_or_default()
            {
                conflicting = true;
            }
            winner = next;
        }
        if conflicting {
            return None;
        }
        winner.or(inherited)
    }

    fn computed_overflow_wrap(&self, id: &str) -> Option<String> {
        let mut value = Some("normal".to_owned());
        let chain = self.chain(id);
        for current in chain.iter().rev() {
            let Some(entry) = self.elements.get(current) else {
                continue;
            };
            value = Some(Self::overflow_wrap_winner(entry, value)?);
        }
        value
    }

    // CSS Text 4 § text-wrap-style guarantees the ordinary line count
    // through five lines for balance. It does not guarantee their heights.
    // Only compare complete, evenly spaced direct lines in the same style.
    // Neither the glyph positions nor a nested inline is proven by this.
    fn balanced_block_extent(node: &BoxNode, content: &str) -> bool {
        let lines = &node.text_lines;
        if !(2..=5).contains(&lines.len()) || !content.is_ascii() {
            return false;
        }
        let style = &lines[0].style;
        let Some(height) = style.line_height.filter(|h| h.is_finite() && *h > 0.0) else {
            return false;
        };
        let content_height = node.height
            - node.border.top
            - node.border.bottom
            - node.padding.top
            - node.padding.bottom;
        if style.white_space != "normal"
            || !content_height.is_finite()
            || (content_height - height * lines.len() as f64).abs() > EPSILON
            || lines.iter().enumerate().any(|(n, line)| {
                line.line != n
                    || &line.style != style
                    || line.text.trim().is_empty()
                    || !line.y.is_finite()
                    || !line.height.is_finite()
                    || (line.y - lines[0].y - n as f64 * height).abs() > EPSILON
                    || (line.height - height).abs() > EPSILON
            })
        {
            return false;
        }
        lines
            .iter()
            .flat_map(|line| line.text.split_ascii_whitespace())
            .eq(content.split_ascii_whitespace())
    }

    // Each hard-break segment must fit one measured line. Balance has
    // no choice of break within such a segment. Check every run so a
    // clipped line or omitted inline cannot certify the following block.
    fn balanced_segments(&self, id: &str, element: &sm::Element) -> bool {
        let Some(node) = self.boxes.get(id) else {
            return false;
        };
        if !node.unresolved.is_empty()
            || node.text_lines.is_empty()
            || text_has_line_overflow(node)
            || [
                sm::StyleProperty::ColumnCount,
                sm::StyleProperty::ColumnWidth,
            ]
            .iter()
            .any(|p| style_value(element, *p).is_some())
        {
            return false;
        }
        let mut expected = vec![String::new()];
        let mut has_break = false;
        for child in &element.children {
            let parts = match child {
                sm::Node::Text(text) => &text.parts,
                sm::Node::Element(el) if el.tag == "br" && el.children.is_empty() => {
                    has_break = true;
                    if !matches!(self.position(&el.id), "static" | "relative")
                        || self.may_float(&el.id)
                        || el
                            .unresolved_style
                            .iter()
                            .any(|style| unresolved_style_may_affect_layout(style, false))
                    {
                        return false;
                    }
                    match style_value(el, sm::StyleProperty::Display) {
                        Some(sm::StyleValue::Keyword { value }) if value == "none" => {}
                        Some(sm::StyleValue::Keyword { value })
                            if value == "inline" || value == "block" =>
                        {
                            expected.push(String::new())
                        }
                        None => expected.push(String::new()),
                        _ => return false,
                    }
                    continue;
                }
                sm::Node::Element(el)
                    if self
                        .fact(&el.id)
                        .is_some_and(|f| f.inline_item == Some(false))
                        && !self.may_float(&el.id)
                        && self.position(&el.id) == "static"
                        && !may_transform_overflow(el) =>
                {
                    let [sm::Node::Text(text)] = el.children.as_slice() else {
                        return false;
                    };
                    &text.parts
                }
                _ => return false,
            };
            let Some(text) = literal_text(parts) else {
                return false;
            };
            if let Some(last) = expected.last_mut() {
                last.push_str(&text);
            }
        }
        if !has_break || expected.iter().any(|v| v.trim().is_empty()) {
            return false;
        }
        let Some(height) = node.text_lines[0]
            .style
            .line_height
            .filter(|h| h.is_finite() && *h > 0.0)
        else {
            return false;
        };
        let extent = node.height
            - node.padding.top
            - node.padding.bottom
            - node.border.top
            - node.border.bottom;
        if !extent.is_finite() || (extent - height * expected.len() as f64).abs() > EPSILON {
            return false;
        }
        let mut measured = vec![String::new(); expected.len()];
        for f in &node.text_lines {
            let Some(line) = measured.get_mut(f.line) else {
                return false;
            };
            if !matches!(f.style.white_space.as_str(), "normal" | "nowrap")
                || f.style.line_height != Some(height)
                || !f.x.is_finite()
                || !f.width.is_finite()
                || !f.y.is_finite()
                || !f.height.is_finite()
                || (f.height - height).abs() > EPSILON
                || (f.y - node.text_lines[0].y - f.line as f64 * height).abs() > EPSILON
            {
                return false;
            }
            line.push_str(&f.text);
        }
        measured.iter().zip(expected).all(|(got, want)| {
            got.split_ascii_whitespace()
                .eq(want.split_ascii_whitespace())
        })
    }

    // Use measured inline bounds for eligible pretty runs. Otherwise only
    // direct text can establish a single line or a balanced block extent.
    // The expanded model carries the cascade winner as `lineBreakStrategy`;
    // both the wrapping mode and the strategy are resolved longhands now, so
    // no raw shorthand evidence is needed here.
    pub(super) fn wrap_style_preserves_box(&self, id: &str, element: &sm::Element) -> bool {
        let mut strategies = element
            .style
            .iter()
            .filter(|s| s.property == sm::StyleProperty::LineBreakStrategy);
        let Some(strategy) = strategies.next() else {
            return false;
        };
        let sm::StyleValue::Keyword {
            value: strategy_keyword,
        } = &strategy.value
        else {
            return false;
        };
        if strategies.next().is_some()
            || strategy.when.is_some()
            || !matches!(strategy_keyword.as_str(), "balance" | "pretty")
            || self.display(id) != Some("block")
            || !horizontal_axis(&self.elements, id)
        {
            return false;
        }
        // The computed wrapping mode must be normal. An absent winner is the
        // initial value; a present one must be a single unconditional keyword.
        let mut modes = element
            .style
            .iter()
            .filter(|s| s.property == sm::StyleProperty::WhiteSpace);
        if let Some(mode) = modes.next()
            && (modes.next().is_some()
                || mode.when.is_some()
                || !matches!(&mode.value, sm::StyleValue::Keyword { value } if value == "normal"))
        {
            return false;
        }
        if self.fact(id).is_some_and(|f| f.pretty_wrapped) {
            return self.boxes.get(id).is_some_and(|node| {
                !node.text_lines.is_empty()
                    && !text_has_line_overflow(node)
                    && node.unresolved.is_empty()
                    && node.text_lines.iter().all(|f| {
                        f.x.is_finite()
                            && f.y.is_finite()
                            && f.y + f.height
                                <= node.height - node.border.bottom - node.padding.bottom + EPSILON
                            && f.width.is_finite()
                            && f.height.is_finite()
                            && f.height > 0.0
                    })
            });
        }
        if strategy_keyword == "balance" && self.balanced_segments(id, element) {
            return true;
        }
        let [sm::Node::Text(text)] = element.children.as_slice() else {
            return false;
        };
        let Some(content) = literal_text(&text.parts) else {
            return false;
        };
        let Some(node) = self.boxes.get(id) else {
            return false;
        };
        if node.text_lines.is_empty()
            || text_has_line_overflow(node)
            || node
                .text_lines
                .iter()
                .any(|f| !f.width.is_finite() || !f.x.is_finite())
        {
            return false;
        }
        if node.text_lines.iter().any(|line| line.line != 0) {
            return strategy_keyword == "balance"
                && node.unresolved.is_empty()
                && [
                    sm::StyleProperty::ColumnCount,
                    sm::StyleProperty::ColumnWidth,
                ]
                .into_iter()
                .all(|p| style_value(element, p).is_none())
                && element
                    .unmodeled_style
                    .iter()
                    .all(|s| !dui_css::property_effects::classify(&s.css_property).affects_layout)
                && Self::balanced_block_extent(node, &content);
        }
        let rendered: String = node.text_lines.iter().map(|f| f.text.as_str()).collect();
        !rendered.is_empty() && rendered == content.trim_matches([' ', '\t', '\r', '\n', '\x0c'])
    }

    fn wrapping_allows_wrap(&self, id: &str) -> bool {
        !matches!(
            self.style_keyword(id, sm::StyleProperty::WhiteSpace),
            Some("nowrap" | "pre")
        )
    }

    fn hidden_by_display(&self, id: &str) -> bool {
        let mut current = Some(id.to_owned());
        while let Some(candidate) = current {
            if self
                .facts
                .get(&candidate)
                .and_then(|fact| fact.display.as_deref())
                == Some("none")
            {
                return true;
            }
            current = self
                .elements
                .get(&candidate)
                .and_then(|entry| entry.parent.clone());
        }
        false
    }

    /// A block may lay out direct text in several anonymous children. Folded
    /// inlines and flex text items can also have a different formatting owner.
    /// Use the source text ID on the actual lines, never an unrelated ancestor.
    fn direct_text_fits(&self, element: &sm::Element) -> bool {
        let index = self.text_fits.get_or_init(|| {
            let mut fits = BTreeMap::new();
            for &node in self
                .boxes
                .values()
                .filter(|node| !node.text_lines.is_empty())
            {
                let safe = !text_has_unproven_line_overflow(node);
                for fragment in &node.text_lines {
                    if let Some(id) = fragment.node_id.as_deref()
                        && !fragment.text.trim().is_empty()
                    {
                        *fits.entry(id).or_insert(true) &= safe;
                    }
                }
            }
            fits
        });
        element.children.iter().all(|child| {
            let sm::Node::Text(text) = child else {
                return true;
            };
            literal_text(&text.parts).is_some_and(|content| {
                content.trim().is_empty() || index.get(text.id.as_str()) == Some(&true)
            })
        })
    }

    /// Scan the text that can inherit this element's `overflow-wrap` value. Text inside a
    /// closed select control is not ordinary document inline content here: option labels only
    /// feed the control's unwrapped measurement, and `break-word` neither changes max-content
    /// advances nor creates min-content opportunities (CSS Text 3 §5.4). Descendants that
    /// override the inherited value are likewise outside this declaration's effect.
    fn scan_overflow_wrap_text(
        &self,
        id: &str,
        inherited: Option<String>,
        inside_select: bool,
        target: &str,
        scan: &mut OverflowWrapTextScan,
    ) {
        if self.hidden_by_display(id) {
            return;
        }
        let Some(entry) = self.elements.get(id) else {
            return;
        };
        if entry.inside_svg {
            // SVG text/title content is not part of the HTML inline formatting context. Its
            // geometry is proved (or left unknown) by the SVG viewport/shape path instead.
            return;
        }
        let Some(computed) = Self::overflow_wrap_winner(entry, inherited) else {
            scan.unknown = true;
            return;
        };
        let tag = entry.element.tag.as_str();
        let control_text = inside_select || matches!(tag, "select" | "option" | "optgroup");
        if entry.has_text && !control_text {
            match computed.as_str() {
                value if value == target => {
                    scan.relevant_text = true;
                    if self.wrapping_allows_wrap(id) {
                        scan.wrappable_text = true;
                        if !self.direct_text_fits(entry.element) {
                            scan.overflow = true;
                        }
                    }
                }
                // A descendant with a different winner is assessed separately.
                "normal" | "break-word" | "anywhere" => {}
                _ => scan.unknown = true,
            }
        }
        for child in self.element_children(id) {
            self.scan_overflow_wrap_text(
                &child,
                Some(computed.clone()),
                control_text,
                target,
                scan,
            );
        }
    }

    /// `overflow-wrap: normal` adds no break opportunities by definition. `break-word`
    /// only adds breaks when an otherwise unbreakable piece overflows a line where wrapping
    /// is enabled, and unlike `anywhere` those extra opportunities are excluded from
    /// min-content sizing (CSS Text 3 §5.4). The laid-out line fragments carry the measured
    /// advances; when no inheriting document text overflows, the declaration cannot change
    /// this layout.
    pub(super) fn overflow_wrap_has_no_layout_effect(&self, id: &str) -> bool {
        match self.computed_overflow_wrap(id).as_deref() {
            Some("normal") => true,
            Some("break-word") => {
                let mut scan = OverflowWrapTextScan::default();
                self.scan_overflow_wrap_text(
                    id,
                    Some("normal".to_owned()),
                    false,
                    "break-word",
                    &mut scan,
                );
                !scan.unknown && (!scan.relevant_text || !scan.wrappable_text || !scan.overflow)
            }
            _ => false,
        }
    }

    /// Conservative proof boundary for the parts of emergency wrapping the layout engine
    /// cannot yet implement. `break-word` layouts that no longer overflow are proven by
    /// their resulting geometry; remaining overflow can come from fragmented inline boxes,
    /// floats, non-ASCII grapheme clusters, or an impossible sub-character line width, so
    /// the effect is left unknown. The engine also flags unsupported intrinsic
    /// opportunities for `anywhere` on the box that owns the inline tokens.
    pub(super) fn modeled_overflow_wrap_unknown(&self, id: &str) -> Option<String> {
        let entry = self.elements.get(id)?;
        if entry
            .element
            .unmodeled_style
            .iter()
            .any(|unmodeled| overflow_wrap_property(&unmodeled.css_property))
        {
            // Legacy expanded models keep these declarations unmodeled and use the older
            // unmodeled-property proof path.
            return None;
        }
        if !entry
            .element
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::OverflowWrap)
        {
            return None;
        }
        let computed = self.computed_overflow_wrap(id)?;
        let parent_value = entry
            .parent
            .as_ref()
            .and_then(|parent| self.computed_overflow_wrap(parent))
            .unwrap_or_else(|| "normal".to_owned());
        if computed == parent_value {
            return None;
        }
        match computed.as_str() {
            "normal" => None,
            "break-word" | "anywhere" => {
                let mut scan = OverflowWrapTextScan::default();
                self.scan_overflow_wrap_text(
                    id,
                    Some("normal".to_owned()),
                    false,
                    &computed,
                    &mut scan,
                );
                if scan.unknown {
                    Some("overflow-wrap inheritance is ambiguous".to_owned())
                } else if scan.relevant_text && scan.wrappable_text && scan.overflow {
                    Some("overflow-wrap emergency wrapping is not proven".to_owned())
                } else {
                    None
                }
            }
            _ => Some("overflow-wrap computed value is unsupported".to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{text_has_line_overflow, text_has_unproven_line_overflow};
    use crate::layout_reads::tests::{
        dependency_context, element, keyword_style, literal, location, measured_line_box,
    };
    use dui_core::source_model as sm;
    use dui_layout::LayoutFacts;

    #[test]
    fn svg_title_text_does_not_trigger_overflow_wrap_unknowns() {
        let text = sm::Node::Text(sm::Text {
            id: "text".to_owned(),
            parts: vec![literal("unbreakablelongword")],
            location: location(),
        });
        let title = sm::Node::Element(element("title", "title", vec![text]));
        let svg = sm::Node::Element(element("svg", "svg", vec![title]));
        let mut root_element = element("root", "div", vec![svg]);
        keyword_style(
            &mut root_element,
            sm::StyleProperty::OverflowWrap,
            "word-wrap",
            "break-word",
        );
        let root = sm::Node::Element(root_element);
        let facts = LayoutFacts::new();
        let context = dependency_context(&root, &facts);
        assert_eq!(context.modeled_overflow_wrap_unknown("root"), None);
    }

    #[test]
    fn break_word_requires_all_direct_text_ids_and_all_their_fragments() {
        let text = |id: &str| {
            sm::Node::Text(sm::Text {
                id: id.to_owned(),
                parts: vec![literal("fits")],
                location: location(),
            })
        };
        let parent = element("parent", "div", vec![text("prefix"), text("suffix")]);
        let root = sm::Node::Element(parent.clone());
        let facts = LayoutFacts::new();
        let line = |id: &str, width: f64| {
            let mut node = measured_line_box();
            node.text_lines[0].node_id = Some(id.to_owned());
            node.width = width;
            node
        };
        for (id, width, expected) in [
            ("other", 40., false),
            ("suffix", 30., false),
            ("suffix", 40., true),
        ] {
            let first = line("prefix", 40.);
            let second = line(id, width);
            let mut context = dependency_context(&root, &facts);
            context.boxes.insert("parent".into(), &first);
            context.boxes.insert("anonymous".into(), &second);
            assert_eq!(context.direct_text_fits(&parent), expected);
        }
        // One fragment fits, but a second fragment of that source overflows.
        let prefix = line("prefix", 40.);
        let suffix = line("suffix", 40.);
        let overflow = line("suffix", 30.);
        let mut context = dependency_context(&root, &facts);
        context.boxes.insert("first".into(), &prefix);
        context.boxes.insert("second".into(), &overflow);
        context.boxes.insert("third".into(), &suffix);
        assert!(!context.direct_text_fits(&parent));
    }

    #[test]
    fn measured_text_lines_detect_unbreakable_overflow() {
        let mut node = measured_line_box();
        assert!(!text_has_line_overflow(&node));
        node.text_lines[0].width = 41.0;
        assert!(text_has_line_overflow(&node));
        assert!(text_has_unproven_line_overflow(&node));
        node.text_lines[0].text = "x".to_owned();
        assert!(!text_has_unproven_line_overflow(&node));
        node.text_lines.push(node.text_lines[0].clone());
        assert!(text_has_unproven_line_overflow(&node));
        node.text_lines[1].line = 1;
        assert!(!text_has_unproven_line_overflow(&node));
        node.text_lines.push(node.text_lines[0].clone());
        assert!(text_has_unproven_line_overflow(&node));
    }
}
