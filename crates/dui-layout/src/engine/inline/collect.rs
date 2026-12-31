//! Collects the characters and the inline boxes of the inline nodes of a block.

use super::{
    collected_item::ItemSurroundings,
    display::{boxless, flow_break, inline_replaced_element},
    floats::{can_extract_atomic_sized_float, push_float_inside_inline_unknown},
    item_edges::InlineItemEdges,
    items::{InlineChar, InlineItem, TabStop},
};
use crate::{
    engine::{
        element_style::{compute_element_style, default_display},
        hyphenation, inline_align,
        model_text::{literal_expr, whitespace_only_text},
        reasons::push_unresolved_once,
        replaced::inline_box::{ReplacedParent, append_replaced},
        ruby,
        shared_style::SharedStyle,
        small_caps, static_position,
        style_values::{keyword, physical_float_side, proven_non_auto_inset},
        text_rules,
        text_style::{font_environment, specified_font_size_of, text_style},
        zoom::apply_element_zoom,
    },
    letter_case,
    measure::TextMeasurer,
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;

/// What the nodes being collected are inside.
#[derive(Clone, Copy)]
pub(super) struct Surroundings<'a> {
    pub(super) inherited: &'a ComputedStyle,
    pub(super) env: LayoutEnvironment,
    /// The inline box around the nodes, and whether they are its direct children.
    pub(super) item: Option<usize>,
    pub(super) direct: bool,
}

/// An element that has a place in the inline content, with its style.
pub(super) struct InlineElement<'a> {
    pub(super) element: &'a sm::Element,
    pub(super) style: ComputedStyle,
    pub(super) env: LayoutEnvironment,
}

impl InlineElement<'_> {
    pub(super) fn display(&self) -> &str {
        keyword(&self.style.values, sm::StyleProperty::Display)
            .unwrap_or_else(|| default_display(&self.element.tag))
    }

    pub(super) fn atomic(&self) -> bool {
        atomic_inline_display(self.display())
    }

    pub(super) fn font_size(&self) -> f64 {
        specified_font_size_of(&self.style, self.env, self.env.root_font_size)
    }
}

pub(super) fn atomic_inline_display(display: &str) -> bool {
    matches!(
        display,
        "inline-block" | "inline-flex" | "inline-grid" | "inline-table"
    )
}

/// The outermost of the atomic boxes that hold an item, or the item itself.
pub(super) fn atomic_root(items: &[InlineItem], mut item: usize) -> usize {
    while let Some(container) = items[item].container {
        if !items[container].atomic {
            break;
        }
        item = container;
    }
    item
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

/// The text of a node as `text-transform` and `text-security` show it, after the text that
/// was collected before it.
pub(in crate::engine) fn shown_text(
    text: &sm::Text,
    inherited: &ComputedStyle,
    before: &[InlineChar],
) -> String {
    let content = text
        .parts
        .iter()
        .filter_map(literal_expr)
        .collect::<String>();
    let content = match keyword(&inherited.values, sm::StyleProperty::TextTransform) {
        None | Some("none") => content,
        Some(transform) => {
            let language =
                keyword(&inherited.values, sm::StyleProperty::ContentLanguage).unwrap_or_default();
            letter_case::shown(&content, transform, language, &word_before(before))
        }
    };
    if text_rules::redacted(inherited) {
        return text_rules::placeholders(&content);
    }
    match text_rules::text_mask(inherited) {
        Some(mask) => text_rules::masked(&content, &mask),
        None => content,
    }
}

/// The unfinished word at the end of the collected text. The edges of inline boxes do not end
/// it.
fn word_before(chars: &[InlineChar]) -> String {
    let mut word: Vec<char> = chars
        .iter()
        .rev()
        .filter(|ch| ch.edge.is_none())
        .map(|ch| ch.ch)
        .take_while(|ch| !ch.is_whitespace())
        .collect();
    word.reverse();
    word.into_iter().collect()
}

pub(super) struct Collector<'a> {
    pub(super) items: Vec<InlineItem>,
    pub(super) chars: Vec<InlineChar>,
    pub(super) measurer: &'a mut dyn TextMeasurer,
}

