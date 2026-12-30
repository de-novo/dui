//! The order in which one stacking context paints its boxes (CSS 2.2 Appendix E).
//!
//! A box tree is painted in layers, not box by box: the backgrounds of blocks come before
//! any inline content, floats lie between them, and positioned boxes come last in `zIndex`
//! order. A box that is painted later than its parent still shows only inside the clips
//! that apply to it, so every step carries its own chain of clips.
//!
//! Boxes in the top layer ([`crate::top_layer`]) leave the context they sit in. They are
//! painted after the whole document, or at the end of the box that holds them, each as a
//! stacking context of its own, outside the clips, opacity and effects of the ancestors in it.
//!
//! This module only orders the steps; [`crate::shared`] paints them.
use crate::RValue;
use crate::top_layer::{TopLayer, holds_painted};
use dui_layout::BoxNode;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

type Values = BTreeMap<String, RValue>;

/// A box to paint and its opacity, which includes that of its ancestors.
#[derive(Clone, Copy)]
pub(crate) struct Painted<'a> {
    pub node: &'a BoxNode,
    pub opacity: f32,
}

/// A box that limits or colours what its descendants paint.
pub(crate) struct Link<'a> {
    pub outer: Chain<'a>,
    pub of: Painted<'a>,
}

/// The boxes around a step, innermost first.
pub(crate) type Chain<'a> = Option<Rc<Link<'a>>>;

/// The clips that reach a box, by the containing block its position gives it: an
/// absolutely positioned box is not clipped by an ancestor below its containing block.
#[derive(Clone, Default)]
struct Clips<'a> {
    flow: Chain<'a>,
    absolute: Chain<'a>,
    fixed: Chain<'a>,
}

/// One step of painting.
pub(crate) enum Step<'a> {
    /// Shadow, background and borders.
    Decoration(Painted<'a>, Chain<'a>),
    /// The borders that the cells of a table share, over the backgrounds of the cells.
    TableLines(Painted<'a>, Chain<'a>),
    /// The image, inline boxes and text of a box. The image is under the first chain. The
    /// rest is under the second, which also holds the clip of the box itself.
    Content(Painted<'a>, Chain<'a>, Chain<'a>),
    /// A non-atomic inline box that is painted later than the text around it, and the block
    /// container that holds its text.
    Raised(Painted<'a>, &'a BoxNode, Chain<'a>),
    Outline(Painted<'a>, Chain<'a>),
    /// The fill layers painted over a box and its descendants (`foregroundLayers`), under
    /// the clips of the box itself.
    Foreground(Painted<'a>, Chain<'a>),
    /// Steps under the effects of one box, such as a filter, all inside the clips.
    Group(Painted<'a>, Chain<'a>, Vec<Step<'a>>),
}

/// What an effect of a box means for its descendants.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Effect {
    /// The box and its descendants are painted as one group.
    pub group: bool,
    /// The box is the containing block of every descendant, also of fixed ones.
    pub holds_fixed: bool,
}

/// What the order depends on besides the box tree.
pub(crate) trait Styles {
    /// The computed style of an element, `None` for boxes without one of their own.
    fn style(&self, node: &BoxNode) -> Option<&Values>;
    /// The opacity including ancestors, `None` where the box has none of its own.
    fn opacity(&self, node: &BoxNode) -> Option<f32>;
    /// Whether the box clips its descendants or lends them its background.
    fn affects_descendants(&self, node: &BoxNode) -> bool;
    /// Whether the box paints its descendants itself, or hides them.
    fn is_leaf(&self, node: &BoxNode) -> bool;
    fn effect(&self, node: &BoxNode) -> Effect;
    /// Whether the box has a drawing of its own over its content.
    fn draws_over(&self, _: &BoxNode) -> bool {
        false
    }
}

fn keyword<'v>(values: &'v Values, name: &str) -> Option<&'v str> {
    match values.get(name) {
        Some(RValue::Keyword(keyword)) => Some(keyword),
        _ => None,
    }
}

/// Where a box goes in its stacking context.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Placement {
    /// Painted in the positioned layer.
    layered: bool,
    /// A stacking context of its own. Without it, the positioned descendants of a layered
    /// box still belong to the context around it.
    context: bool,
    z: i64,
    absolute: bool,
    fixed: bool,
    /// The containing block of absolutely positioned descendants.
    holds_absolute: bool,
    /// The containing block of fixed descendants too.
    holds_fixed: bool,
    float: bool,
    /// Painted as one unit within the inline layer.
    atomic: bool,
    /// Painted as a group because of an effect.
    group: bool,
    /// Painted in the top layer, after the document.
    top_layer: Option<TopLayer>,
}

/// Whether the box lays out its children as flex or grid items.
pub(crate) fn lays_out_items(values: Option<&Values>) -> bool {
    values
        .and_then(|values| keyword(values, "display"))
        .is_some_and(|display| matches!(display, "flex" | "inline-flex" | "grid" | "inline-grid"))
}

/// Whether layout or paint containment, which also makes the box a containing block of
/// fixed descendants, applies (CSS Containment 2 §3.2, §3.3, §4).
fn contains(values: &Values) -> bool {
    keyword(values, "containment").is_some_and(|kinds| {
        kinds
            .split(' ')
            .any(|kind| matches!(kind, "layout" | "paint" | "strict" | "content"))
    }) || matches!(
        keyword(values, "contentVisibility"),
        Some("auto" | "hidden")
    )
}

