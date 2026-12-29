//! Adds a replaced element to the inline content around it.

use super::{
    inline_size::{ReplacedInlineQuery, definite_atomic_replaced_size, replaced_inline_size},
    lengths::{REPLACED_SIZE_UNKNOWN, definite_extreme_size_constraint},
};
use crate::{
    engine::{
        anchor, atomic_baseline, bidi, controls,
        controls::form_control_intrinsic_size,
        element_style::default_display,
        image_crop, image_resolution,
        inline::{
            display::{block_level_display, inline_display},
            edges::{
                inline_box_extras, inline_edges, inline_item_physical_margins,
                inline_padding_contains_percentage, push_inline_percentage_padding_unknown,
            },
            floats::{can_extract_atomic_replaced_float, push_float_inside_inline_unknown},
            items::{InlineChar, InlineEdges, InlineItem, ReplacedInline},
        },
        inline_align,
        reasons::push_unresolved_once,
        relative_offset,
        style_values::{css_size_auto, keyword, physical_float_side},
        text_style::{specified_font_size_of, text_style},
        zoom::positive_zoom,
    },
    measure::TextMeasurer,
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;

/// The box a replaced element is in.
pub(in crate::engine) struct ReplacedParent<'a> {
    pub(in crate::engine) style: &'a ComputedStyle,
    pub(in crate::engine) env: LayoutEnvironment,
    /// The inline box around the element, and whether the element is its direct child.
    pub(in crate::engine) inline: Option<(usize, bool)>,
}

/// The element while its item is made.
struct ReplacedElement<'a> {
    element: &'a sm::Element,
    style: &'a ComputedStyle,
    env: LayoutEnvironment,
    parent: ReplacedParent<'a>,
    font_size: f64,
    display: &'a str,
}

/// The padding and border widths around the content: start, end, top and bottom.
#[derive(Clone, Copy)]
struct Extras {
    start: f64,
    end: f64,
    top: f64,
    bottom: f64,
}