impl<'a> Collector<'a> {
    pub(super) fn new(measurer: &'a mut dyn TextMeasurer) -> Self {
        Self {
            items: Vec::new(),
            chars: Vec::new(),
            measurer,
        }
    }

    pub(super) fn collect(&mut self, nodes: &[sm::Node], around: Surroundings<'_>) {
        for node in nodes {
            match node {
                sm::Node::Text(text) => self.collect_text(text, around),
                sm::Node::Element(element) => self.collect_element(node, element, around),
                sm::Node::Fragment(fragment) => self.collect(&fragment.children, around),
                _ => {}
            }
        }
    }

    fn collect_text(&mut self, text: &sm::Text, around: Surroundings<'_>) {
        let Surroundings { inherited, env, .. } = around;
        let style = SharedStyle::from(text_style(inherited, env));
        let node_id: std::sync::Arc<str> = text.id.as_str().into();
        let content = shown_text(text, inherited, &self.chars);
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
            TabStop::resolve(inherited, env, &style, self.measurer).map(std::sync::Arc::new)
        } else {
            None
        };
        let hyphenation = match &soft_hyphen {
            Some(_) if !break_all => hyphenation::places_in(&content, inherited, self.measurer),
            Some(_) | None => Default::default(),
        };
        rules.unhyphenated = hyphenation.no_patterns;
        let mut places = hyphenation.places.into_iter().peekable();
        let caps = small_caps::Caps::of(&style, inherited, self.measurer);
        let style = caps.style.unwrap_or(style);
        let small_caps = caps.faked;
        let mut smaller = false;
        let one = |ch: char, style: &SharedStyle, rules| InlineChar {
            rules,
            tab: if ch == '\t' { tab.clone() } else { None },
            break_all,
            node_id: Some(node_id.clone()),
            ..InlineChar::mark(ch, around.item, style.clone())
        };
        for (at, ch) in content.char_indices() {
            rules.marks.check_joiner(&content, at, ch);
            if places.next_if_eq(&at).is_some()
                && let Some(previous) = self.chars.last_mut()
            {
                previous.hyphen_after.clone_from(&soft_hyphen);
                previous.glyph.divided = true;
            }
            // A soft hyphen draws nothing. It is a break opportunity that
            // shows the hyphenation character when a line ends there.
            if ch == text_rules::SOFT_HYPHEN && rules.marks.mark(ch, 0.0).is_none() {
                let text = self.chars.iter_mut().rev().find(|part| part.edge.is_none());
                if let Some(previous) = text {
                    previous.hyphen_after.clone_from(&soft_hyphen);
                }
                continue;
            }
            let small = small_caps
                .as_ref()
                .and_then(|faked| faked.small(ch, smaller));
            smaller = small.is_some();
            match small {
                Some((capitals, style)) => {
                    self.chars.extend(capitals.map(|ch| one(ch, style, rules)));
                }
                None => self.chars.push(one(ch, &style, rules)),
            }
        }
    }

    fn collect_element(
        &mut self,
        node: &sm::Node,
        element: &sm::Element,
        around: Surroundings<'_>,
    ) {
        let Surroundings { inherited, env, .. } = around;
        let mut style = compute_element_style(element, inherited, env);
        let element_env = apply_element_zoom(&mut style, env);
        let (element_env, _) = font_environment(
            &mut style,
            inherited,
            element_env,
            &mut *self.measurer,
            (env.font.rlh, env.font.root),
            false,
        );
        let boxed = InlineElement {
            element,
            style,
            env: element_env,
        };
        if boxed.display() == "none" {
            return;
        }
        if boxless(element, boxed.display()) {
            self.collect(
                element.visual_children(),
                Surroundings {
                    inherited: &boxed.style,
                    env: element_env,
                    ..around
                },
            );
            return;
        }
        if self.leave_out_of_flow(node, &boxed, around) || self.leave_float(node, &boxed, around) {
            return;
        }
        if inline_replaced_element(element) {
            let parent = ReplacedParent {
                style: inherited,
                env,
                inline: around.item.map(|index| (index, around.direct)),
            };
            append_replaced(
                element,
                &boxed.style,
                element_env,
                &mut self.items,
                &mut self.chars,
                parent,
                self.measurer,
            );
            return;
        }
        // An in-flow HTML break survives whitespace collapsing and
        // nowrap. It has no source text or glyph advance of its own.
        if flow_break(element, &boxed.style, boxed.display())
            && !around.item.is_some_and(|i| self.items[i].atomic)
        {
            let style = text_style(&boxed.style, element_env);
            self.chars.push(InlineChar::mark('\n', around.item, style));
            return;
        }
        // CSS Text 3 §5.1: a line may end at a `<wbr>` even where text does not
        // wrap.
        if element.tag.eq_ignore_ascii_case("wbr") && boxed.display() == "inline" {
            let style = text_style(&boxed.style, element_env);
            self.chars.push(InlineChar {
                edge: Some(0.0),
                ..InlineChar::mark(text_rules::BREAK_HERE, around.item, style)
            });
        }
        self.collect_box(&boxed, around);
    }

    /// Takes an absolutely positioned element out of the content, and leaves a mark where it
    /// was. Returns whether it did.
    fn leave_out_of_flow(
        &mut self,
        node: &sm::Node,
        boxed: &InlineElement<'_>,
        around: Surroundings<'_>,
    ) -> bool {
        let style = &boxed.style;
        let position = keyword(&style.values, sm::StyleProperty::Position);
        if !matches!(position, Some("absolute" | "fixed")) {
            return false;
        }
        // A box laid out outside this line keeps its place in it. One held
        // by an atomic or positioned inline box is laid out there instead.
        let mut escaping = true;
        let mut ancestor = around.item;
        while let Some(index) = ancestor {
            escaping &= !self.items[index].atomic
                && self.items[index]
                    .position
                    .as_deref()
                    .is_none_or(|position| position == "static");
            ancestor = self.items[index].parent;
        }
        if escaping {
            let style = text_style(around.inherited, around.env);
            self.chars.push(static_position::place_mark(
                &boxed.element.id,
                around.item,
                style,
            ));
        }
        let Some(container) = around.item else {
            return true;
        };
        if position == Some("absolute") && around.direct {
            let item = &mut self.items[container];
            let positioned = item
                .position
                .as_deref()
                .is_some_and(|position| position != "static");
            let inset = |start, end| {
                proven_non_auto_inset(&style.values, start)
                    || proven_non_auto_inset(&style.values, end)
            };
            if item.atomic
                && positioned
                && inset(sm::StyleProperty::Left, sm::StyleProperty::Right)
                && inset(sm::StyleProperty::Top, sm::StyleProperty::Bottom)
                && let Some(subtree) = item.subtree.as_mut()
            {
                subtree.out_of_flow.push(node.clone());
            }
        }
        if !self.items[container].atomic {
            hold_positioned_child(&mut self.items, container, node, around.direct);
        }
        true
    }

    /// Leaves a mark for a floating element that its block lays out, or gives it to the atomic
    /// box around it, where that lays it out. Returns whether it did.
    fn leave_float(
        &mut self,
        node: &sm::Node,
        boxed: &InlineElement<'_>,
        around: Surroundings<'_>,
    ) -> bool {
        if physical_float_side(&boxed.style).is_none() {
            return false;
        }
        let Some(container) = around.item else {
            // The block places it beside the line that holds this mark.
            let style = text_style(around.inherited, around.env);
            self.chars
                .push(static_position::place_mark(&boxed.element.id, None, style));
            return true;
        };
        if inline_replaced_element(boxed.element) {
            return false;
        }
        if can_extract_atomic_sized_float(
            &boxed.style,
            boxed.env,
            boxed.font_size(),
            &self.items,
            &self.chars,
            around.item,
            around.direct,
        ) {
            if let Some(subtree) = self.items[container].subtree.as_mut() {
                subtree.out_of_flow.push(node.clone());
            }
            return true;
        }
        if !self.items[container].atomic {
            push_float_inside_inline_unknown(&mut self.items[container].unresolved);
        }
        false
    }

    /// Collects an element that has an inline box, with its contents.
    fn collect_box(&mut self, boxed: &InlineElement<'_>, around: Surroundings<'_>) {
        // Every inline box keeps its own box: its background, borders and
        // edges are drawn even when another inline box holds it. Contents of
        // an atomic box are laid out separately.
        let creates_item =
            around.item.is_none_or(|item| !self.items[item].atomic) || boxed.atomic();
        let item = if creates_item {
            let surroundings = ItemSurroundings {
                nodes: around,
                item: around.item.map(|index| &self.items[index]),
            };
            let item = boxed.item(surroundings, self.measurer);
            self.items.push(item);
            Some(self.items.len() - 1)
        } else {
            around.item
        };
        let content_start = self.chars.len();
        let edges = item
            .filter(|item| creates_item && !self.items[*item].atomic)
            .map(|item| InlineItemEdges::of(&self.items[item], item, around.item, &boxed.style));
        if let Some(edges) = &edges {
            edges.open(&mut self.chars);
        }
        let inside = Surroundings {
            inherited: &boxed.style,
            env: boxed.env,
            item,
            direct: creates_item,
        };
        if boxed.style.ruby == Some(ruby::Role::Ruby) {
            self.collect_ruby(boxed.element, inside);
        } else {
            self.collect(boxed.element.visual_children(), inside);
        }
        if let Some(edges) = &edges
            && static_position::is_empty(&self.chars[content_start..])
        {
            let Surroundings { inherited, env, .. } = around;
            let measurer = &mut *self.measurer;
            let strut = || {
                let share = text_rules::TextRules::of(inherited, env).leading_share;
                let relative = inline_align::relative_line_height(inherited);
                let style = text_style(inherited, env);
                inline_align::Leading::of(&style, relative, share, measurer).strut(1.0)
            };
            let index = edges.item;
            self.chars.extend(static_position::hold_strut(
                &self.items[index],
                index,
                strut,
            ));
        }
        if let Some(edges) = &edges {
            edges.close(&mut self.chars);
        }
        if creates_item && let Some(item) = item.filter(|item| self.items[*item].atomic) {
            self.stand_for_empty_atomic(item, content_start);
        }
    }

    fn collect_ruby(&mut self, element: &sm::Element, inside: Surroundings<'_>) {
        let Surroundings {
            inherited: style,
            env,
            item,
            ..
        } = inside;
        let text = text_style(style, env);
        let rules = text_rules::TextRules::of(style, env);
        for (base, annotation) in ruby::pairs(element.visual_children(), style, env) {
            // White space after the last annotation shows nothing.
            if annotation.is_none() && base.iter().all(|node| whitespace_only_text(node)) {
                continue;
            }
            let start = self.chars.len();
            for node in base {
                self.collect(std::slice::from_ref(node), inside);
            }
            if let Some(annotation) = annotation {
                let middle = self.chars.len();
                self.collect(std::slice::from_ref(annotation), inside);
                ruby::trim(&mut self.chars, middle);
                ruby::enclose(&mut self.chars, (start, middle), item, &text, rules);
            }
        }
    }

    /// An atomic box without contents of its own still has a place on the line.
    fn stand_for_empty_atomic(&mut self, item: usize, content_start: usize) {
        let has_contents = self.chars[content_start..].iter().any(|part| {
            part.item
                .is_some_and(|nested| atomic_root(&self.items, nested) == item)
        });
        if !has_contents {
            let style = self.items[item].style.clone();
            self.chars
                .push(InlineChar::mark('\u{fffc}', Some(item), style));
        }
    }
}