/// Whether a box with `values` and `effect` is a stacking context (CSS 2.2 §9.9.1, CSS
/// Positioned Layout 3 §4, CSS Color 4 §3.2, Compositing and Blending 1 §3.4). `item` says
/// that its parent lays out flex or grid items, on which `zIndex` acts without a position.
pub(crate) fn stacking_context(values: &Values, item: bool, effect: Effect) -> bool {
    let position = keyword(values, "position").unwrap_or("static");
    let positioned = positioned(values);
    let z = matches!(values.get("zIndex"), Some(RValue::Number(_))) && (positioned || item);
    let translucent = matches!(values.get("opacity"), Some(RValue::Number(o)) if *o < 1.0);
    let blended = keyword(values, "blendMode").is_some_and(|mode| mode != "normal");
    let isolated = keyword(values, "isolation") == Some("isolate");
    z || matches!(position, "fixed" | "sticky")
        || translucent
        || blended
        || isolated
        || contains(values)
        || anticipated(values, positioned, item)
        || TopLayer::of(values).is_some()
        || holds_painted(values)
        || effect.group
        || effect.holds_fixed
}

/// CSS Will Change 1 §2.1: an entry whose non-initial value makes a stacking context makes
/// one now. Chrome 159 also makes one for `position`, and for `z-index` on a positioned box
/// or a flex or grid item.
fn anticipated(values: &Values, positioned: bool, item: bool) -> bool {
    keyword(values, "willChange").is_some_and(|entries| {
        entries.split(' ').any(|entry| match entry {
            "auto" => false,
            "z-index" => positioned || item,
            _ => true,
        })
    })
}

/// The `zIndex` that applies. It acts on positioned boxes and on flex and grid items (CSS
/// Flexbox 1 §5.4, CSS Grid 1 §9). `auto` is not a number.
fn z_index(values: &Values, item: bool) -> Option<i64> {
    match values.get("zIndex") {
        Some(RValue::Number(z))
            if positioned(values) || item || TopLayer::of(values) == Some(TopLayer::Painted) =>
        {
            Some(*z as i64)
        }
        _ => None,
    }
}

fn positioned(values: &Values) -> bool {
    matches!(
        keyword(values, "position"),
        Some("relative" | "absolute" | "fixed" | "sticky")
    )
}

/// How far in front a box of the positioned layer lies in the stacking context around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Raised {
    /// By this first, then by the order of the tree. Boxes in the top layer are in front of
    /// every `zIndex`.
    pub level: (Option<TopLayer>, i64),
    /// The box is a stacking context: what is inside it stays between its own neighbours.
    pub context: bool,
}

/// Where the positioned layer has a box, `None` for one that is painted in the flow. `item`
/// and `effect` are those of [`stacking_context`].
pub(crate) fn raised(values: &Values, item: bool, effect: Effect) -> Option<Raised> {
    let context = stacking_context(values, item, effect);
    (context || positioned(values)).then(|| Raised {
        level: (TopLayer::of(values), z_index(values, item).unwrap_or(0)),
        context,
    })
}

fn placement<S: Styles>(styles: &S, node: &BoxNode, item: bool, leaf: bool) -> Placement {
    let effect = styles.effect(node);
    let Some(values) = styles.style(node) else {
        // An anonymous box: only what layout gives it, such as the place of a copy.
        return Placement {
            layered: effect.group,
            context: effect.group,
            group: effect.group,
            atomic: item,
            ..Placement::default()
        };
    };
    let position = keyword(values, "position").unwrap_or("static");
    let top_layer = TopLayer::of(values);
    let z = z_index(values, item);
    // Layout and paint use one answer for the boxes that hold positioned descendants
    // (`dui_layout::containing_block`).
    let holds = node.contains_positioned;
    let context = stacking_context(values, item, effect) || holds.fixed;
    let holds_fixed = holds.fixed;
    let display = keyword(values, "display").unwrap_or_default();
    Placement {
        layered: positioned(values) || context,
        // Finish a foreground border at the box's own place in the flow. The border
        // encloses its subtree but does not raise the box above later siblings.
        context: context || keyword(values, "foregroundLayers") == Some("border"),
        z: z.unwrap_or(0),
        absolute: position == "absolute",
        fixed: position == "fixed",
        holds_absolute: holds.absolute || holds_fixed,
        holds_fixed,
        float: !item && matches!(keyword(values, "float"), Some(side) if side != "none"),
        atomic: item
            || matches!(
                display,
                "inline-block" | "inline-flex" | "inline-grid" | "inline-table"
            )
            // A replaced element or a control. Other inline boxes have line fragments, or
            // are only a wrapper.
            || display == "inline"
                && node.inline_fragments.is_empty()
                && (node.children.is_empty() || leaf),
        group: effect.group,
        top_layer,
    }
}

