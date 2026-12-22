//! Bound the effect of intrinsic content on a control or a scroll viewport.
//! This does not establish the scrolling area of either box.
use super::{
    context::Context,
    elements::{horizontal_axis, literal_prop},
    proof::{Proof, Taint},
    style_values::{keyword_is_auto, style_value},
    unmodeled_values::simple_css_keyword,
};
use dui_core::source_model as sm;
use dui_layout::{BoxNode, DeterministicTextMeasurer};
use sm::{LengthUnit, StyleProperty as P, StyleValue as V};

fn pixels(value: Option<&V>) -> Option<f64> {
    match value {
        Some(V::Length {
            unit: LengthUnit::Px,
            value,
        }) if value.is_finite() && *value > 0.0 => Some(*value),
        _ => None,
    }
}

fn full(value: Option<&V>) -> bool {
    matches!(
        value,
        Some(V::Length {
            unit: LengthUnit::Percent,
            value: 100.0
        })
    )
}

fn zero(value: Option<&V>) -> bool {
    matches!(
        value,
        Some(V::Length { value: 0.0, .. } | V::Number { value: 0.0 })
    )
}

fn content_size(node: &BoxNode) -> (f64, f64) {
    (
        node.width - node.padding.left - node.padding.right - node.border.left - node.border.right,
        node.height - node.padding.top - node.padding.bottom - node.border.top - node.border.bottom,
    )
}

fn ordinary_box(element: &sm::Element) -> bool {
    matches!(style_value(element, P::BoxSizing), Some(V::Keyword { value }) if value == "border-box")
        && element.style.iter().all(|s| s.when.is_none())
        && [P::AspectRatio, P::ColumnCount, P::ColumnWidth, P::MaxWidth]
            .into_iter()
            .all(|p| style_value(element, p).is_none())
        && (style_value(element, P::MinWidth).is_none() || zero(style_value(element, P::MinWidth)))
}

pub(super) fn placeholder_metrics_unknown(cascade: Option<&sm::BuiltCssCascade>) -> bool {
    cascade.is_none_or(|css| {
        !css.unknown_sheets.is_empty()
            || css.rules.iter().any(|rule| {
                rule.selector_ast.compounds.iter().any(|c| {
                    c.pseudo_classes.iter().any(|p| {
                        p.element
                            && matches!(
                                p.name.as_str(),
                                "placeholder" | "-webkit-input-placeholder"
                            )
                    })
                }) && rule
                    .declarations
                    .iter()
                    .any(|d| !matches!(d.css_property.as_str(), "color" | "opacity"))
            })
    })
}

