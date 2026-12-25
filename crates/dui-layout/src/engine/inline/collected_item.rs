//! The item of an inline box: its edges, sizes, alignment and what an atomic box lays out later.

use super::{
    collect::{InlineElement, Surroundings},
    content::INLINE_FILTER_HOLDS_POSITIONED,
    display::has_positioned_descendant,
    edges::{
        atomic_inline_border_sizes, inline_box_extras, inline_edges, inline_item_physical_margins,
        inline_padding_contains_percentage, push_inline_percentage_padding_unknown,
    },
    floats::push_float_inside_inline_unknown,
    items::{InlineEdges, InlineItem, InlinePositioned, InlineSubtree, TransformStyles},
};
use crate::{
    containing_block::{HolderKind, PositionedContainer, positioned_container},
    engine::{
        anchor, atomic_baseline,
        atomic_inline::height_basis::{
            atomic_percent_height_basis, atomic_percentage_calc_height, flex_cross_start,
        },
        bidi,
        box_style::BoxContainment,
        inline_align, orthogonal,
        output::LayoutFacts,
        reasons::push_unresolved_once,
        relative_offset, ruby, scroll,
        style_values::{keyword, physical_float_side},
        text_rules,
        text_style::text_style,
    },
    measure::{TextMeasurer, TextStyle},
};
use dui_core::source_model as sm;

/// What an inline box is inside, with the item of the box around it.
pub(super) struct ItemSurroundings<'a> {
    pub(super) nodes: Surroundings<'a>,
    pub(super) item: Option<&'a InlineItem>,
}

/// The heights of an atomic box that are proven before its contents are laid out.
struct ProvenHeights {
    border_box: Option<f64>,
    /// See [`InlineItem::resolved_percent_height`].
    resolved_percent: Option<(f64, bool)>,
    /// See [`InlineItem::percent_height_basis`].
    percent_basis: Option<f64>,
}

/// How a box sits on the line.
struct Alignment {
    align: inline_align::Align,
    annotation: Option<ruby::Placed>,
    reason: Option<String>,
}

/// CSS2 §10.6.1: a non-replaced inline box's content area comes
/// only from its first available font — never from fallback
/// glyph faces, never from the line height. Metrics the measurer
/// cannot prove keep the rectangle unproven rather than estimated.
fn content_area(
    boxed: &InlineElement<'_>,
    style: &TextStyle,
    unresolved: &mut Vec<String>,
    measurer: &mut dyn TextMeasurer,
) -> Option<(f64, f64)> {
    if let Some((ascent, descent)) = measurer.first_available_font_metrics(style) {
        // CSS Inline 3 §text-box-trim: a trimmed inline box ends
        // at the text edges, with its padding outside them.
        let trim = text_rules::BoxTrim::of(&boxed.style, style, measurer);
        return Some((
            trim.start.unwrap_or(ascent.round()),
            trim.end.unwrap_or(descent.round()),
        ));
    }
    // Only an archived face the measurer is responsible
    // for but cannot prove makes the rectangle unknown.
    // A measurer on its documented deterministic fallback
    // reports no reason and keeps the legacy box.
    if let Some(reason) = measurer.first_available_font_metrics_unknown_reason(style) {
        push_unresolved_once(unresolved, &format!("inlineContentArea: {reason}"));
    }
    None
}