/// What the order asks of a box more than once.
#[derive(Clone, Copy)]
struct Look {
    leaf: bool,
    /// The children are flex or grid items.
    items: bool,
    /// The box clips its descendants or lends them its background.
    clips: bool,
    /// The box has fill layers or commands of a drawing painted over its content.
    foreground: bool,
    holds_painted: bool,
    top_layer: Option<TopLayer>,
    opacity: Option<f32>,
}

/// The boxes of a tree while they are put in order. Each is asked for its style once: the
/// order visits a box several times, and a style is found by the long name of its element.
struct Boxes<'s, S> {
    styles: &'s S,
    looks: RefCell<HashMap<*const BoxNode, Look>>,
    /// By box and whether it is laid out as a flex or grid item.
    placements: RefCell<HashMap<(*const BoxNode, bool), Placement>>,
}

impl<'s, S: Styles> Boxes<'s, S> {
    fn new(styles: &'s S) -> Self {
        Self {
            styles,
            looks: RefCell::default(),
            placements: RefCell::default(),
        }
    }

    fn look(&self, node: &BoxNode) -> Look {
        let key = std::ptr::from_ref(node);
        if let Some(known) = self.looks.borrow().get(&key) {
            return *known;
        }
        let values = self.styles.style(node);
        let layers = values.and_then(|values| values.get("foregroundLayers"));
        let look = Look {
            leaf: self.styles.is_leaf(node),
            items: lays_out_items(values),
            clips: self.styles.affects_descendants(node),
            foreground: matches!(layers, Some(RValue::FillLayers(_)))
                || matches!(layers, Some(RValue::Keyword(name)) if name == "border")
                || self.styles.draws_over(node),
            holds_painted: values.is_some_and(holds_painted),
            top_layer: values.and_then(TopLayer::of),
            opacity: self.styles.opacity(node),
        };
        self.looks.borrow_mut().insert(key, look);
        look
    }

    /// The children that a box does not paint itself.
    fn children<'a>(&self, node: &'a BoxNode) -> &'a [BoxNode] {
        if self.look(node).leaf {
            &[]
        } else {
            &node.children
        }
    }

    fn placement(&self, node: &BoxNode, item: bool) -> Placement {
        let key = (std::ptr::from_ref(node), item);
        if let Some(known) = self.placements.borrow().get(&key) {
            return *known;
        }
        let place = placement(self.styles, node, item, self.look(node).leaf);
        self.placements.borrow_mut().insert(key, place);
        place
    }
}

impl<'a> Clips<'a> {
    fn of(&self, place: Placement) -> Chain<'a> {
        if place.fixed {
            self.fixed.clone()
        } else if place.absolute {
            self.absolute.clone()
        } else {
            self.flow.clone()
        }
    }

    /// The clips for the children of a box, which itself is painted under `own`.
    fn inside<S: Styles>(
        &self,
        boxes: &Boxes<'_, S>,
        of: Painted<'a>,
        place: Placement,
        own: Chain<'a>,
    ) -> Self {
        let flow = if boxes.look(of.node).clips {
            Some(Rc::new(Link { outer: own, of }))
        } else {
            own
        };
        Self {
            absolute: if place.holds_absolute {
                flow.clone()
            } else {
                self.absolute.clone()
            },
            fixed: if place.holds_fixed {
                flow.clone()
            } else {
                self.fixed.clone()
            },
            flow,
        }
    }
}

/// A box with its place and the clips around it.
#[derive(Clone)]
struct Entry<'a> {
    of: Painted<'a>,
    /// The block container that holds the text of an inline box.
    container: &'a BoxNode,
    place: Placement,
    clips: Clips<'a>,
    /// The entry paints the foreground of its box, not the box.
    foreground: bool,
}

/// The foreground of the box of `entry`, layered like a positioned box without a z-index
/// that follows the box's descendants in tree order: in the box's own stacking context if it
/// has one.
fn foreground<'a>(entry: &Entry<'a>) -> Entry<'a> {
    Entry {
        place: Placement {
            layered: true,
            context: false,
            z: 0,
            ..entry.place
        },
        foreground: true,
        ..entry.clone()
    }
}

fn entries<'a, S: Styles>(
    boxes: &Boxes<'_, S>,
    parent: Painted<'a>,
    container: &'a BoxNode,
    inside: &Clips<'a>,
) -> Vec<Entry<'a>> {
    let items = boxes.look(parent.node).items;
    boxes
        .children(parent.node)
        .iter()
        .map(|node| Entry {
            of: Painted {
                node,
                opacity: crate::shared::copy_opacity(
                    node,
                    boxes.look(node).opacity,
                    parent.opacity,
                ),
            },
            container: if node.inline_fragments.is_empty() {
                node
            } else {
                container
            },
            place: boxes.placement(node, items),
            clips: inside.clone(),
            foreground: false,
        })
        .collect()
}

/// The layered boxes of the context around a box, in tree order.
fn layered<'a, S: Styles>(
    boxes: &Boxes<'_, S>,
    parent: Painted<'a>,
    container: &'a BoxNode,
    inside: &Clips<'a>,
    out: &mut Vec<Entry<'a>>,
) {
    for entry in entries(boxes, parent, container, inside) {
        let place = entry.place;
        if place.top_layer.is_some() {
            continue;
        }
        if place.layered {
            out.push(entry.clone());
        }
        if !place.context {
            let clips = inside.inside(boxes, entry.of, place, inside.of(place));
            layered(boxes, entry.of, entry.container, &clips, out);
            if boxes.look(entry.of.node).foreground {
                out.push(foreground(&entry));
            }
        }
    }
}