impl Context<'_> {
    fn column(&self, id: &str) -> bool {
        self.display(id) == Some("flex")
            && self.style_keyword(id, P::Direction) == Some("column")
            && matches!(self.style_keyword(id, P::Wrap), None | Some("nowrap"))
            && self.style_keyword(id, P::AlignItems) != Some("baseline")
    }

    /// Whether an empty field is as large as its text and shows a placeholder that a
    /// `::placeholder` rule may give other metrics. The layout measures the placeholder in
    /// the style of the field (CSS UI 4 §4.4).
    pub(super) fn placeholder_may_size(&self, element: &sm::Element) -> bool {
        self.placeholder_metrics_unknown
            && matches!(element.tag.as_str(), "input" | "textarea")
            && element.props.contains_key("placeholder")
            && matches!(
                style_value(element, P::FieldSizing),
                Some(V::Keyword { value }) if value == "content"
            )
            && literal_prop(element, "data-dui-control-value").is_none_or(|text| text.is_empty())
    }

    pub(super) fn content_sizing_clamped(
        &self,
        id: &str,
        element: &sm::Element,
        node: &BoxNode,
    ) -> bool {
        // The modeled property is the only representable source now; legacy
        // snapshots may still carry the shorthand text as unmodeled evidence.
        let modeled = matches!(
            style_value(element, P::FieldSizing),
            Some(V::Keyword { value }) if value == "content"
        );
        let mut fields = element
            .unmodeled_style
            .iter()
            .filter(|s| s.css_property == "field-sizing");
        let legacy = fields
            .next()
            .and_then(|s| simple_css_keyword(&s.text))
            .as_deref()
            == Some("content")
            && fields.next().is_none();
        if !(modeled || legacy)
            || !ordinary_box(element)
            || !self.in_flow(id)
            || self.may_float(id)
            || !horizontal_axis(&self.elements, id)
            || !matches!(self.display(id), Some("block" | "flex"))
            || self
                .fact(id)
                .is_none_or(|f| f.inline_item.is_some() || f.moved)
        {
            return false;
        }
        let style = |p| style_value(element, p);
        let Some(min) = pixels(style(P::MinHeight)) else {
            return false;
        };
        let Some(parent) = self.elements[id].parent.as_deref() else {
            return false;
        };
        if node.height != min
            || node.width <= 0.0
            || self.box_parents.get(id).map(String::as_str) != Some(parent)
            || !(matches!(self.display(parent), Some("block" | "flow-root")) || self.column(parent))
            || !(pixels(style(P::Width)) == Some(node.width)
                || full(style(P::Width))
                    && self
                        .boxes
                        .get(parent)
                        .is_some_and(|b| content_size(b).0 == node.width)
                    && self.independent_flow_width(parent))
        {
            return false;
        }
        if let Some(max) = style(P::MaxHeight) {
            let Some(max) = pixels(Some(max)) else {
                return false;
            };
            if max == min {
                return true;
            }
            if max < min {
                return false;
            }
        }
        // Both the placeholder and the value may wrap. A property assignment
        // can change during execution, so only use the observed markup state.
        if !keyword_is_auto(style(P::Height))
            || literal_prop(element, "data-dui-control-value-source").as_deref() != Some("markup")
            || !matches!(style(P::FontSize), Some(V::Length {unit: LengthUnit::Px | LengthUnit::Rem, value}) if *value > 0.0)
            || !matches!(
                self.style_keyword(id, P::TextTransform),
                None | Some("none")
            )
        {
            return false;
        }
        let Some(mut text) = literal_prop(element, "data-dui-control-value") else {
            return false;
        };
        if text.is_empty() && element.props.contains_key("placeholder") {
            let Some(placeholder) = literal_prop(element, "placeholder") else {
                return false;
            };
            if self.placeholder_metrics_unknown {
                return false;
            }
            text = placeholder;
        }
        let Some(metrics) = self.fact(id).and_then(|f| f.textarea_style.as_ref()) else {
            return false;
        };
        let (width, height) = content_size(node);
        // Use the widest advance of the deterministic layout model for
        // every character, including the caret in an empty field.
        let m = DeterministicTextMeasurer::default();
        let advance = metrics.font.size * m.glyph_width_ratio.max(m.wide_glyph_width_ratio);
        text.bytes().all(|c| c.is_ascii_graphic() || c == b' ')
            && matches!(metrics.white_space.as_str(), "normal" | "pre-wrap" | "pre")
            && metrics.font.letter_spacing == 0.0
            && metrics.font.word_spacing == 0.0
            && advance > 0.0
            && advance * (text.len().max(1) as f64) < width
            && metrics
                .line_height
                .is_some_and(|line| line > 0.0 && line <= height)
    }

    // A single flex child can fill the space left by other rows when the
    // containing column has a definite height and no content-based minimum
    // or basis feeds back into that allocation.
    pub(super) fn percentage_viewport(
        &self,
        id: &str,
        element: &sm::Element,
        node: &BoxNode,
    ) -> bool {
        let style = |p| style_value(element, p);
        if !full(style(P::Width))
            || !full(style(P::Height))
            || !ordinary_box(element)
            || !zero(style(P::MinHeight))
            || !zero(style(P::MinWidth))
            || style(P::MaxHeight).is_some()
            || node.width <= 0.0
            || node.height <= 0.0
            || !keyword_is_auto(style(P::FlexBasis))
            || [
                P::Grow,
                P::Shrink,
                P::AlignSelf,
                P::MarginTop,
                P::MarginBottom,
                P::MarginStart,
                P::MarginEnd,
            ]
            .into_iter()
            .any(|p| style(p).is_some() && !zero(style(p)))
        {
            return false;
        }
        let Some(parent) = self.elements[id].parent.as_deref() else {
            return false;
        };
        let entry = &self.elements[parent];
        let p = |prop| style_value(entry.element, prop);
        if self.box_parents.get(id).map(String::as_str) != Some(parent)
            || self
                .boxes
                .get(parent)
                .is_none_or(|b| content_size(b) != (node.width, node.height))
            || !ordinary_box(entry.element)
            || !self.in_flow(parent)
            || self.may_float(parent)
            || !self
                .local_proofs
                .get(parent)
                .is_some_and(|l| l.proof == Proof::Proven)
        {
            return false;
        }
        if matches!(self.display(parent), Some("block" | "flow-root")) {
            return pixels(p(P::Width)).is_some()
                && pixels(p(P::Height)).is_some()
                && entry
                    .parent
                    .as_deref()
                    .is_some_and(|a| matches!(self.display(a), Some("block" | "flow-root")));
        }
        let Some(column) = entry.parent.as_deref() else {
            return false;
        };
        if !self.column(parent)
            || !self.column(column)
            || self.overflow_values(parent) != ("hidden", "hidden")
            || !zero(p(P::FlexBasis))
            || !zero(p(P::MinHeight))
            || !full(p(P::Height))
            || !full(p(P::Width))
            || !matches!(p(P::Grow), Some(V::Number { value }) if *value > 0.0)
            || entry.has_text
            || self.children.get(parent).is_none_or(|children| {
                children
                    .iter()
                    .any(|other| other != id && self.in_flow(other))
            })
            || self.box_parents.get(parent).map(String::as_str) != Some(column)
        {
            return false;
        }
        let outer = &self.elements[column];
        let h = style_value(outer.element, P::Height);
        let Some(container) = outer.parent.as_deref() else {
            return false;
        };
        self.box_parents.get(column).map(String::as_str) == Some(container)
            && ((pixels(h).is_some()
                && matches!(self.display(container), Some("block" | "flow-root")))
                || (full(h) && self.independent_grids.contains(container)))
    }

    // Grid independence requires the local proofs of all direct items.
    // Revisit only dependent controls and viewports once tracks are known.
    pub(super) fn recheck_grid_dependents(&mut self) {
        if self.independent_grids.is_empty() {
            return;
        }
        let content_sized = |e: &sm::Element| {
            e.tag == "textarea"
                && full(style_value(e, P::Width))
                && (matches!(
                    style_value(e, P::FieldSizing),
                    Some(V::Keyword { value }) if value == "content"
                ) || e
                    .unmodeled_style
                    .iter()
                    .any(|s| s.css_property == "field-sizing"))
        };
        let viewport = |e| super::elements::contains_content(e) && full(style_value(e, P::Height));
        // A viewport may already have a proven box whose contents are not set apart yet.
        let candidates = self
            .elements
            .iter()
            .filter(|(id, entry)| {
                let unknown = self.unknowns.contains_key(*id);
                (unknown && content_sized(entry.element))
                    || (viewport(entry.element)
                        && (unknown
                            || self
                                .local_proofs
                                .get(*id)
                                .is_some_and(|local| local.taints != Taint::ScrollContents)))
            })
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();
        for id in candidates {
            self.local_proofs.remove(&id);
            let local = self.local_proof(&id);
            if local.proof == Proof::Proven {
                self.unknowns.remove(&id);
            }
            if local.taints != Taint::ScrollContents {
                continue;
            }
            let mut stack = vec![id];
            while let Some(parent) = stack.pop() {
                for child in self.children.get(&parent).into_iter().flatten() {
                    self.unknowns.remove(child);
                    self.local_proofs.remove(child);
                    stack.push(child.clone());
                }
            }
        }
    }
}