impl ReplacedElement<'_> {
    /// The item of the inline box around the element.
    fn container(&self) -> Option<usize> {
        self.parent.inline.map(|(index, _)| index)
    }

    /// That item, when the element is its direct child.
    fn direct_container(&self) -> Option<usize> {
        self.parent
            .inline
            .and_then(|(index, direct)| direct.then_some(index))
    }

    fn native_control(&self) -> bool {
        matches!(self.element.tag.as_str(), "input" | "textarea" | "select")
    }

    fn style_keyword(&self, property: sm::StyleProperty) -> Option<&str> {
        keyword(&self.style.values, property)
    }

    /// A replaced element and a control have no inner display type: `inline-flex` places the
    /// element in a line like `inline-block` does (CSS Display 3 §2.4).
    ///
    /// CSS 2.1 §10.3.4 determines the width of a block-level replaced element as for an
    /// inline replaced element, and §10.6.2 uses one height rule for both. A block-level
    /// replaced child of an atomic inline box is inside that box's independent formatting
    /// context, so it does not split the outer inline box (CSS 2.1 §9.2.1.1). The inline
    /// item only seeds the parent-line measurement here; the atomic subtree's independent
    /// block/flex/grid layout is the placement proof. Outside an atomic inline box a
    /// block-level child must have been split into block layout instead; if it reaches this
    /// path its participation is unknown.
    fn takes_part(&self, items: &[InlineItem]) -> bool {
        inline_display(self.display)
            || (block_level_display(self.display)
                && self
                    .direct_container()
                    .is_some_and(|item| items[item].atomic))
    }

    /// The size of the element. What is not proven about it is added to the reasons.
    fn size(
        &self,
        extras: Extras,
        items: &[InlineItem],
        unresolved: &mut Vec<String>,
        measurer: &mut dyn TextMeasurer,
    ) -> Option<ReplacedInline> {
        let Self {
            element,
            style,
            env,
            font_size,
            ..
        } = *self;
        let control_intrinsic = controls::sized(element, style)
            .then(|| form_control_intrinsic_size(element, style, env, measurer));
        let size = if self.takes_part(items) {
            replaced_inline_size(
                element,
                style,
                env,
                ReplacedInlineQuery {
                    font_size,
                    extras: (extras.start + extras.end, extras.top + extras.bottom),
                    block_parent: self.parent.inline.is_none().then_some(self.parent.style),
                    control_intrinsic: control_intrinsic.as_ref(),
                },
            )
        } else {
            Err(format!("display {} inside inline content", self.display))
        };
        let replaced = match size {
            Ok(replaced) => replaced,
            Err(reason) => {
                unresolved.push(format!("{REPLACED_SIZE_UNKNOWN}: {reason}"));
                return None;
            }
        };
        let nested_in_atomic = self.container().is_some_and(|item| items[item].atomic);
        if nested_in_atomic && replaced.percent_width.is_some() {
            let resolved = if definite_extreme_size_constraint(style) {
                None
            } else {
                definite_atomic_replaced_size(replaced, items, self.container())
            };
            if resolved.is_none() {
                unresolved.push(format!(
                    "{REPLACED_SIZE_UNKNOWN}: percentage width inside an atomic inline box"
                ));
            }
            return resolved;
        }
        let uses_substitute = control_intrinsic
            .as_ref()
            .is_some_and(|c| c.fallback_width.is_some())
            && css_size_auto(&style.values, sm::StyleProperty::Width) == Some(true);
        if (replaced.width_axis_unproven || uses_substitute)
            && let Some(Err(reason)) = control_intrinsic.as_ref().map(|control| &control.width)
        {
            push_unresolved_once(
                unresolved,
                &format!("{REPLACED_SIZE_UNKNOWN}: width: {reason}"),
            );
        }
        Some(replaced)
    }

    /// Leaves a floating element to the layout of the atomic box around it. Returns whether
    /// that box takes it; otherwise the float is added to the reasons.
    fn leave_float(
        &self,
        replaced: Option<&ReplacedInline>,
        items: &mut [InlineItem],
        chars: &[InlineChar],
        unresolved: &mut Vec<String>,
    ) -> bool {
        let container = self.container();
        let extracted = replaced.is_some_and(|replaced| {
            can_extract_atomic_replaced_float(
                self.style,
                replaced,
                self.env,
                self.font_size,
                items,
                chars,
                self.direct_container(),
            )
        });
        if extracted {
            if let Some(container) = container
                && let Some(subtree) = items[container].subtree.as_mut()
            {
                subtree
                    .out_of_flow
                    .push(sm::Node::Element(self.element.clone()));
            }
            return true;
        }
        if let Some(container) = container.filter(|container| !items[*container].atomic) {
            push_float_inside_inline_unknown(&mut items[container].unresolved);
        }
        if container.is_none_or(|container| !items[container].atomic) {
            push_float_inside_inline_unknown(unresolved);
        }
        false
    }

    /// Padding and borders alone cannot prove an axis of a native control.
    /// In particular they must not turn an unresolved control width into a
    /// visible box. A proven axis keeps its own extras.
    fn proven_extras(
        &self,
        extras: Extras,
        replaced: Option<&ReplacedInline>,
    ) -> (Extras, InlineEdges) {
        let mut extras = extras;
        let mut edges = inline_edges(self.style, self.env, self.font_size);
        if !self.native_control() {
            return (extras, edges);
        }
        if replaced.is_none_or(|replaced| replaced.width_axis_unproven) {
            (extras.start, extras.end) = (0.0, 0.0);
            for edges in [&mut edges.border, &mut edges.padding] {
                (edges.left, edges.right) = (0.0, 0.0);
            }
        }
        if replaced.is_none() {
            (extras.top, extras.bottom) = (0.0, 0.0);
            for edges in [&mut edges.border, &mut edges.padding] {
                (edges.top, edges.bottom) = (0.0, 0.0);
            }
        }
        (extras, edges)
    }
}