/// The in-flow, non-positioned descendants of one pseudo stacking context, by layer.
#[derive(Default)]
struct Flow<'a> {
    blocks: Vec<Step<'a>>,
    floats: Vec<Entry<'a>>,
    inlines: Vec<Entry<'a>>,
}

fn has_table_lines(node: &BoxNode) -> bool {
    node.collapsed_borders
        .as_ref()
        .is_some_and(|lines| !lines.is_empty())
}

fn flow<'a, S: Styles>(
    boxes: &Boxes<'_, S>,
    parent: Painted<'a>,
    container: &'a BoxNode,
    inside: &Clips<'a>,
    out: &mut Flow<'a>,
) {
    for entry in entries(boxes, parent, container, inside) {
        let place = entry.place;
        if place.layered {
            continue;
        }
        if place.float {
            out.floats.push(entry);
        } else if place.atomic {
            out.inlines.push(entry);
        } else if place.context {
            order_context(boxes, &entry, &mut out.blocks);
        } else {
            let Entry { of, container, .. } = entry;
            out.blocks.push(Step::Decoration(of, inside.flow.clone()));
            out.inlines.push(entry);
            let clips = inside.inside(boxes, of, place, inside.flow.clone());
            flow(boxes, of, container, &clips, out);
            if has_table_lines(of.node) {
                out.blocks.push(Step::TableLines(of, inside.flow.clone()));
            }
        }
    }
}

/// Orders a box and the flow inside it. `negative` are the layered boxes that lie between
/// its background and its content.
fn order_flow<'a, S: Styles>(
    boxes: &Boxes<'_, S>,
    entry: &Entry<'a>,
    negative: &[Entry<'a>],
    out: &mut Vec<Step<'a>>,
) {
    let Entry {
        of,
        container,
        place,
        clips,
        ..
    } = entry;
    let own = clips.of(*place);
    let inside = clips.inside(boxes, *of, *place, own.clone());
    out.push(Step::Decoration(*of, own.clone()));
    for entry in negative {
        order_entry(boxes, entry, out);
    }
    let mut steps = Flow::default();
    flow(boxes, *of, container, &inside, &mut steps);
    out.append(&mut steps.blocks);
    if has_table_lines(of.node) {
        out.push(Step::TableLines(*of, own.clone()));
    }
    for step in &steps.floats {
        order_entry(boxes, step, out);
    }
    out.push(if of.node.inline_fragments.is_empty() {
        Step::Content(*of, own.clone(), inside.flow)
    } else {
        Step::Raised(*of, container, inside.flow)
    });
    for step in &steps.inlines {
        if step.place.atomic {
            order_entry(boxes, step, out);
        } else {
            let own = step.clips.flow.clone();
            let inside = step.clips.inside(boxes, step.of, step.place, own.clone());
            out.push(Step::Content(step.of, own, inside.flow));
        }
    }
    for step in &steps.inlines {
        if !step.place.atomic {
            out.push(Step::Outline(step.of, step.clips.flow.clone()));
        }
    }
    out.push(Step::Outline(*of, own));
}

fn order_entry<'a, S: Styles>(boxes: &Boxes<'_, S>, entry: &Entry<'a>, out: &mut Vec<Step<'a>>) {
    if entry.foreground {
        out.push(Step::Foreground(entry.of, entry.clips.of(entry.place)));
    } else if entry.place.context {
        order_context(boxes, entry, out);
    } else {
        order_flow(boxes, entry, &[], out);
    }
}

fn order_context<'a, S: Styles>(boxes: &Boxes<'_, S>, entry: &Entry<'a>, out: &mut Vec<Step<'a>>) {
    let place = entry.place;
    if place.holds_fixed || place.group {
        // Nothing escapes a box that contains fixed descendants, so its clips wrap the group.
        let mut within = entry.clone();
        let mut around = None;
        if place.holds_fixed {
            around = entry.clips.of(place);
            within.clips = Clips::default();
        }
        let mut steps = Vec::new();
        order_layers(boxes, &within, &mut steps);
        out.push(Step::Group(entry.of, around, steps));
    } else {
        order_layers(boxes, entry, out);
    }
}

fn order_layers<'a, S: Styles>(boxes: &Boxes<'_, S>, entry: &Entry<'a>, out: &mut Vec<Step<'a>>) {
    let Entry {
        of,
        container,
        place,
        clips,
        ..
    } = entry;
    let inside = clips.inside(boxes, *of, *place, clips.of(*place));
    let mut entries = Vec::new();
    layered(boxes, *of, container, &inside, &mut entries);
    if boxes.look(of.node).foreground {
        entries.push(foreground(entry));
    }
    entries.sort_by_key(|entry| entry.place.z);
    let split = entries.partition_point(|entry| entry.place.z < 0);
    let (negative, rest) = entries.split_at(split);
    order_flow(boxes, entry, negative, out);
    for entry in rest {
        order_entry(boxes, entry, out);
    }
    if boxes.look(of.node).holds_painted {
        for entry in painted_above(boxes, of.node, &inside) {
            order_context(boxes, &entry, out);
        }
    }
}