impl InlineElement<'_> {
    fn style_keyword(&self, property: sm::StyleProperty) -> Option<&str> {
        keyword(&self.style.values, property)
    }

    /// Layout places positioned descendants against a relatively or sticky positioned
    /// non-atomic box.
    fn lays_out_positioned(&self) -> bool {
        !self.atomic()
            && matches!(
                self.style_keyword(sm::StyleProperty::Position),
                Some("relative" | "sticky")
            )
    }

    fn proven_heights(
        &self,
        around: &ItemSurroundings<'_>,
        sizes: (Option<f64>, bool, f64),
        unresolved: &mut Vec<String>,
    ) -> ProvenHeights {
        let (mut border_box, content_box, vertical_extras) = sizes;
        if !self.atomic() {
            return ProvenHeights {
                border_box,
                resolved_percent: None,
                percent_basis: None,
            };
        }
        let mut resolved_percent = None;
        if border_box.is_none()
            && around.nodes.direct
            && let Some(basis) = around.item.and_then(|item| item.percent_height_basis)
            && let Some(height) =
                atomic_percentage_calc_height(&self.style, self.env, self.font_size(), basis)
        {
            let height = if content_box {
                height + vertical_extras
            } else {
                height
            };
            border_box = Some(height);
            let cross_start = around.item.is_some_and(|item| item.cross_start_items)
                && flex_cross_start(&self.style, sm::StyleProperty::AlignSelf);
            resolved_percent = Some((height, cross_start));
            unresolved.retain(|entry| !entry.starts_with("height:"));
        }
        ProvenHeights {
            border_box,
            resolved_percent,
            percent_basis: atomic_percent_height_basis(
                &self.style,
                unresolved,
                border_box,
                vertical_extras,
            ),
        }
    }

    fn alignment(
        &self,
        around: &ItemSurroundings<'_>,
        text: &TextStyle,
        measurer: &mut dyn TextMeasurer,
    ) -> Alignment {
        let Surroundings { inherited, env, .. } = around.nodes;
        let (mut align, reason) = inline_align::Align::of(
            (&self.style, self.env),
            (inherited, env),
            self.atomic() && !holds_text(self.element),
            measurer,
        );
        let mut annotation = around.item.and_then(|item| item.annotation);
        if annotation.is_none()
            && self.style.ruby == Some(ruby::Role::Annotation)
            && inherited.ruby == Some(ruby::Role::Ruby)
        {
            let base = text_style(inherited, env);
            let placed = ruby::Placed::of(&self.style, text, &base, measurer);
            align = placed.align();
            annotation = Some(placed);
        }
        Alignment {
            align,
            annotation,
            reason,
        }
    }

    /// Which positioned descendants the box holds. What layout cannot do with the box is
    /// added to its reasons.
    fn positioned_container(&self, unresolved: &mut Vec<String>) -> PositionedContainer {
        let atomic = self.atomic();
        let contains = positioned_container(
            &self.style.values,
            &self.style.unresolved_values,
            if atomic {
                HolderKind::Atomic
            } else {
                HolderKind::Inline
            },
        );
        if !atomic
            && contains.fixed
            && has_positioned_descendant(self.element, !self.lays_out_positioned())
        {
            push_unresolved_once(unresolved, INLINE_FILTER_HOLDS_POSITIONED);
        }
        let scrolls = self.style_keyword(sm::StyleProperty::Position) == Some("sticky")
            || self
                .style_keyword(sm::StyleProperty::ScrollSnapAlign)
                .is_some_and(|align| align.split(' ').any(|word| word != "none"))
            || self.style_keyword(sm::StyleProperty::InitialScrollTarget) == Some("nearest");
        if scrolls {
            push_unresolved_once(unresolved, scroll::INLINE_SCROLL_UNSUPPORTED);
        }
        contains
    }

    /// The box without its contents, which its out-of-flow children are laid out against.
    fn positioned_shell(&self, around: Surroundings<'_>) -> Option<Box<InlinePositioned>> {
        self.lays_out_positioned().then(|| {
            let mut shell = self.element.clone();
            shell.children.clear();
            shell.generated_boxes = None;
            Box::new(InlinePositioned {
                element: shell,
                inherited: around.inherited.clone(),
                env: self.env,
                inherited_zoom: around.env.zoom,
                laid_out: None,
                transforms: TransformStyles::new(),
            })
        })
    }

    /// What an atomic box needs to lay out its contents later.
    fn subtree(&self, around: Surroundings<'_>, content_box: bool) -> Option<InlineSubtree> {
        self.atomic().then(|| InlineSubtree {
            element: self.element.clone(),
            inherited: around.inherited.clone(),
            env: self.env,
            inherited_zoom: around.env.zoom,
            content_box,
            out_of_flow: Vec::new(),
            root: None,
            facts: LayoutFacts::new(),
            transforms: TransformStyles::new(),
            width_basis: self.env.width,
            baseline: atomic_baseline::Rule::of(
                &self.element.tag,
                &self.style,
                self.display(),
                BoxContainment::of(&self.style, self.env, self.font_size()).layout,
            ),
        })
    }

    fn leading(&self, text: &TextStyle, measurer: &mut dyn TextMeasurer) -> inline_align::Leading {
        if self.atomic() {
            return inline_align::Leading::default();
        }
        inline_align::Leading::of(
            text,
            inline_align::relative_line_height(&self.style),
            text_rules::TextRules::of(&self.style, self.env).leading_share,
            measurer,
        )
    }

    /// The item of the element's inline box, before its contents are laid out.
    pub(super) fn item(
        &self,
        around: ItemSurroundings<'_>,
        measurer: &mut dyn TextMeasurer,
    ) -> InlineItem {
        let Self {
            element,
            style,
            env,
        } = self;
        let env = *env;
        let display = self.display();
        let atomic = self.atomic();
        let text = text_style(style, env);
        let font_size = self.font_size();
        let (horizontal_start, horizontal_end, vertical_start, vertical_end) =
            inline_box_extras(style, env, font_size);
        let vertical_extras = vertical_start + vertical_end;
        let (border_box_width, border_box_height, content_box) = atomic_inline_border_sizes(
            style,
            env,
            font_size,
            horizontal_start + horizontal_end,
            vertical_extras,
        );
        let mut unresolved = style.unresolved.clone();
        if !atomic && inline_padding_contains_percentage(&style.values) {
            push_inline_percentage_padding_unknown(&mut unresolved);
        }
        let heights = self.proven_heights(
            &around,
            (border_box_height, content_box, vertical_extras),
            &mut unresolved,
        );
        let cross_start_items = heights.percent_basis.is_some()
            && display == "inline-flex"
            && self
                .style_keyword(sm::StyleProperty::Wrap)
                .is_none_or(|wrap| wrap == "nowrap")
            && flex_cross_start(style, sm::StyleProperty::AlignItems);
        if physical_float_side(style).is_some() {
            push_float_inside_inline_unknown(&mut unresolved);
        }
        let Alignment {
            align,
            annotation,
            reason,
        } = self.alignment(&around, &text, measurer);
        unresolved.extend(reason);
        let margins = inline_item_physical_margins(style, env, font_size);
        if let Err(reason) = &margins {
            unresolved.push(reason.clone());
        }
        let (margin_left, margin_right, margin_top, margin_bottom) =
            margins.unwrap_or((0.0, 0.0, 0.0, 0.0));
        let content_area = if atomic {
            None
        } else {
            content_area(self, &text, &mut unresolved, measurer)
        };
        let contains = self.positioned_container(&mut unresolved);
        let relative = relative_offset::of_inline(style, env, font_size, &mut unresolved);
        InlineItem {
            ruby: style.ruby == Some(ruby::Role::Ruby),
            id: element.id.clone(),
            tag: Some(element.tag.clone()),
            unresolved,
            image_view_box: None,
            atomic,
            container: around
                .item
                .filter(|item| item.atomic)
                .and(around.nodes.item),
            parent: around.nodes.item,
            edges: if atomic {
                InlineEdges::default()
            } else {
                inline_edges(style, env, font_size)
            },
            clone_edges: !atomic
                && self.style_keyword(sm::StyleProperty::BoxDecorationBreak) == Some("clone"),
            contains,
            anchor_names: anchor::names(self.style_keyword(sm::StyleProperty::AnchorName)),
            positioned: self.positioned_shell(around.nodes),
            display: display.to_owned(),
            position: self
                .style_keyword(sm::StyleProperty::Position)
                .map(str::to_owned),
            relative,
            horizontal_start,
            horizontal_end,
            vertical_start,
            vertical_end,
            vertical_extras,
            content_box,
            margin_left,
            margin_right,
            margin_top,
            margin_bottom,
            vertical_align: self
                .style_keyword(sm::StyleProperty::VerticalAlign)
                .map(str::to_owned),
            intrinsic: None,
            replaced: None,
            border_box_width,
            border_box_height: heights.border_box,
            percent_height_basis: heights.percent_basis,
            cross_start_items,
            resolved_percent_height: heights.resolved_percent,
            content_area,
            paint_transform: (atomic || crate::transform::replaced(Some(&element.tag)))
                .then(|| crate::transform::TransformStyle::of(&style.values, env, font_size, false))
                .flatten(),
            effective_zoom: env.zoom,
            inline_content_ascent: 0.0,
            inline_content_descent: 0.0,
            inline_content_line_height: 0.0,
            subtree: self.subtree(around.nodes, content_box),
            align,
            leading: self.leading(&text, measurer),
            rise: 0.0,
            group: None,
            around: None,
            annotation,
            text_lift: 0.0,
            style: text.into(),
            bidi: bidi::Controls::of_style(style),
        }
    }
}

/// Whether text, or content that may be text, is in `element`, so an atomic box of it may
/// have lines whose baseline it takes.
fn holds_text(element: &sm::Element) -> bool {
    use sm::Node;
    // The lines of a horizontal box are not those of the vertical line it is in.
    if orthogonal::stands_for_horizontal(element) {
        return false;
    }
    element.children.iter().any(|child| match child {
        Node::Text(_) => true,
        Node::Element(child) => holds_text(child),
        Node::Fragment(_)
        | Node::Layer(_)
        | Node::Instance(_)
        | Node::Branch(_)
        | Node::List(_)
        | Node::Outlet(_)
        | Node::RenderFunction(_)
        | Node::Invoke(_)
        | Node::CreateElement(_)
        | Node::Placeholder(_) => true,
    })
}
