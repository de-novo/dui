//! Selected text (`textSelection`): its highlight and the style of the text in it.
//!
//! Layout places the highlight ([`dui_layout::text_selection_boxes`]); this fills it and draws
//! the selected glyphs with the `::selection` style, the declarations whose condition is
//! `highlight: selection` (CSS Pseudo 4 §3). Measured in Chrome 161 with a DOM `Range`:
//!
//! - Without a `::selection` style the highlight is rgba(128, 188, 254, 0.6) (#b3d7fe on
//!   white, #4d7198 on black) and the text keeps its colour.
//! - The style of an element is that of its parent's highlight with its own declarations
//!   over it, property by property, the background too (highlight inheritance, §3.5).
//! - A `::selection` style that gives a colour or a background replaces the default: a
//!   background it does not give is transparent, a colour it does not give is the text's own.
//! - The selected glyphs have the shadow of the `::selection` style, not their own, and the
//!   decorations of the text in the highlight's colour, with those of the style over them
//!   (CSS Pseudo 4 §4.2, §4.3).
//!
//! The text is drawn as it is without a selection, the highlight over it, and then the
//! selected glyphs, cut where the selection starts and ends. A translucent highlight shows the
//! shadow of the text under it. Like a block cursor ([`super::caret`]) the highlight lies
//! under the glyphs it marks. Of the properties that apply to a highlight (§3.2) the colour,
//! the background, the decorations and the shadow are drawn; the others are reported.

use super::SharedPaintContext;
use super::paint_units::ElementUnits;
use super::painter::SharedPainter;
use super::pixel_snapping::paint_split;
use super::radii::EllipticalRadii;
use super::style_values::{Rect, Values, color_value, with_opacity};
use super::text_paint::{TextParts, TextPass};
use crate::RenderEnv;
use crate::computed_style::{compute_style_in, condition_applies};
use crate::decoration::DecoratingBox;
use crate::hsla;
use dui_layout::{BoxNode, SelectionBox, SelectionEnd, TextLineFragment, TextSelectionBoxes};
use gpui::{App, Bounds, Corners, Window, point, px, size};
use serde_json::Value;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Chrome 161's highlight without a `::selection` style (measured, light scheme).
const DEFAULT_BACKGROUND: u32 = 0x80bcfe99;

/// The properties of a `::selection` style that are drawn.
const DRAWN: &[&str] = &[
    "color",
    "background",
    "textShadow",
    "textDecorationLine",
    "textDecorationColor",
    "textDecorationStyle",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textUnderlinePosition",
    "textDecorationSkipInk",
];

/// The decoration properties a `::selection` style gives its own lines.
const DECORATION: &[&str] = &[
    "textDecorationLine",
    "textDecorationColor",
    "textDecorationStyle",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textUnderlinePosition",
    "textDecorationSkipInk",
];

/// Why a declared highlight property is not drawn.
const NOT_DRAWN: &str =
    "only the colour, background, decorations and shadow of a ::selection style are drawn";

/// What the painter knows about the selection of a page.
#[derive(Clone, Default)]
pub(crate) struct Selection {
    boxes: Rc<TextSelectionBoxes>,
    /// The `::selection` style of each element one applies to.
    styles: BTreeMap<String, Values>,
}

/// The highlight of one text fragment: where layout placed it, the `::selection` style of
/// its text and the colour that fills it.
pub(super) struct Highlight<'a> {
    pub(super) found: &'a SelectionBox,
    pub(super) style: Option<&'a Values>,
    pub(super) background: Option<u32>,
}

/// Why the CPU raster of an effect group cannot draw a highlight.
const CPU_STYLE: &str =
    "only the colour and background of selected text inside an effect group are drawn on the CPU";

impl Selection {
    /// Where the selection starts and ends.
    pub(super) fn ends(&self) -> Option<&(SelectionEnd, SelectionEnd)> {
        self.boxes.ends.as_ref()
    }
}

