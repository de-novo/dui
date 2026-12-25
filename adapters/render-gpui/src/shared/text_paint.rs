//! Paints the text fragments of a box with their decorations, emphasis and shadows.

use super::{
    context::{SharedPaintContext, first_line_color},
    formula_text, glyph_baseline, glyph_ink, marker_image,
    marker_symbol::paint_marker_symbol,
    native_paint,
    painter::SharedPainter,
    projection::find_box,
    style_values::{Values, color_value, frame, keyword, with_opacity},
    text_font,
    text_runs::{line_glyphs, styled_runs, tracked_layout},
    vertical_forms, whole_pixels,
};
use crate::{decoration::DecoratingBox, hsla};
use dui_layout::{BoxNode, TextStyle};
use gpui::{
    App, Bounds, Hsla, LineLayout, Pixels, Point, ShapedLine, SharedString, TextRun, Window, point,
    px, size,
};
use std::{borrow::Cow, collections::BTreeMap, rc::Rc, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;

/// The text of a fragment in the order and with the characters the font system must draw.
/// A right-to-left fragment without a letter of that direction, such as a bracket on its own,
/// looks left-to-right to it: the characters are put in visual order here and those with a
/// mirrored form take it (Unicode Bidirectional Algorithm, rule L4).
fn shown_text(fragment: &dui_layout::TextLineFragment) -> Cow<'_, str> {
    use unicode_bidi::{BidiClass, bidi_class};
    let text = line_glyphs(&fragment.text);
    let reads_itself = |ch| matches!(bidi_class(ch), BidiClass::R | BidiClass::AL);
    if !fragment.right_to_left || text.chars().any(reads_itself) {
        return text;
    }
    Cow::Owned(
        text.graphemes(true)
            .rev()
            .flat_map(str::chars)
            .map(|ch| unicode_bidi_mirroring::get_mirrored(ch).unwrap_or(ch))
            .collect(),
    )
}

/// The color a list marker or a first line gives a fragment over that of its element.
fn fragment_color(
    context: &SharedPaintContext,
    node: &BoxNode,
    fragment: &dui_layout::TextLineFragment,
    owner_id: &str,
) -> Option<u32> {
    if fragment.list_marker {
        context.marker_color_overrides.get(owner_id).copied()
    } else {
        first_line_color(context, node, fragment, owner_id)
    }
}

/// What a line of text is painted with besides its style.
#[derive(Clone, Copy, Default)]
pub(super) struct TextInk<'b> {
    /// Replaces the text color of the style.
    pub(super) color: Option<u32>,
    /// The opacity of the text within the one of its element, as a placeholder can have.
    pub(super) fade: Option<f32>,
    /// The clipped backgrounds of the elements around the text.
    pub(super) backgrounds: &'b [crate::glyph_paint::TextBackground],
    /// The `::selection` style of selected text and the parts painted.
    pub(super) pass: TextPass<'b>,
}

/// One pass over a line of text ([`super::text_selection`]).
#[derive(Clone, Copy, Default)]
pub(super) struct TextPass<'b> {
    /// The `::selection` style of selected text.
    pub(super) selected: Option<&'b Values>,
    pub(super) parts: TextParts,
}

/// The parts of a line of text a pass paints.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum TextParts {
    #[default]
    All,
    /// The shadows alone.
    Shadows,
    /// All but the shadows.
    Body,
}

impl<'b> TextInk<'b> {
    fn of(backgrounds: &'b [crate::glyph_paint::TextBackground], pass: TextPass<'b>) -> Self {
        Self {
            color: pass.selected.and_then(|style| color_value(style, "color")),
            fade: None,
            backgrounds,
            pass,
        }
    }
}