pub(in crate::engine) fn append_replaced(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    items: &mut Vec<InlineItem>,
    chars: &mut Vec<InlineChar>,
    parent: ReplacedParent<'_>,
    measurer: &mut dyn TextMeasurer,
) {
    let display = keyword(&style.values, sm::StyleProperty::Display)
        .unwrap_or_else(|| default_display(&element.tag));
    if display == "none" {
        return;
    }
    let text = text_style(style, env);
    let font_size = specified_font_size_of(style, env, env.root_font_size);
    let (align, align_reason) =
        inline_align::Align::of((style, env), (parent.style, parent.env), true, measurer);
    let boxed = ReplacedElement {
        element,
        style,
        env,
        parent,
        font_size,
        display,
    };
    let (start, end, top, bottom) = inline_box_extras(style, env, font_size);
    let extras = Extras {
        start,
        end,
        top,
        bottom,
    };
    let mut unresolved = style.unresolved.clone();
    if inline_padding_contains_percentage(&style.values) {
        push_inline_percentage_padding_unknown(&mut unresolved);
    }
    unresolved.extend(align_reason);
    let replaced = boxed.size(extras, items, &mut unresolved, measurer);
    if physical_float_side(style).is_some()
        && boxed.leave_float(replaced.as_ref(), items, chars, &mut unresolved)
    {
        return;
    }
    let (extras, edges) = boxed.proven_extras(extras, replaced.as_ref());
    let margins = inline_item_physical_margins(style, env, font_size);
    if let Err(reason) = &margins {
        unresolved.push(reason.clone());
    }
    let (margin_left, margin_right, margin_top, margin_bottom) =
        margins.unwrap_or((0.0, 0.0, 0.0, 0.0));
    let replaced = replaced.map(|replaced| {
        let baseline = atomic_baseline::Replaced::of(
            element,
            &text,
            (extras.top, extras.bottom),
            positive_zoom(env.zoom),
            measurer,
        );
        unresolved.extend(baseline.unproven(&text, measurer));
        ReplacedInline {
            margins: (margin_top, margin_bottom),
            baseline,
            ..replaced
        }
    });
    let image_view_box = image_crop::of_image(element, style, env, &mut unresolved);
    image_resolution::check(element, style, &mut unresolved);
    let container = boxed.container();
    let relative = relative_offset::of_inline(style, env, font_size, &mut unresolved);
    items.push(InlineItem {
        id: element.id.clone(),
        tag: Some(element.tag.clone()),
        unresolved,
        image_view_box,
        atomic: true,
        container: container.filter(|item| items[*item].atomic),
        parent: container,
        edges,
        clone_edges: false,
        positioned: None,
        contains: crate::containing_block::positioned_container(
            &style.values,
            &style.unresolved_values,
            crate::containing_block::HolderKind::Atomic,
        ),
        anchor_names: anchor::names(boxed.style_keyword(sm::StyleProperty::AnchorName)),
        display: display.to_owned(),
        position: boxed
            .style_keyword(sm::StyleProperty::Position)
            .map(str::to_owned),
        relative,
        horizontal_start: extras.start,
        horizontal_end: extras.end,
        vertical_start: extras.top,
        vertical_end: extras.bottom,
        vertical_extras: extras.top + extras.bottom,
        content_box: boxed.style_keyword(sm::StyleProperty::BoxSizing) != Some("border-box"),
        margin_left,
        margin_right,
        margin_top,
        margin_bottom,
        vertical_align: boxed
            .style_keyword(sm::StyleProperty::VerticalAlign)
            .map(str::to_owned),
        effective_zoom: env.zoom,
        paint_transform: crate::transform::TransformStyle::of(&style.values, env, font_size, false),
        content_area: None,
        intrinsic: Some(replaced.map_or((0.0, 0.0), |replaced| (replaced.width, replaced.height))),
        replaced,
        border_box_width: None,
        border_box_height: None,
        percent_height_basis: None,
        cross_start_items: false,
        resolved_percent_height: None,
        inline_content_ascent: 0.0,
        inline_content_descent: 0.0,
        inline_content_line_height: 0.0,
        subtree: None,
        style: text.clone().into(),
        align,
        leading: inline_align::Leading::default(),
        rise: 0.0,
        group: None,
        around: None,
        annotation: None,
        ruby: false,
        text_lift: 0.0,
        bidi: bidi::Controls::default(),
    });
    chars.push(InlineChar::mark('\u{fffc}', Some(items.len() - 1), text));
}