/// The steps that paint a whole tree. The root is always a stacking context.
pub(crate) fn order<'a, S: Styles>(styles: &S, root: &'a BoxNode) -> Vec<Step<'a>> {
    let boxes = &Boxes::new(styles);
    let mut out = Vec::new();
    let entry = Entry {
        of: Painted {
            node: root,
            opacity: boxes.look(root).opacity.unwrap_or(1.0),
        },
        container: root,
        place: boxes.placement(root, false),
        clips: Clips::default(),
        foreground: false,
    };
    order_context(boxes, &entry, &mut out);
    for entry in top_layer(boxes, root) {
        order_context(boxes, &entry, &mut out);
    }
    out
}

/// The boxes of a tree in the top layer, with nothing of their ancestors around them: first
/// those that are only painted there, by `zIndex`, then those that opened there, each with its
/// own ones above it. A root that holds the painted ones has them already.
fn top_layer<'a, S: Styles>(boxes: &Boxes<'_, S>, root: &'a BoxNode) -> Vec<Entry<'a>> {
    let mut out = if boxes.look(root).holds_painted {
        Vec::new()
    } else {
        painted_above(boxes, root, &Clips::default())
    };
    opened_under(boxes, root, &mut out);
    out
}

/// The boxes that are painted above the content of `node`, by `zIndex`, inside `clips`.
fn painted_above<'a, S: Styles>(
    boxes: &Boxes<'_, S>,
    node: &'a BoxNode,
    clips: &Clips<'a>,
) -> Vec<Entry<'a>> {
    let mut out = Vec::new();
    painted_under(boxes, node, clips, &mut out);
    out.sort_by_key(|entry| entry.place.z);
    out
}

fn painted_under<'a, S: Styles>(
    boxes: &Boxes<'_, S>,
    node: &'a BoxNode,
    clips: &Clips<'a>,
    out: &mut Vec<Entry<'a>>,
) {
    for child in boxes.children(node) {
        let look = boxes.look(child);
        if look.top_layer == Some(TopLayer::Painted) {
            out.push(lifted(boxes, child, clips));
        }
        if look.top_layer != Some(TopLayer::Opened) && !look.holds_painted {
            painted_under(boxes, child, clips, out);
        }
    }
}

fn opened_under<'a, S: Styles>(boxes: &Boxes<'_, S>, node: &'a BoxNode, out: &mut Vec<Entry<'a>>) {
    for child in boxes.children(node) {
        if boxes.look(child).top_layer == Some(TopLayer::Opened) {
            out.push(lifted(boxes, child, &Clips::default()));
            out.extend(top_layer(boxes, child));
        } else {
            opened_under(boxes, child, out);
        }
    }
}

/// A box as it is painted in the top layer.
fn lifted<'a, S: Styles>(boxes: &Boxes<'_, S>, node: &'a BoxNode, clips: &Clips<'a>) -> Entry<'a> {
    Entry {
        // Only the box's own opacity: the groups of its ancestors do not hold it, and the
        // shared styles leave them out of a top-layer box's opacity.
        of: Painted {
            node,
            opacity: boxes.look(node).opacity.unwrap_or(1.0),
        },
        container: node,
        place: boxes.placement(node, false),
        clips: clips.clone(),
        foreground: false,
    }
}