impl SharedPainter<'_> {
    /// Paints a text fragment through the text clips and colour filters of the inline
    /// elements around its text, whose own boxes do not paint it.
    pub(super) fn paint_fragment(
        &self,
        node: &BoxNode,
        fragment: &dui_layout::TextLineFragment,
        pass: TextPass<'_>,
        opacity: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        let owner_id = fragment.node_id.as_deref().unwrap_or(&node.id);
        let closed: Vec<&String> = self
            .context
            .inline_effects
            .get(owner_id)
            .into_iter()
            .flatten()
            .filter(|id| !crate::glyph_paint::is_open(id))
            .collect();
        let mut backgrounds = Vec::new();
        let mut matrix: Option<crate::color_filter::Matrix> = None;
        for id in closed {
            let Some(values) = self.context.styles.get(id) else {
                continue;
            };
            if let Some(inner) = crate::effects::matrix(values, self.env) {
                matrix = Some(matrix.map_or(inner, |outer| outer.after(&inner)));
            }
            if crate::glyph_paint::clips_text(values) {
                let bounds = find_box(node, id).map_or_else(
                    || {
                        Bounds::new(
                            point(
                                px((node.x + fragment.x) as f32),
                                px((node.y + fragment.y) as f32),
                            ),
                            size(px(fragment.width as f32), px(fragment.height as f32)),
                        )
                    },
                    frame,
                );
                backgrounds.push(crate::glyph_paint::TextBackground {
                    parts: vec![(bounds, bounds)],
                    values: Rc::new(self.scaled_values(values).into_owned()),
                    opacity: self.context.opacities.get(id).copied().unwrap_or(opacity),
                });
            }
        }
        match matrix {
            Some(matrix) => crate::color_filter::with(matrix, || {
                self.paint_text(
                    node,
                    fragment,
                    TextInk::of(&backgrounds, pass),
                    opacity,
                    window,
                    cx,
                )
            }),
            None => self.paint_text(
                node,
                fragment,
                TextInk::of(&backgrounds, pass),
                opacity,
                window,
                cx,
            ),
        }
    }

    /// Paint one line of text with `ink`.
    pub(super) fn paint_text(
        &self,
        node: &BoxNode,
        fragment: &dui_layout::TextLineFragment,
        ink: TextInk<'_>,
        opacity: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some((flat, pivot, transform)) =
            crate::vertical_text::transformed(node, fragment, window.scale_factor())
        {
            let scale = self.scale;
            crate::transform::paint(
                &pivot,
                &transform,
                crate::transform::Owner::Box,
                scale,
                window,
                cx,
                |_, window, cx| {
                    self.paint_text(node, &flat, ink, opacity, window, cx);
                },
            );
            return;
        }
        let TextInk {
            color: own_color,
            fade,
            backgrounds,
            pass,
        } = ink;
        let context = self.context;
        let text = shown_text(fragment);
        if text.is_empty() {
            return;
        }
        let empty = BTreeMap::new();
        let owner_id = fragment.node_id.as_deref().unwrap_or(&node.id);
        let opacity =
            context.opacities.get(owner_id).copied().unwrap_or(opacity) * fade.unwrap_or(1.0);
        let owner = context.styles.get(owner_id).unwrap_or(&empty);
        if opacity <= 0. || matches!(keyword(owner, "visibility"), Some("hidden" | "collapse")) {
            return;
        }
        let fallback = context.styles.get(&node.id).unwrap_or(&empty);
        if fragment.list_marker && context.unresolved_marker_colors.contains(owner_id) {
            return;
        }
        let color = own_color
            .filter(|_| !fragment.list_marker)
            .or_else(|| fragment_color(context, node, fragment, owner_id))
            .or_else(|| color_value(owner, "color"))
            .or_else(|| color_value(fallback, "color"))
            .unwrap_or(0x000000ff);
        let ink = with_opacity(hsla(color), opacity);
        if fragment.list_marker
            && let Some(symbol) = &fragment.marker_symbol
        {
            if symbol.kind == "image" {
                marker_image::paint(node, symbol, (opacity, owner, self.env), window);
            } else {
                let right_to_left = keyword(owner, "writingDirection") == Some("rtl");
                paint_marker_symbol(node, symbol, right_to_left, ink, window);
            }
            return;
        }
        let paint =
            |color: Option<u32>| color.map_or(ink, |color| with_opacity(hsla(color), opacity));
        // The browser's own color of a placeholder is a fill color too.
        let fill = color_value(owner, "textFillColor").filter(|_| own_color.is_none());
        if let Some(mark) = fragment.style.font.glyphs.and_then(|shape| shape.mark) {
            super::invisible_marks::paint(node, fragment, mark, paint(fill), window, cx);
            return;
        }
        let mut runs = styled_runs(window.text_system(), &text, &fragment.style, context.web);
        for run in &mut runs {
            run.color = paint(fill);
        }
        let (mut line, plain) = self.shaped_line(fragment, &text, &runs, window);
        // The fragment baseline is exact shared-layout output. Painting with a line height of
        // ascent + descent gives zero padding inside GPUI's line painter, so the glyph
        // baseline lands exactly at origin.y + ascent; choosing origin.y = baseline - ascent
        // therefore honors the fragment baseline without any re-alignment.
        let ascent = line.ascent;
        let mut baseline = (node.y + fragment.baseline) as f32;
        let placement = keyword(owner, "glyphPlacement");
        if !crate::transform::active() && placement != Some("free") {
            // Under a transform the row is that of the baseline on the screen.
            let (exact, device) = (baseline, window.scale_factor());
            baseline = if placement == Some("row-under") {
                glyph_baseline::under(exact, device)
            } else {
                glyph_baseline::snapped(exact, device, node.pixel_snapping)
            };
            if !fragment.glyphs.is_empty() {
                *line = Arc::new(formula_text::on_rows(&line, (exact, baseline), device));
            }
        }
        // How far over its own place the row put the text.
        let drift = (node.y + fragment.baseline) as f32 - baseline;
        let origin: Point<Pixels> = point(
            px((node.x + fragment.x) as f32),
            px(baseline - f32::from(ascent)),
        );
        if fragment
            .style
            .font
            .glyphs
            .is_some_and(|glyphs| glyphs.whole_places)
            && !crate::transform::active()
        {
            *line = Arc::new(whole_pixels::placed(&line, origin.x, window.scale_factor()));
        }
        if native_paint::redacted(owner) {
            let fonts = window.text_system();
            let size = px(text_font::glyph_size(&fragment.style, self.context.web));
            let capitals = runs.first().map_or(px(0.0), |run| {
                fonts.cap_height(fonts.resolve_font(&run.font), size)
            });
            native_paint::paint_bar(
                (f32::from(origin.x), (node.y + fragment.baseline) as f32),
                f32::from(line.width),
                f32::from(capitals),
                ink,
                window,
            );
            return;
        }
        let in_selection = pass
            .selected
            .map(|style| super::text_selection::selected_owner(owner, style));
        let lines = self.decoration_lines(
            node,
            fragment,
            (owner_id, owner, pass.selected.map(|style| (style, color))),
            (&text, &line),
            window,
            cx,
        );
        let owner = in_selection.as_ref().unwrap_or(owner);
        crate::glyph_paint::paint_backgrounds(&line, origin, backgrounds, self.env, window, cx);
        if crate::color_filter::filtering()
            && line
                .runs
                .iter()
                .any(|run| run.glyphs.iter().any(|glyph| glyph.is_emoji))
        {
            crate::raster::report("filter", crate::effects::EMOJI_REASON);
        }
        if pass.parts != TextParts::Body {
            self.shadows(
                (owner_id, owner),
                color,
                opacity,
                lines
                    .iter()
                    .flat_map(crate::decoration::Lines::marks)
                    .collect(),
            )
            .paint(&line, origin, window, cx);
        }
        if pass.parts == TextParts::Shadows {
            return;
        }
        for lines in &lines {
            lines.paint((origin, drift), false, &paint, window);
        }
        glyph_ink::GlyphInk {
            line: &line,
            runs: &runs,
            style: &fragment.style,
            owner,
            origin,
            opacity,
            color,
            fill: fill.unwrap_or(color),
            scale: self.scale,
        }
        .paint(window, cx);
        for lines in &lines {
            lines.paint((origin, drift), true, &paint, window);
        }
        if !fragment.list_marker
            && let Some(marks) = crate::emphasis::Marks::new(owner)
        {
            self.paint_emphasis(
                &marks,
                fragment,
                &plain,
                &line,
                origin,
                paint(marks.color),
                window,
                cx,
            );
        }
    }

    /// The line the text of a fragment is shaped to, and the same line before its spacing
    /// and glyph shape are applied.
    fn shaped_line(
        &self,
        fragment: &dui_layout::TextLineFragment,
        text: &str,
        runs: &[TextRun],
        window: &Window,
    ) -> (ShapedLine, Arc<LineLayout>) {
        let mut line = super::web_line::shape(
            window.text_system(),
            text,
            text_font::glyph_size(&fragment.style, self.context.web),
            runs,
        );
        vertical_forms::apply(&mut line, (text, runs), &fragment.style);
        formula_text::apply(&mut line, fragment);
        self.coverage.count_line(&line);
        let plain = (*line).clone();
        let font = &fragment.style.font;
        let (spacing, word_spacing, shape) = (font.letter_spacing, font.word_spacing, font.glyphs);
        if let Some(unit) = shape.and_then(|shape| shape.whole_advances) {
            let units = (self.scale / self.env.device_scale, self.scale);
            *line = Arc::new(whole_pixels::advances(
                &line,
                text,
                window.text_system(),
                unit,
                units,
            ));
        }
        if spacing != 0.0 || word_spacing != 0.0 || shape.is_some() {
            *line = Arc::new(tracked_layout(&line, text, spacing, word_spacing, shape));
        }
        (line, plain)
    }

    /// The decoration lines of every box that decorates a fragment, clear of the glyphs and
    /// spaces they skip.
    fn decoration_lines(
        &self,
        node: &BoxNode,
        fragment: &dui_layout::TextLineFragment,
        (owner_id, owner, selected): (&str, &Values, Option<(&Values, u32)>),
        (text, line): (&str, &ShapedLine),
        window: &Window,
        cx: &App,
    ) -> Vec<crate::decoration::Lines> {
        let context = self.context;
        let ascent = f32::from(line.ascent);
        // Text without a node of its own, such as a field's value, uses its box's lines.
        let own;
        // Chrome leaves out the decoration of a tab, which is the last character here.
        let solid = text.trim_end_matches('\t');
        let boxes: &[Rc<DecoratingBox>] = if fragment.list_marker || solid.is_empty() {
            &[]
        } else if context
            .nodes
            .get(owner_id)
            .is_some_and(|node| node.get("tag").is_none())
        {
            context.decorations.get(owner_id).map_or(&[], Vec::as_slice)
        } else {
            own = crate::decoration::propagate(&[], owner_id, owner, false);
            &own
        };
        let in_selection;
        let boxes = match selected {
            Some((style, color)) => {
                in_selection =
                    super::text_selection::as_selected(boxes, (owner_id, owner), style, color);
                in_selection.as_slice()
            }
            None => boxes,
        };
        let device = window.scale_factor();
        let width = if solid.len() < text.len() {
            f32::from(line.x_for_index(solid.len()))
        } else {
            f32::from(line.width)
        };
        let mut lines = boxes
            .iter()
            .filter_map(|decorating| {
                let place = self.decorating_line(node, fragment, decorating);
                let system = window.text_system();
                let frame = crate::decoration::TextFrame {
                    face: text_font::face(system, &place.style, context.web, device),
                    baseline: ascent + (place.baseline - fragment.baseline) as f32,
                    top: ascent
                        - text_font::face(system, &fragment.style, context.web, device).ascent,
                    width,
                    scale: self.scale,
                    device,
                    reach: place.reach.unwrap_or(crate::decoration::Reach {
                        left: 0.0,
                        right: width,
                        first: true,
                        last: true,
                    }),
                };
                crate::decoration::Lines::new(&decorating.values, frame)
            })
            .collect::<Vec<_>>();
        if let Some(fonts) = crate::text_shadow::platform_fonts(cx) {
            for lines in &mut lines {
                lines.skip_ink(|top, bottom, skip, clearance| {
                    crate::skip_ink::gaps(
                        line,
                        text,
                        fonts.as_ref(),
                        device,
                        top,
                        bottom,
                        skip,
                        clearance,
                    )
                });
            }
        }
        for lines in &mut lines {
            lines.skip_spaces(text, |at| f32::from(line.x_for_index(at)));
        }
        lines
    }

    /// Where the line of a decorating box is beside a fragment: the font and the baseline of
    /// the box itself, and where its text starts and ends on this line.
    fn decorating_line(
        &self,
        node: &BoxNode,
        fragment: &dui_layout::TextLineFragment,
        decorating: &Rc<DecoratingBox>,
    ) -> DecoratingLine {
        let context = self.context;
        let holds = |other: &dui_layout::TextLineFragment| {
            other
                .node_id
                .as_ref()
                .is_some_and(|id| context.parents.get(id) == Some(&decorating.id))
        };
        let direct = |line: Option<usize>| {
            node.text_lines
                .iter()
                .find(|other| holds(other) && line.is_none_or(|line| other.line == line))
        };
        let style = if holds(fragment) || fragment.node_id.as_ref() == Some(&decorating.id) {
            fragment.style.clone()
        } else if let Some(other) = direct(None) {
            other.style.clone()
        } else {
            let mut style = text_font::style_of(&decorating.values);
            style.font.size *= f64::from(self.scale);
            style
        };
        let decorated = |other: &dui_layout::TextLineFragment| {
            other
                .node_id
                .as_ref()
                .and_then(|id| context.decorations.get(id))
                .is_some_and(|boxes| boxes.iter().any(|each| Rc::ptr_eq(each, decorating)))
        };
        DecoratingLine {
            style,
            // A box without text of its own on this line keeps to the text it decorates.
            baseline: if holds(fragment) {
                fragment.baseline
            } else {
                direct(Some(fragment.line)).map_or(fragment.baseline, |other| other.baseline)
            },
            reach: decorated(fragment).then(|| box_reach(&node.text_lines, fragment, decorated)),
        }
    }

    /// Paint one emphasis mark over or under each marked character of the fragment.
    #[allow(clippy::too_many_arguments)]
    fn paint_emphasis(
        &self,
        marks: &crate::emphasis::Marks,
        fragment: &dui_layout::TextLineFragment,
        plain: &gpui::LineLayout,
        line: &gpui::ShapedLine,
        origin: Point<Pixels>,
        ink: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) {
        let size = fragment.style.font.size.max(0.0) as f32 / 2.0;
        let mut style = fragment.style.clone();
        style.font.features.clear();
        let mut runs = styled_runs(window.text_system(), &marks.mark, &style, self.context.web);
        for run in &mut runs {
            run.color = ink;
        }
        let mark = window.text_system().shape_line(
            SharedString::from(marks.mark.clone()),
            px(size),
            &runs,
            None,
        );
        let height = mark.ascent + mark.descent;
        let baseline = f32::from(origin.y + line.ascent);
        let system = window.text_system();
        let mark_baseline = crate::emphasis::mark_baseline(
            baseline,
            text_font::em_extent(system, &fragment.style, self.context.web),
            text_font::mark_extent(system, &mark, &fragment.style, size, self.context.web),
            marks.under,
        );
        let top = px(mark_baseline) - mark.ascent;
        // The middle of the ink, not of the advance, is over the character.
        let ink_middle = marks
            .mark
            .chars()
            .next()
            .and_then(|glyph| text_font::glyph_ink(system, &mark, glyph))
            .map_or(mark.width / 2.0, |(left, right)| (left + right) / 2.0);
        for middle in crate::emphasis::centers(plain, line, &fragment.text, fragment.right_to_left)
        {
            let at = point(origin.x + px(middle) - ink_middle, top);
            crate::transform::line(&mark, at, height, ink, window, cx);
        }
    }

    fn shadows<'v>(
        &self,
        (id, values): (&str, &'v Values),
        ink: u32,
        opacity: f32,
        decorations: Vec<(i32, i32, i32, i32)>,
    ) -> crate::text_shadow::Shadows<'v> {
        let layers = if let Some(crate::RValue::TextShadows(layers)) = values.get("textShadow") {
            layers.as_ref()
        } else {
            &[]
        };
        crate::text_shadow::Shadows {
            layers,
            scale: self.css_pixel(id),
            ink,
            opacity,
            decorations,
        }
    }
}

