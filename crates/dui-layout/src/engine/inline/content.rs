//! Turns the inline nodes of a block into items and tokens.

use super::{
    display::{
        block_level_display, boxless, flow_break, has_positioned_descendant,
        inline_replaced_element,
    },
    edges::{
        atomic_inline_border_sizes, inline_box_extras, inline_edges, inline_item_physical_margins,
        inline_padding_contains_percentage, push_inline_percentage_padding_unknown,
    },
    floats::{
        can_extract_atomic_sized_float, inline_item_within, push_float_inside_inline_unknown,
    },
    flow_children::FlowInlineNode,
    items::{
        INLINE_EDGE_CLOSE, INLINE_EDGE_OPEN, InlineChar, InlineEdges, InlineItem, InlinePositioned,
        InlineSegment, InlineSubtree, InlineToken, TabStop, TransformStyles,
    },
    tokens::measured_token,
    white_space::wrapping_space,
};
use crate::{
    engine::{
        anchor, atomic_baseline,
        atomic_inline::{
            height_basis::{
                AtomicOuterHeightBasis, atomic_percent_height_basis, atomic_percentage_calc_height,
                flex_cross_start,
            },
            probe::{
                AtomicInlineProbeInput, apply_resolved_atomic_child_heights,
                inline_atomic_subtree_probe,
            },
        },
        bidi,
        box_style::BoxContainment,
        element_style::{compute_element_style, default_display, replaced_element_tag},
        glyph_space, hyphenation, inline_align,
        model_text::{literal_expr, whitespace_only_text},
        output::LayoutFacts,
        reasons::push_unresolved_once,
        replaced::inline_box::{ReplacedParent, append_replaced},
        ruby, scroll, shaping, small_caps, static_position,
        style_values::{keyword, physical_float_side, proven_non_auto_inset},
        text_rules,
        text_style::{font_environment, specified_font_size_of, text_style},
        zoom::apply_element_zoom,
    },
    measure::{TextMeasurer, TextStyle},
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;

/// Layout places the positioned descendants of an inline box only against a relatively or
/// sticky positioned one.
pub(in crate::engine) const INLINE_FILTER_HOLDS_POSITIONED: &str = "position: an inline box holds positioned \
     descendants through a filter; they are laid out against an outer containing block";
pub(in crate::engine) const SHADOW_ROOT_UNKNOWN: &str = "shadow root content is unknown";

struct InlineItemEdges {
    item: usize,
    outer: Option<usize>,
    style: TextStyle,
    start_margin: f64,
    end_margin: f64,
    start: f64,
    end: f64,
    rtl: bool,
}

impl InlineItemEdges {
    fn of(item: &InlineItem, index: usize, outer: Option<usize>, style: &ComputedStyle) -> Self {
        let rtl = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
        let (start_margin, end_margin, start, end) = if rtl {
            let (left, right) = (item.horizontal_start, item.horizontal_end);
            (item.margin_right, item.margin_left, right, left)
        } else {
            let (left, right) = (item.horizontal_start, item.horizontal_end);
            (item.margin_left, item.margin_right, left, right)
        };
        Self {
            item: index,
            outer,
            style: item.style.clone(),
            start_margin,
            end_margin,
            start,
            end,
            rtl,
        }
    }

    /// A box with any edge has both its own ones, to tell where its contents start and end.
    fn edge(&self, ch: char, item: Option<usize>, advance: f64) -> Option<InlineChar> {
        let edges = [self.start_margin, self.end_margin, self.start, self.end];
        let own = item == Some(self.item) && edges.iter().any(|edge| *edge != 0.0);
        (advance != 0.0 || own).then(|| InlineChar {
            side: Some(bidi::Side {
                item: self.item,
                left: (ch == INLINE_EDGE_OPEN) != self.rtl,
                opens: ch == INLINE_EDGE_OPEN,
            }),
            bidi: Default::default(),
            rules: Default::default(),
            glyph: Default::default(),
            hyphen_after: None,
            edge: Some(advance),
            tab: None,
            break_all: false,
            ch,
            item,
            node_id: None,
            list_marker: false,
            style: self.style.clone(),
        })
    }

    fn open(&self, chars: &mut Vec<InlineChar>) {
        chars.extend(self.edge(INLINE_EDGE_OPEN, self.outer, self.start_margin));
        chars.extend(self.edge(INLINE_EDGE_OPEN, Some(self.item), self.start));
    }

    fn close(&self, chars: &mut Vec<InlineChar>) {
        chars.extend(self.edge(INLINE_EDGE_CLOSE, Some(self.item), self.end));
        chars.extend(self.edge(INLINE_EDGE_CLOSE, self.outer, self.end_margin));
    }
}

/// Give an out-of-flow box to the positioned inline box that contains it. Only a direct child
/// is laid out there: a box between them would add styles this does not carry.
fn hold_positioned_child(
    items: &mut [InlineItem],
    container: usize,
    node: &sm::Node,
    direct: bool,
) {
    let mut ancestor = Some(container);
    let mut nearest = true;
    while let Some(index) = ancestor {
        if let Some(positioned) = items[index].positioned.as_mut() {
            if direct && nearest {
                positioned.element.children.push(node.clone());
            } else {
                push_unresolved_once(
                    &mut items[index].unresolved,
                    "position: a box positioned against an outer inline box is not laid out",
                );
            }
            return;
        }
        nearest = false;
        ancestor = items[index].parent;
    }
}

pub(in crate::engine) fn inline_content_for(
    nodes: &[sm::Node],
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> (Vec<InlineItem>, Vec<InlineToken>) {
    let parts: Vec<FlowInlineNode<'_>> = nodes
        .iter()
        .map(|node| FlowInlineNode {
            node,
            inherited: inherited.clone(),
        })
        .collect();
    inline_content_for_parts(&parts, env, measurer)
}

pub(in crate::engine) fn inline_content_for_parts(
    parts: &[FlowInlineNode<'_>],
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> (Vec<InlineItem>, Vec<InlineToken>) {
    struct InlineCharState<'a> {
        items: &'a mut Vec<InlineItem>,
        chars: &'a mut Vec<InlineChar>,
        measurer: &'a mut dyn TextMeasurer,
    }

    fn append_chars(
        nodes: &[sm::Node],
        inherited: &ComputedStyle,
        env: LayoutEnvironment,
        state: &mut InlineCharState<'_>,
        containing_item: Option<usize>,
        direct_child_of_item: bool,
    ) {
        let InlineCharState {
            items,
            chars,
            measurer,
        } = state;
        let measurer: &mut dyn TextMeasurer = *measurer;
        for node in nodes {
            match node {
                sm::Node::Text(text) => {
                    let style = text_style(inherited, env);
                    let content = text
                        .parts
                        .iter()
                        .filter_map(literal_expr)
                        .collect::<String>();
                    let content = match keyword(&inherited.values, sm::StyleProperty::TextTransform)
                    {
                        Some("uppercase") => content.to_uppercase(),
                        Some("lowercase") => content.to_lowercase(),
                        Some("capitalize") => {
                            let mut output = String::with_capacity(content.len());
                            let mut boundary = true;
                            for ch in content.chars() {
                                if boundary {
                                    output.extend(ch.to_uppercase());
                                } else {
                                    output.push(ch);
                                }
                                boundary = ch.is_whitespace();
                            }
                            output
                        }
                        _ => content,
                    };
                    let content = match text_rules::text_mask(inherited) {
                        Some(mask) => text_rules::masked(&content, &mask),
                        None => content,
                    };
                    let mut rules = text_rules::TextRules::of(inherited, env);
                    // No soft wrap opportunity exists inside text that does not wrap.
                    let soft_hyphen = text_rules::soft_hyphen(inherited)
                        .filter(|_| !matches!(style.white_space.as_str(), "nowrap" | "pre"));
                    let break_all = keyword(&inherited.values, sm::StyleProperty::WordBreak)
                        == Some("break-all")
                        && !matches!(style.white_space.as_str(), "nowrap" | "pre");
                    let tab = if content.contains('\t')
                        && matches!(
                            style.white_space.as_str(),
                            "pre" | "pre-wrap" | "break-spaces"
                        ) {
                        TabStop::resolve(inherited, env, &style, measurer).map(std::sync::Arc::new)
                    } else {
                        None
                    };
                    let hyphenation = match &soft_hyphen {
                        Some(_) if !break_all => {
                            hyphenation::places_in(&content, inherited, measurer)
                        }
                        Some(_) | None => Default::default(),
                    };
                    rules.unhyphenated = hyphenation.no_patterns;
                    let mut places = hyphenation.places.into_iter().peekable();
                    let small_caps = small_caps::Faked::of(&style, inherited, measurer);
                    let mut smaller = false;
                    for (at, ch) in content.char_indices() {
                        if places.next_if_eq(&at).is_some()
                            && let Some(previous) = chars.last_mut()
                        {
                            previous.hyphen_after.clone_from(&soft_hyphen);
                            previous.glyph.divided = true;
                        }
                        // A soft hyphen draws nothing. It is a break opportunity that
                        // shows the hyphenation character when a line ends there.
                        if ch == text_rules::SOFT_HYPHEN {
                            let text = chars.iter_mut().rev().find(|part| part.edge.is_none());
                            if let Some(previous) = text {
                                previous.hyphen_after.clone_from(&soft_hyphen);
                            }
                            continue;
                        }
                        let one = |ch: char, style: &TextStyle| InlineChar {
                            side: None,
                            bidi: Default::default(),
                            edge: None,
                            rules,
                            hyphen_after: None,
                            tab: if ch == '\t' { tab.clone() } else { None },
                            break_all,
                            ch,
                            item: containing_item,
                            node_id: Some(text.id.clone()),
                            list_marker: false,
                            style: style.clone(),
                            glyph: Default::default(),
                        };
                        let small = small_caps
                            .as_ref()
                            .and_then(|faked| faked.small(ch, smaller));
                        smaller = small.is_some();
                        match small {
                            Some((capitals, style)) => {
                                chars.extend(capitals.map(|ch| one(ch, style)));
                            }
                            None => chars.push(one(ch, &style)),
                        }
                    }
                }
                sm::Node::Element(element) => {
                    let mut style = compute_element_style(element, inherited, env);
                    let element_env = apply_element_zoom(&mut style, env);
                    let (element_env, _) = font_environment(
                        &mut style,
                        inherited,
                        element_env,
                        &mut *measurer,
                        (env.font.rlh, env.font.root),
                        false,
                    );
                    let display = keyword(&style.values, sm::StyleProperty::Display)
                        .unwrap_or_else(|| default_display(&element.tag));
                    if display == "none" {
                        continue;
                    }
                    if boxless(element, display) {
                        append_chars(
                            element.visual_children(),
                            &style,
                            element_env,
                            &mut InlineCharState {
                                items,
                                chars,
                                measurer,
                            },
                            containing_item,
                            direct_child_of_item,
                        );
                        continue;
                    }
                    let position = keyword(&style.values, sm::StyleProperty::Position);
                    if matches!(position, Some("absolute" | "fixed")) {
                        // A box laid out outside this line keeps its place in it. One held
                        // by an atomic or positioned inline box is laid out there instead.
                        let mut escaping = true;
                        let mut ancestor = containing_item;
                        while let Some(index) = ancestor {
                            escaping &= !items[index].atomic
                                && items[index]
                                    .position
                                    .as_deref()
                                    .is_none_or(|position| position == "static");
                            ancestor = items[index].parent;
                        }
                        if escaping {
                            chars.push(InlineChar {
                                side: None,
                                bidi: Default::default(),
                                edge: Some(0.0),
                                rules: Default::default(),
                                glyph: Default::default(),
                                hyphen_after: None,
                                tab: None,
                                break_all: false,
                                ch: static_position::PLACEHOLDER,
                                item: containing_item,
                                node_id: Some(element.id.clone()),
                                list_marker: false,
                                style: text_style(inherited, env),
                            });
                        }
                        if containing_item.is_none() {
                            continue;
                        }
                    }
                    if containing_item.is_some() && matches!(position, Some("absolute" | "fixed")) {
                        if position == Some("absolute")
                            && direct_child_of_item
                            && let Some(container) = containing_item
                        {
                            let container_positioned = items[container]
                                .position
                                .as_deref()
                                .is_some_and(|position| position != "static");
                            let horizontal_inset_proven =
                                proven_non_auto_inset(&style.values, sm::StyleProperty::Left)
                                    || proven_non_auto_inset(
                                        &style.values,
                                        sm::StyleProperty::Right,
                                    );
                            let vertical_inset_proven =
                                proven_non_auto_inset(&style.values, sm::StyleProperty::Top)
                                    || proven_non_auto_inset(
                                        &style.values,
                                        sm::StyleProperty::Bottom,
                                    );
                            if items[container].atomic
                                && container_positioned
                                && horizontal_inset_proven
                                && vertical_inset_proven
                                && let Some(subtree) = items[container].subtree.as_mut()
                            {
                                subtree.out_of_flow.push(node.clone());
                            }
                        }
                        if let Some(container) = containing_item.filter(|item| !items[*item].atomic)
                        {
                            hold_positioned_child(items, container, node, direct_child_of_item);
                        }
                        continue;
                    }
                    if physical_float_side(&style).is_some()
                        && !inline_replaced_element(element)
                        && let Some(container) = containing_item
                    {
                        let font_size =
                            specified_font_size_of(&style, element_env, element_env.root_font_size);
                        if can_extract_atomic_sized_float(
                            &style,
                            element_env,
                            font_size,
                            items,
                            chars,
                            containing_item,
                            direct_child_of_item,
                        ) {
                            if let Some(subtree) = items[container].subtree.as_mut() {
                                subtree.out_of_flow.push(node.clone());
                            }
                            continue;
                        }
                        if !items[container].atomic {
                            push_float_inside_inline_unknown(&mut items[container].unresolved);
                        }
                    }
                    if inline_replaced_element(element) {
                        let parent = ReplacedParent {
                            style: inherited,
                            env,
                            inline: containing_item.map(|index| (index, direct_child_of_item)),
                        };
                        append_replaced(
                            element,
                            &style,
                            element_env,
                            items,
                            chars,
                            parent,
                            measurer,
                        );
                        continue;
                    }
                    let element_display = keyword(&style.values, sm::StyleProperty::Display)
                        .unwrap_or_else(|| default_display(&element.tag));
                    // An in-flow HTML break survives whitespace collapsing and
                    // nowrap. It has no source text or glyph advance of its own.
                    if flow_break(element, &style, element_display)
                        && !containing_item.is_some_and(|i| items[i].atomic)
                    {
                        if element_display == "none" {
                            continue;
                        }
                        chars.push(InlineChar {
                            side: None,
                            bidi: Default::default(),
                            edge: None,
                            rules: Default::default(),
                            glyph: Default::default(),
                            hyphen_after: None,
                            tab: None,
                            break_all: false,
                            ch: '\n',
                            item: containing_item,
                            node_id: None,
                            list_marker: false,
                            style: text_style(&style, element_env),
                        });
                        continue;
                    }
                    // CSS Text 3 §5.1: a line may end at a `<wbr>` even where text does not
                    // wrap.
                    if element.tag.eq_ignore_ascii_case("wbr") && element_display == "inline" {
                        chars.push(InlineChar {
                            side: None,
                            bidi: Default::default(),
                            edge: Some(0.0),
                            rules: Default::default(),
                            glyph: Default::default(),
                            hyphen_after: None,
                            tab: None,
                            break_all: false,
                            ch: text_rules::BREAK_HERE,
                            item: containing_item,
                            node_id: None,
                            list_marker: false,
                            style: text_style(&style, element_env),
                        });
                    }
                    // Every inline box keeps its own box: its background, borders and
                    // edges are drawn even when another inline box holds it. Contents of
                    // an atomic box are laid out separately.
                    let creates_item = containing_item.is_none_or(|item| !items[item].atomic)
                        || matches!(
                            element_display,
                            "inline-block" | "inline-flex" | "inline-grid" | "inline-table"
                        );
                    let item = containing_item.filter(|_| !creates_item).or_else(|| {
                        let display = element_display;
                        let item_text_style = text_style(&style, element_env);
                        let font_size =
                            specified_font_size_of(&style, element_env, element_env.root_font_size);
                        let (horizontal_start, horizontal_end, vertical_start, vertical_end) =
                            inline_box_extras(&style, element_env, font_size);
                        let vertical_extras = vertical_start + vertical_end;
                        let atomic = matches!(
                            display,
                            "inline-block" | "inline-flex" | "inline-grid" | "inline-table"
                        );
                        let horizontal_extras = horizontal_start + horizontal_end;
                        let (border_box_width, border_box_height, content_box) =
                            atomic_inline_border_sizes(
                                &style,
                                element_env,
                                font_size,
                                horizontal_extras,
                                vertical_extras,
                            );
                        let mut unresolved = style.unresolved.clone();
                        if !atomic && inline_padding_contains_percentage(&style.values) {
                            push_inline_percentage_padding_unknown(&mut unresolved);
                        }
                        let mut border_box_height = border_box_height;
                        let mut resolved_percent_height = None;
                        if atomic
                            && border_box_height.is_none()
                            && direct_child_of_item
                            && let Some(basis) =
                                containing_item.and_then(|item| items[item].percent_height_basis)
                            && let Some(height) =
                                atomic_percentage_calc_height(&style, element_env, font_size, basis)
                        {
                            let height = if content_box {
                                height + vertical_extras
                            } else {
                                height
                            };
                            border_box_height = Some(height);
                            let cross_start = containing_item
                                .is_some_and(|item| items[item].cross_start_items)
                                && flex_cross_start(&style, sm::StyleProperty::AlignSelf);
                            resolved_percent_height = Some((height, cross_start));
                            unresolved.retain(|entry| !entry.starts_with("height:"));
                        }
                        let percent_height_basis = if atomic {
                            atomic_percent_height_basis(
                                &style,
                                &unresolved,
                                border_box_height,
                                vertical_extras,
                            )
                        } else {
                            None
                        };
                        let cross_start_items = percent_height_basis.is_some()
                            && display == "inline-flex"
                            && keyword(&style.values, sm::StyleProperty::Wrap)
                                .is_none_or(|wrap| wrap == "nowrap")
                            && flex_cross_start(&style, sm::StyleProperty::AlignItems);
                        if physical_float_side(&style).is_some() {
                            push_float_inside_inline_unknown(&mut unresolved);
                        }
                        let (mut align, reason) =
                            inline_align::Align::of(&style, element_env, inherited, env, measurer);
                        let around = containing_item.map(|index| &items[index]);
                        let mut annotation = around.and_then(|item| item.annotation);
                        if annotation.is_none()
                            && style.ruby == Some(ruby::Role::Annotation)
                            && inherited.ruby == Some(ruby::Role::Ruby)
                        {
                            let base = text_style(inherited, env);
                            let placed =
                                ruby::Placed::of(&style, &item_text_style, &base, measurer);
                            align = placed.align();
                            annotation = Some(placed);
                        }
                        unresolved.extend(reason);
                        let margins = inline_item_physical_margins(&style, element_env, font_size);
                        if let Err(reason) = &margins {
                            unresolved.push(reason.clone());
                        }
                        let (margin_left, margin_right, margin_top, margin_bottom) =
                            margins.unwrap_or((0.0, 0.0, 0.0, 0.0));
                        // CSS2 §10.6.1: a non-replaced inline box's content area comes
                        // only from its first available font — never from fallback
                        // glyph faces, never from the line height. Metrics the measurer
                        // cannot prove keep the rectangle unproven rather than estimated.
                        let content_area = if atomic {
                            None
                        } else {
                            match measurer.first_available_font_metrics(&item_text_style) {
                                Some((ascent, descent)) => {
                                    // CSS Inline 3 §text-box-trim: a trimmed inline box ends
                                    // at the text edges, with its padding outside them.
                                    let trim =
                                        text_rules::BoxTrim::of(&style, &item_text_style, measurer);
                                    Some((
                                        trim.start.unwrap_or(ascent.round()),
                                        trim.end.unwrap_or(descent.round()),
                                    ))
                                }
                                None => {
                                    // Only an archived face the measurer is responsible
                                    // for but cannot prove makes the rectangle unknown.
                                    // A measurer on its documented deterministic fallback
                                    // reports no reason and keeps the legacy box.
                                    if let Some(reason) = measurer
                                        .first_available_font_metrics_unknown_reason(
                                            &item_text_style,
                                        )
                                    {
                                        push_unresolved_once(
                                            &mut unresolved,
                                            &format!("inlineContentArea: {reason}"),
                                        );
                                    }
                                    None
                                }
                            }
                        };
                        let contains = crate::containing_block::positioned_container(
                            &style.values,
                            &style.unresolved_values,
                            if atomic {
                                crate::containing_block::HolderKind::Atomic
                            } else {
                                crate::containing_block::HolderKind::Inline
                            },
                        );
                        let laid_out_against = !atomic
                            && matches!(
                                keyword(&style.values, sm::StyleProperty::Position),
                                Some("relative" | "sticky")
                            );
                        if !atomic
                            && contains.fixed
                            && has_positioned_descendant(element, !laid_out_against)
                        {
                            push_unresolved_once(&mut unresolved, INLINE_FILTER_HOLDS_POSITIONED);
                        }
                        let scrolls = keyword(&style.values, sm::StyleProperty::Position)
                            == Some("sticky")
                            || keyword(&style.values, sm::StyleProperty::ScrollSnapAlign)
                                .is_some_and(|align| align.split(' ').any(|word| word != "none"))
                            || keyword(&style.values, sm::StyleProperty::InitialScrollTarget)
                                == Some("nearest");
                        if scrolls {
                            push_unresolved_once(
                                &mut unresolved,
                                scroll::INLINE_SCROLL_UNSUPPORTED,
                            );
                        }
                        items.push(InlineItem {
                            ruby: style.ruby == Some(ruby::Role::Ruby),
                            id: element.id.clone(),
                            tag: Some(element.tag.clone()),
                            unresolved,
                            image_view_box: None,
                            atomic,
                            container: containing_item.filter(|item| items[*item].atomic),
                            parent: containing_item,
                            edges: if atomic {
                                InlineEdges::default()
                            } else {
                                inline_edges(&style, element_env, font_size)
                            },
                            clone_edges: !atomic
                                && keyword(&style.values, sm::StyleProperty::BoxDecorationBreak)
                                    == Some("clone"),
                            contains,
                            anchor_names: anchor::names(keyword(
                                &style.values,
                                sm::StyleProperty::AnchorName,
                            )),
                            positioned: (!atomic
                                && matches!(
                                    keyword(&style.values, sm::StyleProperty::Position),
                                    Some("relative" | "sticky")
                                ))
                            .then(|| {
                                let mut shell = element.clone();
                                shell.children.clear();
                                shell.generated_boxes = None;
                                Box::new(InlinePositioned {
                                    element: shell,
                                    inherited: inherited.clone(),
                                    env: element_env,
                                    inherited_zoom: env.zoom,
                                    laid_out: None,
                                    transforms: TransformStyles::new(),
                                })
                            }),
                            display: display.to_owned(),
                            position: keyword(&style.values, sm::StyleProperty::Position)
                                .map(str::to_owned),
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
                            vertical_align: keyword(
                                &style.values,
                                sm::StyleProperty::VerticalAlign,
                            )
                            .map(str::to_owned),
                            intrinsic: None,
                            replaced: None,
                            border_box_width,
                            border_box_height,
                            percent_height_basis,
                            cross_start_items,
                            resolved_percent_height,
                            content_area,
                            paint_transform: (atomic
                                || crate::transform::replaced(Some(&element.tag)))
                            .then(|| {
                                crate::transform::TransformStyle::of(
                                    &style.values,
                                    element_env,
                                    font_size,
                                    false,
                                )
                            })
                            .flatten(),
                            effective_zoom: element_env.zoom,
                            inline_content_ascent: 0.0,
                            inline_content_descent: 0.0,
                            inline_content_line_height: 0.0,
                            subtree: atomic.then_some(InlineSubtree {
                                element: element.clone(),
                                inherited: inherited.clone(),
                                env: element_env,
                                inherited_zoom: env.zoom,
                                content_box,
                                out_of_flow: Vec::new(),
                                root: None,
                                facts: LayoutFacts::new(),
                                transforms: TransformStyles::new(),
                                width_basis: element_env.width,
                                baseline: atomic_baseline::Rule::of(
                                    &element.tag,
                                    &style,
                                    display,
                                    BoxContainment::of(&style, element_env, font_size).layout,
                                ),
                            }),
                            align,
                            leading: if atomic {
                                inline_align::Leading::default()
                            } else {
                                inline_align::Leading::of(
                                    &item_text_style,
                                    inline_align::relative_line_height(&style),
                                    text_rules::TextRules::of(&style, element_env).leading_share,
                                    measurer,
                                )
                            },
                            rise: 0.0,
                            group: None,
                            around: None,
                            annotation,
                            text_lift: 0.0,
                            style: item_text_style.clone(),
                            bidi: bidi::Controls::of_style(&style),
                        });
                        Some(items.len() - 1)
                    });
                    let content_start = chars.len();
                    let edges = item
                        .filter(|item| creates_item && !items[*item].atomic)
                        .map(|item| {
                            InlineItemEdges::of(&items[item], item, containing_item, &style)
                        });
                    if let Some(edges) = &edges {
                        edges.open(chars);
                    }
                    if style.ruby == Some(ruby::Role::Ruby) {
                        let text = text_style(&style, element_env);
                        let rules = text_rules::TextRules::of(&style, element_env);
                        for (base, annotation) in
                            ruby::pairs(element.visual_children(), &style, element_env)
                        {
                            // White space after the last annotation shows nothing.
                            if annotation.is_none()
                                && base.iter().all(|node| whitespace_only_text(node))
                            {
                                continue;
                            }
                            let start = chars.len();
                            let mut middle = start;
                            for (node, last) in base
                                .into_iter()
                                .map(|node| (node, false))
                                .chain(annotation.map(|node| (node, true)))
                            {
                                if last {
                                    middle = chars.len();
                                }
                                append_chars(
                                    std::slice::from_ref(node),
                                    &style,
                                    element_env,
                                    &mut InlineCharState {
                                        items,
                                        chars,
                                        measurer,
                                    },
                                    item,
                                    creates_item,
                                );
                            }
                            if annotation.is_some() {
                                ruby::trim(chars, middle);
                                ruby::enclose(chars, (start, middle), item, &text, rules);
                            }
                        }
                    } else {
                        append_chars(
                            element.visual_children(),
                            &style,
                            element_env,
                            &mut InlineCharState {
                                items,
                                chars,
                                measurer,
                            },
                            item,
                            creates_item,
                        );
                    }
                    if let Some(edges) = &edges
                        && static_position::is_empty(&chars[content_start..])
                    {
                        let around = || {
                            let share = text_rules::TextRules::of(inherited, env).leading_share;
                            let relative = inline_align::relative_line_height(inherited);
                            let style = text_style(inherited, env);
                            inline_align::Leading::of(&style, relative, share, measurer).strut(1.0)
                        };
                        let index = edges.item;
                        chars.extend(static_position::hold_strut(&items[index], index, around));
                    }
                    if let Some(edges) = &edges {
                        edges.close(chars);
                    }
                    if creates_item
                        && let Some(item) = item.filter(|item| items[*item].atomic)
                        && !chars[content_start..].iter().any(|part| {
                            part.item
                                .is_some_and(|nested| atomic_root(items, nested) == item)
                        })
                    {
                        chars.push(InlineChar {
                            side: None,
                            bidi: Default::default(),
                            edge: None,
                            rules: Default::default(),
                            glyph: Default::default(),
                            hyphen_after: None,
                            tab: None,
                            break_all: false,
                            ch: '\u{fffc}',
                            item: Some(item),
                            node_id: None,
                            list_marker: false,
                            style: items[item].style.clone(),
                        });
                    }
                }
                sm::Node::Fragment(fragment) => append_chars(
                    &fragment.children,
                    inherited,
                    env,
                    &mut InlineCharState {
                        items,
                        chars,
                        measurer,
                    },
                    containing_item,
                    direct_child_of_item,
                ),
                _ => {}
            }
        }
    }

    fn atomic_root(items: &[InlineItem], mut item: usize) -> usize {
        while let Some(container) = items[item].container {
            if !items[container].atomic {
                break;
            }
            item = container;
        }
        item
    }

    let mut items = Vec::new();
    let mut chars = Vec::new();
    for part in parts {
        append_chars(
            std::slice::from_ref(part.node),
            &part.inherited,
            env,
            &mut InlineCharState {
                items: &mut items,
                chars: &mut chars,
                measurer,
            },
            None,
            false,
        );
    }

    let mut normalized: Vec<InlineChar> = Vec::new();
    let mut pending_space: Option<InlineChar> = None;
    // Box edges are invisible to white space collapsing (CSS Text 3 §4.1.1): only text
    // before a space decides whether it collapses.
    let mut has_text = false;
    let mut ends_with_collapsible = false;
    for mut part in chars {
        if part.edge.is_some() {
            if let Some(space) = pending_space.take() {
                normalized.push(space);
                ends_with_collapsible = true;
            }
            normalized.push(part);
            continue;
        }
        // The white space of an annotation is its own.
        if part.glyph.annotation {
            normalized.push(part);
            continue;
        }
        let preserve_spaces = matches!(
            part.style.white_space.as_str(),
            "pre" | "pre-wrap" | "break-spaces"
        );
        let preserve_newlines =
            part.node_id.is_none() || preserve_spaces || part.style.white_space == "pre-line";
        if matches!(part.ch, '\n' | '\r') {
            if preserve_newlines {
                if let Some(space) = pending_space.take() {
                    normalized.push(space);
                }
                normalized.push(part);
                has_text = true;
                ends_with_collapsible = false;
            } else if has_text && !ends_with_collapsible && pending_space.is_none() {
                part.ch = ' ';
                pending_space = Some(part);
            }
            continue;
        }
        if wrapping_space(part.ch) {
            if preserve_spaces {
                if let Some(space) = pending_space.take() {
                    normalized.push(space);
                }
                normalized.push(part);
                has_text = true;
                ends_with_collapsible = false;
            } else if has_text && !ends_with_collapsible && pending_space.is_none() {
                part.ch = ' ';
                pending_space = Some(part);
            }
            continue;
        }
        if let Some(space) = pending_space.take() {
            normalized.push(space);
        }
        normalized.push(part);
        has_text = true;
        ends_with_collapsible = false;
    }
    // A collapsible space at the end of the content hangs even when box edges follow it.
    if ends_with_collapsible
        && let Some(space) = normalized.iter().rposition(|part| part.edge.is_none())
    {
        normalized.remove(space);
    }
    if let Some(part) = parts.first() {
        bidi::resolve(
            &mut normalized,
            &items,
            bidi::Paragraph::of(&part.inherited),
            |item| Some(atomic_root(&items, item)).filter(|root| items[*root].atomic),
        );
    }

    glyph_space::prepare(&mut normalized, measurer);
    ruby::place(&mut normalized, &items, measurer);

    let block_wraps = parts.first().is_none_or(|part| {
        !matches!(
            keyword(&part.inherited.values, sm::StyleProperty::WhiteSpace),
            Some("nowrap" | "pre")
        )
    });
    let breaks = text_rules::Breaks::of(&normalized, &items, block_wraps);

    let mut tokens = Vec::new();
    // The first character of each token and the one after its last.
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut word: Vec<InlineChar> = Vec::new();
    let mut index = 0usize;
    macro_rules! end_word {
        () => {
            if !word.is_empty() {
                tokens.push(measured_token(&items, &word, measurer, false));
                spans.push((index - word.len(), index));
                word.clear();
            }
        };
    }
    while index < normalized.len() {
        if let Some(item_index) = normalized[index]
            .item
            .map(|item_index| atomic_root(&items, item_index))
            .filter(|item_index| items[*item_index].atomic)
        {
            end_word!();
            let mut end = index + 1;
            while end < normalized.len()
                && normalized[end]
                    .item
                    .is_some_and(|nested| atomic_root(&items, nested) == item_index)
            {
                end += 1;
            }
            let mut token = measured_token(&items, &normalized[index..end], measurer, false);
            // Nested replaced elements are part of the containing atomic inline box (CSS 2.1
            // §9.2.2/§10.8): they contribute their used object size to the container's line
            // content instead of measuring U+FFFC as glyph text.
            let mut has_nested_block_replaced = false;
            for segment in &mut token.segments {
                let Some(segment_item) = segment
                    .item
                    .filter(|segment_item| *segment_item != item_index)
                else {
                    continue;
                };
                let nested = &items[segment_item];
                if let Some((width, height)) = nested.intrinsic {
                    has_nested_block_replaced |=
                        nested.replaced.is_some() && block_level_display(&nested.display);
                    segment.text.clear();
                    segment.width = width + nested.horizontal_start + nested.horizontal_end;
                    segment.height = height + nested.vertical_extras;
                    segment.ascent = 0.0;
                    segment.layout_ascent = segment.height;
                    segment.layout_descent = 0.0;
                }
            }
            if has_nested_block_replaced {
                // Collapsible white space beside a block-level child generates no box (CSS 2.1
                // §9.2.2.1), and a white-space-only run between flex items is not rendered
                // (CSS Flexbox §4). It must not add a space advance or a line-height strut.
                for segment in &mut token.segments {
                    if segment.item == Some(item_index)
                        && matches!(segment.style.white_space.as_str(), "normal" | "nowrap")
                        && segment
                            .text
                            .chars()
                            .all(|ch| matches!(ch, ' ' | '\t' | '\n' | '\r'))
                    {
                        segment.width = 0.0;
                        segment.layout_ascent = 0.0;
                        segment.layout_descent = 0.0;
                    }
                }
            }
            token.width = token.segments.iter().map(|segment| segment.width).sum();
            // U+FFFC is only the object placeholder. A block-level replaced child inside an
            // atomic inline box does not create an inline strut of its own; recomputing from
            // the real content segments keeps a sole 20px block child from becoming a 24px
            // line box merely because the atomic box's font line-height is 24px. Inline-level
            // replaced children keep the existing strut behavior.
            let content_line_height = if has_nested_block_replaced {
                0.0
            } else {
                token.line_height
            };
            token.line_height = token
                .segments
                .iter()
                .map(|segment| segment.layout_ascent + segment.layout_descent)
                .fold(content_line_height, f64::max);
            if items[item_index].replaced.is_none() {
                let content_ascent = token
                    .segments
                    .iter()
                    .filter(|segment| {
                        segment
                            .item
                            .is_some_and(|item| inline_item_within(&items, item, item_index))
                    })
                    .map(|segment| segment.layout_ascent)
                    .fold(0.0f64, f64::max);
                let content_descent = token
                    .segments
                    .iter()
                    .filter(|segment| {
                        segment
                            .item
                            .is_some_and(|item| inline_item_within(&items, item, item_index))
                    })
                    .map(|segment| segment.layout_descent)
                    .fold(0.0f64, f64::max);
                items[item_index].inline_content_ascent = content_ascent;
                items[item_index].inline_content_descent = content_descent;
                items[item_index].inline_content_line_height = token.line_height;
                let display = items[item_index].display.clone();
                if matches!(
                    display.as_str(),
                    "inline-block" | "inline-flex" | "inline-grid" | "inline-table"
                ) && !replaced_element_tag(&items[item_index].tag.clone().unwrap_or_default())
                {
                    let fallback_width = token.width.max(0.0);
                    let probe_input = items[item_index].subtree.as_ref().map(|subtree| {
                        let mut element = subtree.element.clone();
                        apply_resolved_atomic_child_heights(&mut element, &items);
                        (element, subtree.inherited.clone(), subtree.env)
                    });
                    if let Some((element, inherited, subtree_env)) = probe_input {
                        let computed = compute_element_style(&element, &inherited, subtree_env);
                        match inline_atomic_subtree_probe(
                            AtomicInlineProbeInput {
                                element: &element,
                                style: &computed,
                                inherited: &inherited,
                                env: subtree_env,
                                display: &display,
                            },
                            None,
                            Some(fallback_width),
                            AtomicOuterHeightBasis::Unproven,
                            measurer,
                        ) {
                            Ok((root, facts, transforms)) => {
                                let item = &mut items[item_index];
                                if root.width.is_finite() {
                                    item.border_box_width = Some(root.width);
                                }
                                if root.height.is_finite() {
                                    item.border_box_height = Some(root.height);
                                }
                                if let Some(subtree) = item.subtree.as_mut() {
                                    subtree.root = Some(Box::new(root));
                                    subtree.facts = facts;
                                    subtree.transforms = transforms;
                                }
                            }
                            Err(_) => {
                                let item = &mut items[item_index];
                                let reason = "inline atomic contents: nested layout is not proven"
                                    .to_owned();
                                if !item.unresolved.contains(&reason) {
                                    item.unresolved.push(reason);
                                }
                            }
                        }
                    }
                }
            }
            atomic_baseline::apply(&mut items[item_index]);
            let item = &items[item_index];
            let item_style = item.style.clone();
            let bidi = normalized[index].bidi;
            let box_segment = |item: Option<usize>, width: f64| InlineSegment {
                bidi,
                place: inline_align::Placement::default(),
                item,
                node_id: None,
                list_marker: false,
                text: String::new(),
                width,
                height: 0.0,
                ascent: 0.0,
                layout_ascent: 0.0,
                layout_descent: 0.0,
                style: item_style.clone(),
                break_widths: Vec::new(),
                glyph: Default::default(),
            };
            if let Some((width, _)) = item.intrinsic {
                token.segments = vec![box_segment(
                    Some(item_index),
                    width + item.horizontal_start + item.horizontal_end,
                )];
                token.replaced = item.replaced;
            } else {
                token
                    .segments
                    .insert(0, box_segment(Some(item_index), item.horizontal_start));
                token
                    .segments
                    .push(box_segment(Some(item_index), item.horizontal_end));
                for segment in &mut token.segments {
                    segment.bidi = bidi;
                }
            }
            if item.margin_left != 0.0 {
                token
                    .segments
                    .insert(0, box_segment(None, item.margin_left));
            }
            if item.margin_right != 0.0 {
                token.segments.push(box_segment(None, item.margin_right));
            }
            token.width = item
                .border_box_width
                .filter(|_| item.intrinsic.is_none())
                .map_or_else(
                    || token.segments.iter().map(|segment| segment.width).sum(),
                    |width| item.margin_left + width + item.margin_right,
                );
            token.atomic = Some(item_index);
            // Line breaks and spaces inside an atomic box are not those of the line it is in.
            token.hard_break = false;
            token.preserved_space = false;
            inline_align::set_atomic_box(&mut token, item, item_index);
            tokens.push(token);
            spans.push((index, end));
            index = end;
            continue;
        }
        let part = normalized[index].clone();
        // CSS Text 3 §4.1.3: with `break-spaces` a preserved space never hangs, and the
        // only break around it is after it. The first space after a word joins the word.
        if part.ch == ' ' && part.style.white_space == "break-spaces" && !word.is_empty() {
            word.push(part);
            index += 1;
            end_word!();
            continue;
        }
        if part.ch == static_position::PLACEHOLDER && part.edge.is_some() {
            // The place of an out-of-flow box never moves with the word around it.
            end_word!();
            tokens.push(measured_token(&items, &[part], measurer, false));
            spans.push((index, index + 1));
        } else if part.ch == text_rules::BREAK_HERE && part.edge.is_some() {
            end_word!();
        } else if part.edge.is_some()
            && part.ch == INLINE_EDGE_CLOSE
            && word.is_empty()
            && tokens
                .last()
                .is_some_and(|last| last.tail || last.space && !last.hard_break)
        {
            let mut token = measured_token(&items, &[part], measurer, false);
            token.tail = true;
            tokens.push(token);
            spans.push((index, index + 1));
        } else if wrapping_space(part.ch) {
            end_word!();
            tokens.push(measured_token(&items, &[part], measurer, true));
            spans.push((index, index + 1));
        } else {
            if breaks.before(index) {
                end_word!();
            }
            let hyphen = part.hyphen_after.clone();
            let hyphen_style = part.style.clone();
            word.push(part);
            if let Some(text) = hyphen {
                index += 1;
                end_word!();
                let width = measurer.measure(&text, &hyphen_style, None).width;
                if let Some(token) = tokens.last_mut() {
                    token.hyphen = Some((text, width));
                }
                continue;
            }
        }
        index += 1;
    }
    end_word!();
    breaks.join(&mut tokens, &spans, &normalized);
    text_rules::kern_spaces(&mut tokens, measurer);
    shaping::kern_letters(&items, &mut tokens, measurer);
    hyphenation::keep_last_word(&mut tokens);
    inline_align::resolve(&mut items, &mut tokens);
    (items, tokens)
}

#[cfg(test)]
mod tests {
    use super::inline_content_for;
    use crate::{
        engine::{
            inline::lines::measure_inline_tokens,
            tests::{BrowserRoundedMetricsMeasurer, declaration, element, keyword, px, text},
        },
        measure::{DeterministicTextMeasurer, TextMeasure, TextMeasurer, TextStyle},
        style::{ComputedStyle, FontUnitMetrics, LayoutEnvironment, compute_style},
    };
    use dui_core::source_model as sm;
    use std::collections::BTreeMap;

    #[test]
    fn anywhere_has_its_own_minimum_but_uses_emergency_line_breaks() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let mut style = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let label = "abcdefghij";
        for rule in ["normal", "break-word", "anywhere"] {
            style
                .values
                .insert(sm::StyleProperty::OverflowWrap, keyword(rule));
            let (_, tokens) = inline_content_for(&[text("id", label)], &style, env, &mut measurer);
            let measure =
                |limit, min, nowrap| measure_inline_tokens(&tokens, limit, min, nowrap, 12.0, &[]);
            let (max, height) = measure(None, false, false);
            let (min, _) = measure(None, true, false);
            assert_eq!(measure(None, true, true).0, max);
            assert_eq!(measure(Some(max / 2.0), false, true).0, max);
            if rule == "anywhere" {
                assert!((min * label.len() as f64 - max).abs() < 0.01);
            } else {
                assert_eq!(min, max);
            }
            let (_, narrow) = measure(Some(max / 2.0), false, false);
            assert_eq!(narrow > height, rule != "normal");
        }
    }

    #[test]
    fn word_break_reduces_min_content_without_losing_long_identifiers() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let label = "Ab9".repeat(128);
        let mut measurer = DeterministicTextMeasurer::default();
        let mut inherited = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        for rule in ["normal", "break-all"] {
            inherited
                .values
                .insert(sm::StyleProperty::WordBreak, keyword(rule));
            let (_, tokens) =
                inline_content_for(&[text("id", &label)], &inherited, env, &mut measurer);
            let (min, _) = measure_inline_tokens(&tokens, None, true, false, 12.0, &[]);
            let (max, _) = measure_inline_tokens(&tokens, None, false, false, 12.0, &[]);
            assert!(max > env.width);
            if rule == "normal" {
                assert_eq!(min, max);
            } else {
                assert!((min * label.len() as f64 - max).abs() < 0.01);
            }
            let output: String = tokens
                .iter()
                .flat_map(|token| &token.segments)
                .map(|segment| segment.text.as_str())
                .collect();
            assert_eq!(output, label);
        }
    }

    struct NormalMetricsMeasurer;

    impl TextMeasurer for NormalMetricsMeasurer {
        fn measure(
            &mut self,
            text: &str,
            style: &TextStyle,
            _available_width: Option<f64>,
        ) -> TextMeasure {
            TextMeasure {
                width: text.chars().count() as f64 * style.font.size * 0.5,
                height: 17.0,
                ascent: 13.0,
            }
        }
    }

    #[test]
    fn inline_normal_line_height_comes_from_the_measurer() {
        let inherited = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut measurer = NormalMetricsMeasurer;
        let (_, tokens) =
            inline_content_for(&[text("t1", "normal")], &inherited, env, &mut measurer);
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].line_height, 17.0);
        assert_eq!(tokens[0].segments[0].height, 17.0);
    }

    #[test]
    fn hyphenated_words_expose_soft_wrap_opportunities() {
        let inherited = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let (items, tokens) =
            inline_content_for(&[text("t1", "dui-core")], &inherited, env, &mut measurer);
        assert!(items.is_empty());
        assert_eq!(tokens.len(), 2);
        assert!(!tokens[0].space);
        assert!(!tokens[1].space);
        assert!(tokens[0].width < tokens[0].width + tokens[1].width);
    }

    #[test]
    fn atomic_inline_blocks_keep_spaces_together_and_include_box_extras() {
        let mut span = element("badge", "span", vec![text("badge-text", "None (0)")]);
        span.style = vec![
            declaration(
                sm::StyleProperty::Display,
                sm::StyleValue::Keyword {
                    value: "inline-block".to_owned(),
                },
            ),
            declaration(sm::StyleProperty::PaddingStart, px(8.0)),
            declaration(sm::StyleProperty::PaddingEnd, px(8.0)),
            declaration(sm::StyleProperty::PaddingTop, px(2.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(2.0)),
            declaration(sm::StyleProperty::BorderStyle, keyword("solid")),
            declaration(sm::StyleProperty::BorderLeftWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderRightWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
        ];
        let inherited = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let (items, tokens) =
            inline_content_for(&[sm::Node::Element(span)], &inherited, env, &mut measurer);
        assert_eq!(items.len(), 1);
        assert!(items[0].atomic);
        assert_eq!(tokens.len(), 1);
        assert_eq!(
            tokens[0].segments.first().map(|segment| segment.width),
            Some(9.0)
        );
        assert_eq!(
            tokens[0].segments.last().map(|segment| segment.width),
            Some(9.0)
        );
        assert!((tokens[0].line_height - 25.2).abs() < 0.001);
        let layout_height = tokens[0]
            .segments
            .iter()
            .map(|segment| segment.layout_ascent + segment.layout_descent)
            .fold(0.0f64, f64::max);
        assert!((layout_height - 25.2).abs() < 0.001);
    }

    #[test]
    fn explicit_line_height_uses_integral_font_metrics_for_half_leading() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let empty = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let inherited = compute_style(
            &[
                declaration(sm::StyleProperty::FontSize, px(13.5)),
                declaration(sm::StyleProperty::LineHeight, px(20.925)),
                declaration(sm::StyleProperty::FontFamily, keyword("sans")),
            ],
            &empty,
            env,
        );
        let mut mono = element("mono", "code", vec![text("mono-text", "code")]);
        mono.style
            .push(declaration(sm::StyleProperty::FontFamily, keyword("mono")));
        let nodes = vec![text("plain", "plain"), sm::Node::Element(mono)];
        let mut measurer = BrowserRoundedMetricsMeasurer;
        let (_, tokens) = inline_content_for(&nodes, &inherited, env, &mut measurer);
        let (_, height) = measure_inline_tokens(&tokens, None, false, false, 20.925, &[]);
        assert!(
            (height - 20.925).abs() < 0.001,
            "raw fractional metrics would expand this mixed-font line to 21.275px; got {height}"
        );
    }

    struct FallbackAwareMetricsMeasurer;

    impl FallbackAwareMetricsMeasurer {
        const PRIMARY_ASCENT: f64 = 10.997314453125;
        const PRIMARY_DESCENT: f64 = 2.3994140625;
        const FALLBACK_ASCENT: f64 = 10.23752074688673;
        const FALLBACK_DESCENT: f64 = 3.41250691562891;

        fn uses_fallback(text: &str) -> bool {
            !text.is_ascii()
        }

        fn shaped_metrics(text: &str) -> (f64, f64) {
            if Self::uses_fallback(text) {
                (Self::FALLBACK_ASCENT, Self::FALLBACK_DESCENT)
            } else {
                (Self::PRIMARY_ASCENT, Self::PRIMARY_DESCENT)
            }
        }
    }

    impl TextMeasurer for FallbackAwareMetricsMeasurer {
        fn measure(
            &mut self,
            text: &str,
            style: &TextStyle,
            _available_width: Option<f64>,
        ) -> TextMeasure {
            let (ascent, descent) = Self::shaped_metrics(text);
            TextMeasure {
                width: text.chars().count() as f64 * 5.0,
                height: style.line_height.unwrap_or(ascent + descent),
                ascent,
            }
        }

        fn shaped_font_metrics(&mut self, text: &str, _style: &TextStyle) -> Option<(f64, f64)> {
            Some(Self::shaped_metrics(text))
        }

        fn first_available_font_metrics(&mut self, _style: &TextStyle) -> Option<(f64, f64)> {
            Some((Self::PRIMARY_ASCENT, Self::PRIMARY_DESCENT))
        }
    }

    #[test]
    fn explicit_line_height_ignores_glyph_fallback_font_metrics() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let empty = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let inherited = compute_style(
            &[
                declaration(sm::StyleProperty::FontSize, px(11.375)),
                declaration(sm::StyleProperty::LineHeight, px(16.25)),
                declaration(sm::StyleProperty::FontFamily, keyword("primary")),
            ],
            &empty,
            env,
        );
        let nodes = vec![text("cjk", "한"), text("latin", ".")];
        let mut measurer = FallbackAwareMetricsMeasurer;
        let (_, tokens) = inline_content_for(&nodes, &inherited, env, &mut measurer);
        let (_, height) = measure_inline_tokens(&tokens, None, false, false, 16.25, &[]);
        assert!(
            (height - 16.25).abs() < 0.001,
            "mixing first-font ascent with fallback descent would expand the line to 17.25px; got {height}"
        );
    }

    #[test]
    fn normal_line_height_keeps_shaped_fallback_font_metrics() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let empty = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let inherited = compute_style(
            &[
                declaration(sm::StyleProperty::FontSize, px(11.375)),
                declaration(sm::StyleProperty::FontFamily, keyword("primary")),
            ],
            &empty,
            env,
        );
        let nodes = vec![text("cjk", "한"), text("latin", ".")];
        let mut measurer = FallbackAwareMetricsMeasurer;
        let (_, tokens) = inline_content_for(&nodes, &inherited, env, &mut measurer);
        let fallback_line_height = 11.375 * 1.2;
        let (_, height) =
            measure_inline_tokens(&tokens, None, false, false, fallback_line_height, &[]);
        let expected = FallbackAwareMetricsMeasurer::PRIMARY_ASCENT
            + FallbackAwareMetricsMeasurer::FALLBACK_DESCENT;
        assert!(
            (height - expected).abs() < 0.001,
            "line-height: normal must keep shaped fallback metrics; expected {expected}, got {height}"
        );
    }
}