/// The steps inside the group of a box, whose effects and transform the caller applies.
pub(crate) fn order_inside<'a, S: Styles>(styles: &S, of: Painted<'a>) -> Vec<Step<'a>> {
    let boxes = &Boxes::new(styles);
    let mut out = Vec::new();
    let entry = Entry {
        of,
        container: of.node,
        place: boxes.placement(of.node, false),
        clips: Clips::default(),
        foreground: false,
    };
    order_layers(boxes, &entry, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    struct Given(BTreeMap<String, Values>);

    impl Styles for &Given {
        fn style(&self, node: &BoxNode) -> Option<&Values> {
            self.0.get(&node.id)
        }
        fn opacity(&self, _: &BoxNode) -> Option<f32> {
            None
        }
        fn affects_descendants(&self, node: &BoxNode) -> bool {
            self.style(node)
                .is_some_and(|values| keyword(values, "overflow") == Some("hidden"))
        }
        fn is_leaf(&self, _: &BoxNode) -> bool {
            false
        }
        fn effect(&self, node: &BoxNode) -> Effect {
            let on = self
                .style(node)
                .map_or(node.transform.is_some(), |v| v.contains_key("filter"));
            Effect {
                group: on,
                holds_fixed: on,
            }
        }
    }

    fn chain(clips: &Chain) -> String {
        let mut names = Vec::new();
        let mut next = clips.as_ref();
        while let Some(link) = next {
            names.push(link.of.node.id.clone());
            next = link.outer.as_ref();
        }
        if names.is_empty() {
            String::new()
        } else {
            format!("[{}]", names.join(" "))
        }
    }

    /// The steps as text: `name` for a box, `name:text` for its content, and the clips that
    /// apply in brackets.
    fn describe(given: &Given, steps: &[Step], out: &mut Vec<String>) {
        for step in steps {
            match step {
                Step::Decoration(of, clips) => {
                    out.push(format!("{}{}", of.node.id, chain(clips)));
                }
                Step::TableLines(of, clips) => {
                    out.push(format!("{}:lines{}", of.node.id, chain(clips)));
                }
                Step::Content(of, _, inside) => {
                    if !of.node.text_lines.is_empty() {
                        out.push(format!("{}:text{}", of.node.id, chain(inside)));
                    }
                }
                Step::Raised(of, container, clips) => out.push(format!(
                    "{}:raised in {}{}",
                    of.node.id,
                    container.id,
                    chain(clips)
                )),
                Step::Outline(of, _) => {
                    if (given.0.get(&of.node.id)).is_some_and(|v| v.contains_key("outlineStyle")) {
                        out.push(format!("{}:outline", of.node.id));
                    }
                }
                Step::Foreground(of, clips) => {
                    out.push(format!("{}:foreground{}", of.node.id, chain(clips)));
                }
                Step::Group(of, clips, steps) => {
                    out.push(format!("({}{}", of.node.id, chain(clips)));
                    describe(given, steps, out);
                    out.push(")".to_owned());
                }
            }
        }
    }

    /// `[id, style, children]`; an id ending in `!` has a line of text, one starting with `~`
    /// is an inline box with its text in its block container.
    fn build(node: &Value, styles: &mut BTreeMap<String, Values>) -> BoxNode {
        let name = node[0].as_str().unwrap();
        let id = name.trim_end_matches('!').trim_start_matches('~');
        let values: Values = node[1]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, value)| {
                let value = match value {
                    Value::Number(number) => RValue::Number(number.as_f64().unwrap()),
                    Value::String(s) if name == "foregroundLayers" && s == "layers" => {
                        RValue::FillLayers(json!({"layers": []}))
                    }
                    other => RValue::Keyword(other.as_str().unwrap().to_owned()),
                };
                (name.clone(), value)
            })
            .collect();
        // Layout answers which boxes hold positioned descendants; these cases need only
        // `position`, `filter`, `containment` and `willChange`.
        let contains_fixed = values.contains_key("filter")
            || keyword(&values, "containment").is_some_and(|kinds| kinds != "none")
            || keyword(&values, "willChange") == Some("transform");
        let contains_absolute = contains_fixed
            || keyword(&values, "position").is_some_and(|position| position != "static");
        styles.insert(id.to_owned(), values);
        let mut out: BoxNode = serde_json::from_value(json!({
            "id": id, "kind": "element", "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0,
            "children": []
        }))
        .unwrap();
        out.contains_positioned = dui_layout::containing_block::PositionedContainer {
            absolute: contains_absolute,
            fixed: contains_fixed,
        };
        if name.ends_with('!') {
            out.text_lines = vec![dui_layout::TextLineFragment {
                line: 0,
                text: "t".into(),
                node_id: None,
                list_marker: false,
                right_to_left: false,
                marker_symbol: None,
                turn: None,
                squeeze: None,
                glyphs: Vec::new(),
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
                baseline: 1.0,
                style: Default::default(),
            }];
        }
        if name.starts_with('~') {
            out.inline_fragments = vec![dui_layout::InlineBoxFragment {
                line: 0,
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
                cut_left: false,
                cut_right: false,
                cut_top: false,
                cut_bottom: false,
                line_above: 0.0,
                line_below: 0.0,
                hang: 0.0,
            }];
        }
        if out.id == "table" {
            out.collapsed_borders = Some(vec![dui_layout::CollapsedBorder {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
                node_id: "cell".into(),
                side: dui_layout::BorderSide::Top,
            }]);
        }
        out.children = node[2]
            .as_array()
            .unwrap()
            .iter()
            .map(|child| build(child, styles))
            .collect();
        out
    }

    fn order(tree: Value) -> String {
        let mut given = Given(BTreeMap::new());
        let root = build(&tree, &mut given.0);
        let mut out = Vec::new();
        describe(&given, &super::order(&&given, &root), &mut out);
        out.join(" ")
    }

    #[test]
    fn a_box_of_layout_alone_keeps_the_place_that_layout_gave_it() {
        // The copied lines of a `repeatedCopies` box: no style, only a transform.
        let mut given = Given(BTreeMap::new());
        let mut root = build(&json!(["root!", {}, [["copy!", {}, []]]]), &mut given.0);
        given.0.remove("copy");
        let local = dui_layout::transform::IDENTITY;
        root.children[0].transform = Some(Box::new(dui_layout::BoxTransform {
            local,
            shares_depth: false,
            back_face_hidden: false,
            page: dui_layout::transform::plane(&local),
            page_depth: local,
            depth_order: Vec::new(),
            depth_clips: Vec::new(),
        }));
        let mut out = Vec::new();
        describe(&given, &super::order(&&given, &root), &mut out);
        assert_eq!(out.join(" "), "root root:text (copy copy copy:text )");
    }

    #[test]
    fn top_layer_boxes_paint_after_the_document_outside_their_ancestors() {
        // Chrome 159: an open popover inside a transformed parent that clips stays whole
        // above a `z-index: 999` sibling of that parent.
        let tree = |top_layer: &str| {
            json!(["root", {}, [
                ["clip", {"overflow": "hidden", "willChange": "transform", "position": "relative",
                    "zIndex": 1}, [
                    ["pop", {"position": "fixed", "topLayer": top_layer}, [
                        ["inner", {"position": "absolute"}, []]
                    ]],
                    ["kept", {"position": "absolute"}, []]
                ]],
                ["high", {"position": "relative", "zIndex": 999}, []]
            ]])
        };
        assert_eq!(
            order(tree("auto")),
            "root (clip clip kept[clip] ) high pop inner"
        );
        assert_eq!(
            order(tree("none")),
            "root (clip clip pop[clip] inner[clip] kept[clip] ) high"
        );
    }

    #[test]
    fn boxes_painted_in_the_top_layer_lie_by_their_z_index_under_opened_ones() {
        // Compose 1.13: elements in the overlay of a shared transition, inside a
        // parent that clips, with `zIndexInOverlay` 1 and none.
        assert_eq!(
            order(json!(["root", {}, [
                ["clip", {"overflow": "hidden", "position": "relative"}, [
                    ["over", {"topLayer": "painted", "zIndex": 1}, []],
                    ["under", {"topLayer": "painted"}, []],
                    ["dialog", {"position": "fixed", "topLayer": "auto"}, [
                        ["in", {"topLayer": "painted"}, []]
                    ]]
                ]],
                ["high", {"position": "relative", "zIndex": 999}, []]
            ]])),
            "root clip high under over dialog in"
        );
    }

    #[test]
    fn a_box_paints_its_own_top_layer_at_its_end_under_what_follows_it() {
        // Compose 1.13 (`sharedNesting`): the overlay of a shared transition layout lies over
        // the content of the layout, in its clip and its group, under the boxes after it.
        let tree = |more: Value| {
            let mut style = json!({"topLayerScope": "painted", "position": "relative"});
            style
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            json!(["root", {}, [
                ["layout", style, [
                    ["part", {"overflow": "hidden"}, [
                        ["red", {"topLayer": "painted", "zIndex": 1}, []],
                        ["low", {"topLayer": "painted"}, []],
                        ["dialog", {"topLayer": "auto", "position": "fixed"}, []]
                    ]],
                    ["blue", {"position": "relative", "zIndex": 9}, []]
                ]],
                ["green", {"position": "relative"}, []],
                ["other", {"topLayer": "painted"}, []]
            ]])
        };
        assert_eq!(
            order(tree(json!({}))),
            "root layout part blue low red green other dialog"
        );
        assert_eq!(
            order(tree(json!({"overflow": "hidden"}))),
            "root layout part[layout] blue[layout] low[layout] red[layout] green other dialog"
        );
        assert_eq!(
            order(tree(json!({"filter": "blur"}))),
            "root (layout layout part blue low red ) green other dialog"
        );
    }

    #[test]
    fn block_backgrounds_come_before_any_text_and_floats_lie_between() {
        assert_eq!(
            order(json!(["root", {}, [
                ["a!", {}, []],
                ["f!", {"float": "left"}, []],
                ["b!", {"outlineStyle": "solid"}, [["i!", {"display": "inline-block"}, []]]]
            ]])),
            "root a b f f:text a:text b:text i i:text b:outline"
        );
    }

    #[test]
    fn shared_table_borders_are_over_the_backgrounds_of_all_cells() {
        let cells = json!([["a!", {}, []], ["b!", {}, []]]);
        assert_eq!(
            order(json!([
                "root",
                {},
                [["table", {}, cells], ["after", {}, []]]
            ])),
            "root table a b table:lines after a:text b:text"
        );
        assert_eq!(
            order(json!(["root", {}, [["table", {"float": "left"}, cells]]])),
            "root table a b table:lines a:text b:text"
        );
    }

    #[test]
    fn positioned_boxes_come_last_and_z_index_orders_one_context() {
        assert_eq!(
            order(json!(["root!", {}, [
                ["up", {"position": "absolute", "zIndex": 2}, []],
                ["auto", {"position": "relative"}, [
                    ["deep", {"position": "absolute", "zIndex": 1}, []],
                    ["under", {"position": "absolute", "zIndex": -1}, []]
                ]],
                ["still!", {"zIndex": 9}, []]
            ]])),
            "root under still root:text still:text auto deep up"
        );
    }

    #[test]
    fn a_foreground_border_follows_the_contents() {
        assert_eq!(
            order(json!(["root", {}, [
                ["frame", {"foregroundLayers":"border"}, [["child", {}, []]]],
                ["plain", {"foregroundLayers":"none"}, []]
            ]])),
            "root frame child frame:foreground plain"
        );
    }

    #[test]
    fn a_flex_item_finishes_its_border_before_the_next_item() {
        assert_eq!(
            order(json!(["root", {"display":"flex"}, [
                ["frame", {"foregroundLayers":"border"}, [
                    ["pin", {"position":"absolute"}, []],
                    ["child!", {}, []]
                ]],
                ["later", {}, []]
            ]])),
            "root frame child child:text pin frame:foreground later"
        );
    }

    #[test]
    fn a_foreground_border_stays_inside_its_isolated_layer() {
        assert_eq!(
            order(json!(["root", {}, [
                ["frame", {"isolation":"isolate", "foregroundLayers":"border"}, [
                    ["pin", {"position":"absolute"}, []]
                ]],
                ["later", {"position":"relative"}, []],
                ["flow", {"borderStyle":"solid"}, []]
            ]])),
            "root flow frame pin frame:foreground later"
        );
    }

    #[test]
    fn a_foreground_follows_its_box_and_descendants_at_the_positioned_layer() {
        // As an absolutely positioned last child of the box: over the text of the box and
        // its later in-flow siblings, after the positioned boxes inside it, under a later
        // positioned box and in a stacking context of its own box under positive z-indices.
        assert_eq!(
            order(json!(["root", {}, [
                ["over", {"foregroundLayers": "layers"}, [
                    ["text!", {}, []],
                    ["inner", {"position": "relative"}, []]
                ]],
                ["after!", {}, []],
                ["later", {"position": "relative"}, []],
                ["own", {"position": "relative", "zIndex": 1, "foregroundLayers": "layers"}, [
                    ["top", {"position": "relative", "zIndex": 2}, []],
                    ["flat!", {}, []]
                ]]
            ]])),
            "root over text after text:text after:text inner over:foreground later own flat \
             flat:text own:foreground top"
        );
    }

    #[test]
    fn a_stacking_context_keeps_its_descendants_together() {
        assert_eq!(
            order(json!(["root", {}, [
                ["fade", {"opacity": 0.5}, [
                    ["high", {"position": "absolute", "zIndex": 99}, []]
                ]],
                ["later", {"position": "relative", "zIndex": 1}, []]
            ]])),
            "root fade high later"
        );
    }

    #[test]
    fn z_index_acts_on_flex_items_without_a_position() {
        assert_eq!(
            order(json!(["root", {"display": "flex"}, [
                ["over!", {"zIndex": 1}, []],
                ["plain!", {}, []]
            ]])),
            "root plain plain:text over over:text"
        );
    }

    #[test]
    fn an_absolute_box_leaves_the_clips_below_its_containing_block() {
        assert_eq!(
            order(
                json!(["root", {"position": "relative", "overflow": "hidden"}, [
                    ["scroll", {"overflow": "hidden"}, [
                        ["flow!", {}, []],
                        ["menu", {"position": "absolute"}, []],
                        ["fixed", {"position": "fixed"}, []]
                    ]]
                ]])
            ),
            "root scroll[root] flow[scroll root] flow:text[scroll root] menu[root] fixed"
        );
    }

    #[test]
    fn a_filtered_box_holds_fixed_descendants_under_its_own_clips() {
        assert_eq!(
            order(json!(["root", {"overflow": "hidden"}, [
                ["blur", {"filter": "on"}, [
                    ["fixed", {"position": "fixed"}, []]
                ]]
            ]])),
            "root (blur[root] blur fixed )"
        );
    }

    #[test]
    fn a_box_expecting_a_transform_keeps_fixed_descendants_under_its_clips() {
        // The fixed box escapes the clip of `root` unless `holder` contains it.
        let tree = |will_change| {
            json!(["root", {"overflow": "hidden"}, [
                ["holder", {"willChange": will_change}, [
                    ["fixed", {"position": "fixed"}, []]
                ]]
            ]])
        };
        assert_eq!(order(tree("auto")), "root holder[root] fixed");
        assert_eq!(
            order(tree("transform")),
            "root (holder[root] holder fixed )"
        );
    }

    #[test]
    fn expected_position_and_z_index_make_stacking_contexts_as_chrome_does() {
        // Chrome 159, `elementFromPoint` over a red 50px box holding a `z-index: -1` absolute
        // child: with `will-change: position` on a static box, and with `will-change: z-index`
        // on a relative box, the child is on top; with `will-change: z-index` on a static
        // block or `auto` the box's background is.
        let tree = |style: Value| {
            json!(["root", {}, [
                ["holder", style, [
                    ["under", {"position": "absolute", "zIndex": -1.0}, []]
                ]]
            ]])
        };
        // With a stacking context the child paints after the box's background.
        let inside = "root holder under";
        assert_eq!(order(tree(json!({"willChange": "position"}))), inside);
        assert_eq!(
            order(tree(
                json!({"willChange": "z-index", "position": "relative"})
            )),
            inside
        );
        assert_eq!(
            order(tree(json!({"willChange": "z-index"}))),
            "root under holder"
        );
        assert_eq!(
            order(tree(json!({"willChange": "auto"}))),
            "root under holder"
        );
        // A flex item with `will-change: z-index` makes one too.
        assert_eq!(
            order(json!(["root", {"display": "flex"}, [
                ["holder", {"willChange": "z-index"}, [
                    ["under", {"position": "absolute", "zIndex": -1.0}, []]
                ]]
            ]])),
            "root holder under"
        );
    }

    #[test]
    fn a_positioned_inline_box_is_painted_after_the_text_around_it() {
        assert_eq!(
            order(json!(["root", {}, [
                ["p!", {}, [
                    ["~link", {"display": "inline"}, [
                        ["~up", {"display": "inline", "position": "relative"}, []]
                    ]]
                ]],
                ["later!", {}, []]
            ]])),
            "root p link later p:text later:text up up:raised in p"
        );
    }
}