/// The part of a decorating box on the line of one fragment.
struct DecoratingLine {
    style: TextStyle,
    baseline: f64,
    /// `None` for text that is not in the tree, which the box decorates alone.
    reach: Option<crate::decoration::Reach>,
}

/// Where the fragments a decorating box crosses start and end on the line of `fragment`, and
/// whether that line is the first or the last one of the box.
fn box_reach(
    fragments: &[dui_layout::TextLineFragment],
    fragment: &dui_layout::TextLineFragment,
    decorated: impl Fn(&dui_layout::TextLineFragment) -> bool,
) -> crate::decoration::Reach {
    let mut reach = crate::decoration::Reach {
        left: 0.0,
        right: fragment.width as f32,
        first: true,
        last: true,
    };
    for other in fragments.iter().filter(|other| decorated(other)) {
        match other.line.cmp(&fragment.line) {
            std::cmp::Ordering::Less => reach.first = false,
            std::cmp::Ordering::Greater => reach.last = false,
            std::cmp::Ordering::Equal => {
                let start = other.x - fragment.x;
                reach.left = reach.left.min(start as f32);
                reach.right = reach.right.max((start + other.width) as f32);
            }
        }
    }
    reach
}

#[cfg(test)]
mod tests {
    use super::{box_reach, shown_text};