impl SharedPaintContext {
    /// The highlight of the fragment `index` of `container`, if its text is selected.
    pub(super) fn highlight(
        &self,
        container: &BoxNode,
        (index, fragment): (usize, &TextLineFragment),
    ) -> Option<Highlight<'_>> {
        let selection = &self.selection;
        let found = selection
            .boxes
            .boxes
            .get(&container.id)?
            .iter()
            .find(|found| found.fragment == index)?;
        let style = fragment
            .node_id
            .as_ref()
            .and_then(|text| self.parents.get(text))
            .and_then(|element| selection.styles.get(element));
        let replaces = style.is_some_and(|style| {
            ["color", "background"]
                .iter()
                .any(|property| style.contains_key(*property))
        });
        let background = match style {
            Some(style) if replaces => color_value(style, "background"),
            Some(_) | None => Some(DEFAULT_BACKGROUND),
        };
        Some(Highlight {
            found,
            style,
            background,
        })
    }

    /// Why the CPU raster cannot draw the selected text of `container`: it draws the
    /// highlight and the colour of the glyphs, not the shadows or decorations of the style.
    pub(super) fn cpu_selection_refusal(&self, container: &BoxNode) -> Option<&'static str> {
        container
            .text_lines
            .iter()
            .enumerate()
            .filter_map(|line| self.highlight(container, line))
            .filter_map(|highlight| highlight.style)
            .any(|style| {
                style
                    .keys()
                    .any(|property| property != "color" && property != "background")
            })
            .then_some(CPU_STYLE)
    }
}

/// Gives the paint context the highlights layout placed and the `::selection` styles.
pub(super) fn prepare(
    context: &mut SharedPaintContext,
    model: &Value,
    env: &RenderEnv,
    boxes: Rc<TextSelectionBoxes>,
) {
    if boxes.boxes.is_empty() && boxes.unresolved.is_empty() {
        return;
    }
    for _ in &boxes.unresolved {
        crate::raster::report(
            "textSelection",
            "part of the selection could not be placed in the laid-out text",
        );
    }
    let settled = crate::settled::settled(model);
    let model = settled.as_ref().unwrap_or(model);
    let tokens = crate::collect_tokens(model);
    let mut styles = BTreeMap::new();
    for component in model
        .get("components")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(root) = component.get("root") {
            collect(root, None, (&tokens, env), context, &mut styles);
        }
    }
    context.selection = Selection { boxes, styles };
}

/// The declarations of an element that style a `part` of its text (`selection` or
/// `placeholder`), without the highlight part of their conditions.
pub(super) fn declarations_for(node: &Value, part: &str, env: &RenderEnv) -> Vec<Value> {
    node.get("style")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|declaration| {
            let when = declaration.get("when")?.as_object()?;
            if when.get("highlight").and_then(Value::as_str) != Some(part) {
                return None;
            }
            let mut rest = when.clone();
            rest.remove("highlight");
            let rest = (!rest.is_empty()).then_some(Value::Object(rest));
            if !condition_applies(rest.as_ref(), env) {
                return None;
            }
            let mut own = declaration.clone();
            own["when"] = rest.unwrap_or(Value::Null);
            Some(own)
        })
        .collect()
}

fn collect(
    node: &Value,
    parent: Option<&Values>,
    (tokens, env): (&BTreeMap<String, Value>, &RenderEnv),
    context: &SharedPaintContext,
    out: &mut BTreeMap<String, Values>,
) {
    let id = node.get("id").and_then(Value::as_str);
    let element = node.get("kind").and_then(Value::as_str) == Some("element");
    let own = if element {
        declarations_for(node, "selection", env)
    } else {
        Vec::new()
    };
    let style = match (parent, own.is_empty()) {
        (parent, true) => parent.cloned(),
        (parent, false) => {
            let empty = Values::new();
            let values = id.and_then(|id| context.styles.get(id)).unwrap_or(&empty);
            let mut alone = serde_json::Map::new();
            alone.insert("style".into(), Value::Array(own));
            let units = id
                .and_then(|id| context.units.get(id))
                .map_or(ElementUnits::Unknown, ElementUnits::Layout);
            let computed = compute_style_in(&Value::Object(alone), values, tokens, env, units);
            let mut style = parent.cloned().unwrap_or_default();
            for property in &computed.declared {
                if !DRAWN.contains(&property.as_str()) {
                    crate::raster::report("textSelection", NOT_DRAWN);
                    continue;
                }
                if let Some(value) = computed.values.get(property) {
                    style.insert(property.clone(), value.clone());
                }
            }
            Some(style)
        }
    };
    if let (Some(id), Some(style)) = (id, &style) {
        out.insert(id.to_owned(), style.clone());
    }
    for child in crate::drawn_children(node) {
        collect(child, style.as_ref(), (tokens, env), context, out);
    }
}