    #[test]
    fn insets_apply_at_the_edges_of_the_decorating_box_not_of_each_text_node() {
        // `<u>foo <b>bar</b> baz</u>`: three text nodes, one decorating box.
        let part = |id: &str, line: usize, x: f64| -> dui_layout::TextLineFragment {
            serde_json::from_value(serde_json::json!({
                "line": line, "text": id, "nodeId": id, "x": x, "y": 0.0, "width": 10.0,
                "height": 10.0, "baseline": 8.0,
                "style": {"font": {"family": "sans-serif", "size": 10.0, "weight": 400.0,
                    "italic": false, "letterSpacing": 0.0}, "whiteSpace": "normal",
                    "overflowWrap": "normal"}
            }))
            .unwrap()
        };
        let parts = [
            part("foo", 0, 0.0),
            part("bar", 0, 20.0),
            part("baz", 1, 0.0),
        ];
        let all = |_: &dui_layout::TextLineFragment| true;
        let reach = |left, right, first, last| crate::decoration::Reach {
            left,
            right,
            first,
            last,
        };
        assert_eq!(
            box_reach(&parts, &parts[0], all),
            reach(0.0, 30.0, true, false)
        );
        assert_eq!(
            box_reach(&parts, &parts[1], all),
            reach(-20.0, 10.0, true, false)
        );
        assert_eq!(
            box_reach(&parts, &parts[2], all),
            reach(0.0, 10.0, false, true)
        );
        // The bold box alone decorates only its own text.
        let bold = |other: &dui_layout::TextLineFragment| other.text == "bar";
        assert_eq!(
            box_reach(&parts, &parts[1], bold),
            reach(0.0, 10.0, true, true)
        );
    }

    #[test]
    fn a_right_to_left_bracket_on_its_own_is_mirrored() {
        let part = |text: &str, right_to_left: bool| -> dui_layout::TextLineFragment {
            serde_json::from_value(serde_json::json!({
                "line": 0, "text": text, "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0,
                "baseline": 8.0, "rightToLeft": right_to_left,
                "style": {"font": {"family": "Arial", "size": 10.0, "weight": 400.0,
                    "italic": false, "letterSpacing": 0.0}, "whiteSpace": "normal",
                    "overflowWrap": "normal"}
            }))
            .unwrap()
        };
        // `<div dir=rtl>(123) שלום</div>`: Chrome shows `שלום (123)`.
        assert_eq!(shown_text(&part("(", true)), ")");
        assert_eq!(shown_text(&part(") ", true)), " (");
        assert_eq!(shown_text(&part("(", false)), "(");
        // The font system mirrors a bracket beside a letter itself.
        assert_eq!(shown_text(&part("(שלום", true)), "(שלום");
    }
}