impl SharedPainter<'_> {
    /// Paints the fragment `index` of `container`, with its highlight under the selected part
    /// and the selected glyphs in the `::selection` colour.
    pub(super) fn paint_selectable_fragment(
        &self,
        container: &BoxNode,
        (index, fragment): (usize, &TextLineFragment),
        opacity: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(Highlight {
            found,
            style,
            background,
        }) = self.context.highlight(container, (index, fragment))
        else {
            return self.paint_fragment(
                container,
                fragment,
                TextPass::default(),
                opacity,
                window,
                cx,
            );
        };
        let empty = Values::new();
        let style = style.unwrap_or(&empty);
        let owner = fragment.node_id.as_deref().unwrap_or(&container.id);
        let shown = self
            .context
            .opacities
            .get(owner)
            .copied()
            .unwrap_or(opacity);
        // Glyphs are cut where the selection starts and ends, as Chrome cuts them, and the
        // shadows of the selected glyphs where they reach past.
        let reach = fragment.height + fragment.style.font.size * 2.0;
        let band = SelectionBox {
            top: fragment.y - reach,
            bottom: fragment.y + fragment.height + reach,
            ..*found
        };
        let (start, end) = found.glyphs;
        let (before, after) = shadow_reach(style);
        let clipped = |(from, to): (f64, f64),
                       pass: TextPass<'_>,
                       window: &mut Window,
                       cx: &mut App| {
            if to > from {
                super::with_clip(
                    window,
                    bounds(container, &band, (from, to)),
                    Default::default(),
                    |window| self.paint_fragment(container, fragment, pass, opacity, window, cx),
                );
            }
        };
        let pass = |selected, parts| TextPass { selected, parts };
        self.paint_fragment(
            container,
            fragment,
            pass(None, TextParts::Shadows),
            opacity,
            window,
            cx,
        );
        let far = fragment.x.min(start) - reach;
        let beyond = (fragment.x + fragment.width).max(end) + reach;
        clipped((far, start), pass(None, TextParts::Body), window, cx);
        clipped((end, beyond), pass(None, TextParts::Body), window, cx);
        if let Some(background) = background {
            let area = bounds(container, found, (found.left, found.right));
            let ink = with_opacity(hsla(background), shown);
            let whole = (area, EllipticalRadii::default());
            if !paint_split(container, whole, None, ink, window) {
                crate::transform::fill_rect(window, area, Corners::default(), ink);
            }
        }
        let selected = Some(style);
        clipped(
            (start - before, end + after),
            pass(selected, TextParts::Shadows),
            window,
            cx,
        );
        clipped((start, end), pass(selected, TextParts::Body), window, cx);
    }
}

/// How far the shadows of a `::selection` style reach left and right of the glyphs.
fn shadow_reach(style: &Values) -> (f64, f64) {
    let Some(crate::RValue::TextShadows(layers)) = style.get("textShadow") else {
        return (0.0, 0.0);
    };
    layers.iter().fold((0.0, 0.0), |(left, right), layer| {
        let x = f64::from(layer.x);
        let blur = f64::from(layer.blur);
        (left.max(blur - x), right.max(blur + x))
    })
}

/// The style of selected text: its own, with the shadow of the highlight in place of its own.
pub(super) fn selected_owner(owner: &Values, style: &Values) -> Values {
    let mut own = owner.clone();
    own.remove("textShadow");
    if let Some(shadow) = style.get("textShadow") {
        own.insert("textShadow".to_owned(), shadow.clone());
    }
    own
}

/// The decorating boxes of selected text: its own decorations in the colour of the highlight
/// and those of the highlight after them. `color` is the colour of the text.
pub(super) fn as_selected(
    boxes: &[Rc<DecoratingBox>],
    (id, owner): (&str, &Values),
    style: &Values,
    color: u32,
) -> Vec<Rc<DecoratingBox>> {
    let ink = style.get("color").cloned();
    let mut out: Vec<_> = boxes
        .iter()
        .map(|decorating| match &ink {
            Some(ink) => {
                let mut values = decorating.values.clone();
                for property in ["textDecorationColor", "lineThroughColor"] {
                    values.insert(property.to_owned(), ink.clone());
                }
                Rc::new(DecoratingBox {
                    id: decorating.id.clone(),
                    values,
                })
            }
            None => decorating.clone(),
        })
        .collect();
    let mut lines = selected_owner(owner, style);
    for property in DECORATION {
        lines.remove(*property);
        if let Some(value) = style.get(*property) {
            lines.insert((*property).to_owned(), value.clone());
        }
    }
    lines.insert(
        "color".to_owned(),
        ink.unwrap_or(crate::RValue::Color(color)),
    );
    out.extend(crate::decoration::propagate(&[], id, &lines, false));
    out
}

/// The area from `left` to `right` between the top and bottom of `found`, in the page.
fn bounds(container: &BoxNode, found: &SelectionBox, (left, right): (f64, f64)) -> Rect {
    let x = (container.x + left) as f32;
    let y = (container.y + found.top) as f32;
    Bounds {
        origin: point(px(x), px(y)),
        size: size(
            px((right - left).max(0.0) as f32),
            px((found.bottom - found.top).max(0.0) as f32),
        ),
    }
}
