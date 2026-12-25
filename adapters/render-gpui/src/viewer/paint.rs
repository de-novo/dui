//! Paints the map: the screens, their links, badges and captions.

use super::{
    Rect, Viewer,
    archive::{Card, Drawing, Frame, NO_ROOM, REMOVED, WAITING},
    caption::{Beside, caption_text, cut, unstyled_caption},
    edge,
    live::{LiveNotice, Seen},
    rest::{a_while, idle},
    ui::Palette,
};
use dui_layout::BoxNode;
use dui_layout::transform::{Homography, map_point};
use gpui::*;
use std::time::Duration;

/// What a frame of a resting map has for pictures while screens are being laid out, one of which
/// takes longer.
const BETWEEN_LAYOUTS: Duration = Duration::from_millis(100);

/// What a frame has for work that no picture waits for, so that the viewer stays usable meanwhile.
const FOR_LATER: Duration = Duration::from_millis(8);

/// What one pass over the map painted.
#[derive(Default)]
pub(super) struct Painted {
    pub(super) screens: usize,
    /// First card still missing a picture, including one needed for the next move.
    pub(super) pending_card: Option<usize>,
    /// Screens in view that have no picture yet, or for which there is no memory.
    pub(super) waiting: usize,
    /// Screens whose report was made. Only these count into `unresolved` and `unrenderable`.
    pub(super) reported: usize,
    pub(super) unresolved: usize,
    pub(super) unrenderable: usize,
    /// What the frame has still time for.
    pub(super) pace: crate::Pace,
}

/// What stands in place of a screen that has no frame.
fn missing_label(error: &str) -> &'static str {
    if error == WAITING {
        WAITING
    } else if error == NO_ROOM {
        NO_ROOM
    } else if error == REMOVED {
        REMOVED
    } else if error.contains("unverified · not-rendered") {
        "unverified · not-rendered"
    } else {
        "Unrenderable"
    }
}

pub fn bounds(node: &BoxNode) -> Rect {
    Rect {
        origin: point(px(node.x as f32), px(node.y as f32)),
        size: size(px(node.width as f32), px(node.height as f32)),
    }
}

/// The painted corners of the box `id`: its border box through the page matrix of the
/// nearest transform. `None` when a corner is behind the viewer.
fn painted_corners(root: &BoxNode, id: &str) -> Option<[(f64, f64); 4]> {
    fn walk<'a>(
        node: &'a BoxNode,
        id: &str,
        page: Option<&'a Homography>,
    ) -> Option<(&'a BoxNode, Option<&'a Homography>)> {
        let page = node.transform.as_ref().map(|t| &t.page).or(page);
        if node.id == id {
            return Some((node, page));
        }
        node.children.iter().find_map(|child| walk(child, id, page))
    }
    let (node, page) = walk(root, id, None)?;
    let (right, bottom) = (node.x + node.width, node.y + node.height);
    let mut corners = [
        (node.x, node.y),
        (right, node.y),
        (right, bottom),
        (node.x, bottom),
    ];
    if let Some(page) = page {
        for corner in &mut corners {
            *corner = map_point(page, corner.0, corner.1)?;
        }
    }
    Some(corners)
}

pub fn find<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
    if node.id == id {
        Some(node)
    } else {
        node.children.iter().find_map(|child| find(child, id))
    }
}

/// `text` on one line in the font of the map's own labels.
fn label_line(text: &str, size: f32, ink: u32, window: &Window) -> ShapedLine {
    let run = TextRun {
        len: text.len(),
        font: font(if cfg!(target_family = "wasm") {
            "Roboto"
        } else {
            ".SystemUIFont"
        }),
        color: rgb(ink).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text.to_owned().into(), px(size), &[run], None)
}

/// `text`, or as much of its start as fits into `width` with an ellipsis.
fn shortened(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> String {
    if measure(text) <= width {
        return text.to_owned();
    }
    let mut start: String = text.to_owned();
    while start.pop().is_some() {
        let short = format!("{}…", start.trim_end());
        if measure(&short) <= width {
            return short;
        }
    }
    String::new()
}

/// A missing build describes the whole source picture. Only the caption may show it.
struct CardLabels {
    banner: Option<LiveNotice>,
    unstyled: bool,
    strip: Rect,
}

fn card_labels(message: Option<LiveNotice>, rect: Rect, shell: Rect) -> CardLabels {
    let unstyled = matches!(message, Some(LiveNotice::Unstyled(_)));
    CardLabels {
        banner: message.filter(|_| !unstyled),
        unstyled,
        strip: Rect::from_corners(point(shell.left(), rect.bottom()), shell.bottom_right()),
    }
}

fn caption(text: &str, rect: Rect, ink: u32, window: &mut Window, cx: &mut App) {
    let line = label_line(text, 12., ink, window);
    let origin = point(rect.center().x - line.width * 0.5, rect.bottom() + px(3.));
    let _ = line.paint(origin, px(16.), TextAlign::Left, None, window, cx);
}

/// Lines over the top of a screen whose picture is not what the source says.
fn notice(message: &LiveNotice, rect: Rect, colors: &Palette, window: &mut Window, cx: &mut App) {
    const LINE: f32 = 18.;
    const EDGE: f32 = 8.;
    let width = f32::from(rect.size.width) - 2. * EDGE;
    if width < 80. {
        return;
    }
    let lines = std::iter::once(message.title()).chain(message.reason().iter().map(String::as_str));
    let height = px(LINE * (1 + message.reason().len()) as f32 + EDGE);
    let band = Rect {
        origin: rect.origin,
        size: size(rect.size.width, height),
    };
    window.paint_quad(fill(band, rgb(colors.surface)));
    let mark = Rect {
        origin: rect.origin,
        size: size(px(3.), height),
    };
    window.paint_quad(fill(mark, rgb(colors.removed)));
    for (row, text) in lines.enumerate() {
        let text = shortened(text, width, |text| {
            f32::from(label_line(text, 12., colors.text, window).width)
        });
        let line = label_line(&text, 12., colors.text, window);
        let origin = rect.origin + point(px(EDGE), px(EDGE * 0.5 + LINE * row as f32));
        let _ = line.paint(origin, px(LINE), TextAlign::Left, None, window, cx);
    }
}

fn placeholder_label(text: &str, rect: Rect, ink: u32, window: &mut Window, cx: &mut App) {
    if rect.size.width < px(48.) || rect.size.height < px(28.) {
        return;
    }
    let width = f32::from(rect.size.width);
    let size = (width * 0.08).clamp(9., 13.);
    let text = shortened(text, width - 8., |text| {
        f32::from(label_line(text, size, ink, window).width)
    });
    let line = label_line(&text, size, ink, window);
    let origin = point(
        rect.center().x - line.width * 0.5,
        rect.center().y - px(size * 0.6),
    );
    let _ = line.paint(origin, px(size + 4.), TextAlign::Left, None, window, cx);
}

impl Viewer {
    fn in_view(&self, rect: Rect, window: &Window) -> bool {
        let canvas = Rect {
            origin: point(px(0.), px(0.)),
            size: window.viewport_size(),
        };
        self.camera.frame(rect).intersects(&canvas)
    }

    /// Sees to the screens that came into view without a picture. None is laid out while the
    /// map moves.
    pub(super) fn draw_waiting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rect_at = self.card_rects();
        let mut in_view: Vec<_> = self
            .shown()
            .filter(|(position, _)| self.in_view(rect_at(*position), window))
            .map(|(_, card)| card)
            .collect();
        in_view.sort_by_key(|card| Some(*card) != self.selected);
        self.archive.show(in_view);
        if !self.map_rests(cx) {
            return;
        }
        // A layout takes long, so whoever waits sees each screen before the next one is laid out.
        let may_lay_out = self.next_frame.may_lay_out();
        if may_lay_out {
            self.laying_out = self.archive.next_to_draw().is_some();
            self.lay_out_when_idle(window, cx);
        }
        if !self.laying_out && !self.live_awaited {
            self.read_next(&rect_at, window, cx);
        }
        // The exact pictures come first. The frame after them sees to what can wait.
        let has_time = !self.laying_out && may_lay_out;
        let reports = has_time && self.make_reports();
        // Only when nothing else is to be done, so that nobody waits for it.
        let leaves = has_time && !reports && self.tidy();
        // The end of a layout asks for a frame itself.
        if self.laying_out && !may_lay_out || reports || leaves {
            // What is asked for while a frame is made does not make another one.
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
    }

    /// Lays one waiting screen out in parts when nothing else is to do: what the server says
    /// about a save passes first. The next frame sees to the screen after it.
    fn lay_out_when_idle(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.laying_out || self.live_awaited || self.layout_due {
            return;
        }
        self.layout_due = true;
        cx.spawn_in(window, async move |view, cx| {
            loop {
                idle(cx).await;
                let drawing = view.update_in(cx, |view, window, cx| {
                    let drawing = view.lay_out_a_part(window);
                    if drawing != Drawing::Unfinished {
                        view.layout_due = false;
                        cx.notify();
                    }
                    drawing
                });
                if !matches!(drawing, Ok(Drawing::Unfinished)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Reads the model of a screen in view, or of one that a small movement brings into view.
    fn read_next(
        &mut self,
        rect_at: &impl Fn(usize) -> Rect,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = window.viewport_size();
        let around = Rect {
            origin: point(-page.width * 0.5, -page.height * 0.5),
            size: size(page.width * 2., page.height * 2.),
        };
        let near: Vec<_> = self
            .shown()
            .filter(|(position, _)| self.camera.frame(rect_at(*position)).intersects(&around))
            .map(|(_, card)| card)
            .collect();
        let Some(reading) = self.archive.read_next(&near) else {
            return;
        };
        cx.spawn_in(window, async move |view, cx| {
            let reading = reading.await;
            let _ = view.update_in(cx, |view, _, cx| {
                view.archive.take_in(reading);
                cx.notify();
            });
        })
        .detach();
    }

    fn lay_out_a_part(&mut self, window: &Window) -> Drawing {
        if !self.rest.rests() || self.live_awaited {
            return Drawing::Nothing;
        }
        self.archive.draw_next(&self.env, &window.into(), a_while())
    }

    /// Frees what drawing a screen left behind. Whether there is more of it.
    fn tidy(&self) -> bool {
        let began = web_time::Instant::now();
        crate::free_left(|| began.elapsed() >= FOR_LATER)
    }

    /// Goes on with the reports that somebody asked for: of the screen that the inspector shows,
    /// or of all drawn ones. Whether any is left to make.
    fn make_reports(&mut self) -> bool {
        let cards = self.asked_reports();
        let began = web_time::Instant::now();
        self.archive
            .go_on_with_reports(&cards, || began.elapsed() >= FOR_LATER)
    }

    /// Without a selected element the inspector shows the outermost one, which has issues too.
    fn asked_reports(&self) -> Vec<usize> {
        if self.all_reports {
            return self.shown().map(|(_, card)| card).collect();
        }
        let inspects = self.inspecting() && self.tab == super::InspectorTab::Inspect;
        self.selected.filter(|_| inspects).into_iter().collect()
    }

    pub(super) fn paint(&self, window: &mut Window, cx: &mut App) {
        crate::raster::release(window);
        let colors = Palette::new(self.dark());
        let mut rects = vec![None; self.archive.cards.len()];
        let rect_at = self.card_rects();
        for (pos, id) in self.shown() {
            rects[id] = Some(rect_at(pos));
        }
        let mut painted = Painted::default();
        // A saved picture that is on its way does not wait for such a long frame.
        if self.laying_out && !self.live_awaited && self.rest.rests() {
            painted.pace = crate::Pace::with_time(BETWEEN_LAYOUTS);
        }
        let canvas = Rect {
            origin: point(px(0.), px(0.)),
            size: window.viewport_size(),
        };
        window.with_content_mask(Some(ContentMask { bounds: canvas }), |window| {
            self.paint_dots(canvas, window);
            let ends = self.archive.ends();
            for &(a, b) in self.archive.edges.iter().chain(&ends) {
                if let (Some(from), Some(to)) = (rects[a], rects[b]) {
                    let (from, to) = (self.camera.frame(from), self.camera.frame(to));
                    edge::paint(from, to, colors.link, window);
                }
            }
            for (i, rect) in rects.iter().enumerate() {
                if let Some(rect) = *rect
                    && self.in_view(rect, window)
                {
                    self.paint_screen(i, rect, &mut painted, window, cx);
                    if self.archive.cards[i].frame.is_err() || painted.pace.inexact() > 0 {
                        painted.pending_card.get_or_insert(i);
                    }
                } else {
                    self.live.painted(self.archive.cards[i].id(), Seen::Nothing);
                }
            }
            // A screen that waits to be seen needs the memory more.
            if painted.waiting == 0 && self.archive.has_room_to_spare() {
                self.prepare_to_move(&rects, &mut painted, window, cx);
            }
        });
        let pace = &painted.pace;
        if (self.next_frame).follows(pace.inexact(), pace.needs_frame()) {
            window.request_animation_frame();
        }
        let selected = self.selected.and_then(|i| rects[i]);
        (self.status)(self.status_report(&painted, selected, window));
        crate::raster::forward(cx);
    }

    fn prepare_to_move(
        &self,
        rects: &[Option<Rect>],
        painted: &mut Painted,
        window: &mut Window,
        cx: &mut App,
    ) {
        for (i, (card, rect)) in self.archive.cards.iter().zip(rects).enumerate() {
            if let (Some(rect), Ok(frame)) = (*rect, &card.frame)
                && self.in_view(rect, window)
            {
                frame.prepare_to_move(rect, &mut painted.pace, window, cx);
                if painted.pace.needs_frame() {
                    painted.pending_card.get_or_insert(i);
                }
            }
        }
    }

    fn paint_dots(&self, canvas: Rect, window: &mut Window) {
        let dot = rgb(if self.dark() { 0x404040 } else { 0xcecece });
        let step = 20.;
        let mut y = f32::from(self.camera.origin.y).rem_euclid(step);
        while y < f32::from(canvas.size.height) {
            let mut x = f32::from(self.camera.origin.x).rem_euclid(step);
            while x < f32::from(canvas.size.width) {
                window.paint_quad(fill(
                    Rect {
                        origin: point(px(x.floor()), px(y.floor())),
                        size: size(px(1.4), px(1.4)),
                    },
                    dot,
                ));
                x += step;
            }
            y += step;
        }
    }

    fn paint_screen(
        &self,
        i: usize,
        rect: Rect,
        painted: &mut Painted,
        window: &mut Window,
        cx: &mut App,
    ) {
        let colors = Palette::new(self.dark());
        let card = &self.archive.cards[i];
        let shell = self.camera.frame(rect);
        self.paint_shell(shell, rect, self.selected == Some(i), window);
        match &card.frame {
            Ok(frame) => {
                window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
                    self.paint_frame(i, frame, rect, painted, window, cx);
                });
            }
            Err(err) => {
                self.live.painted(card.id(), Seen::Nothing);
                // One that came later waits for the server, and there is nothing here to draw.
                if card.waits || err == WAITING {
                    painted.waiting += 1;
                } else {
                    painted.unrenderable += 1;
                }
                window.paint_quad(fill(rect, rgb(colors.muted)));
                window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
                    placeholder_label(missing_label(err), rect, colors.text, window, cx);
                });
            }
        }
        self.paint_badges(card, rect, &colors, window);
        let labels = card_labels(self.live.notice(card.id()), rect, shell);
        if let Some(message) = &labels.banner {
            window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
                notice(message, rect, &colors, window, cx);
            });
        }
        if let Some(label) = self.screen_label(card, rect, labels.unstyled) {
            window.with_content_mask(
                Some(ContentMask {
                    bounds: labels.strip,
                }),
                |window| caption(&label, rect, colors.text, window, cx),
            );
        }
    }

    /// The shadow, surface and border around a screen.
    fn paint_shell(&self, shell: Rect, rect: Rect, active: bool, window: &mut Window) {
        let colors = Palette::new(self.dark());
        let border = if active { colors.accent } else { colors.border };
        let radius = (rect.size.width * 0.05).min(px(9.));
        window.paint_drop_shadows(
            shell,
            radius.into(),
            &[BoxShadow {
                color: rgba(if self.dark() { 0x00000050 } else { 0x0000001c }).into(),
                offset: point(px(0.), px(4.)),
                blur_radius: px(10.),
                spread_radius: px(0.),
                inset: false,
            }],
        );
        let surface = if self.dark() {
            0x313131
        } else {
            colors.surface
        };
        window.paint_quad(
            fill(shell, rgb(surface))
                .corner_radii(radius)
                .border_widths(px(if active { 2. } else { 1. }))
                .border_color(rgb(border)),
        );
    }

    fn paint_frame(
        &self,
        i: usize,
        frame: &Frame,
        rect: Rect,
        painted: &mut Painted,
        window: &mut Window,
        cx: &mut App,
    ) {
        painted.screens += 1;
        if let Some(report) = frame.known_report() {
            painted.reported += 1;
            painted.unresolved += report.unresolved.len();
            painted.unrenderable += report.unrenderable.len();
        }
        window.paint_quad(fill(rect, crate::hsla(frame.background)));
        let zoom = self.camera.zoom;
        let pace = &mut painted.pace;
        let (inexact, blank) = (pace.inexact(), pace.blank());
        let failures = frame.paint_on_map(rect.origin, zoom, pace, window, cx);
        let shows = pace.blank() == blank;
        let card = &self.archive.cards[i];
        let seen = match (shows, card.is_outdated) {
            (false, _) => Seen::Nothing,
            (true, true) => Seen::Outdated,
            (true, false) if pace.inexact() == inexact => Seen::Whole,
            (true, false) => Seen::Part,
        };
        self.live.painted(card.id(), seen);
        // Paint the static report cannot know about, such as an effect
        // group the CPU raster refused, counts for the card too.
        painted.unrenderable += failures.len();
        self.paint_failures
            .borrow_mut()
            .insert((self.generation, i), failures);
        if self.selected == Some(i)
            && let Some(id) = &self.node
            && let Some(corners) =
                painted_corners(&frame.context.scrolled_root(&frame.layout.tree.root), id)
        {
            let mut line = PathBuilder::stroke(px(1.));
            let corners = corners
                .map(|(x, y)| rect.origin + point(px(x as f32), px(y as f32)) * self.camera.zoom);
            line.add_polygon(&corners, true);
            if let Ok(path) = line.build() {
                window.paint_path(path, rgb(Palette::new(self.dark()).accent));
            }
        }
    }

    fn paint_badges(&self, card: &Card, rect: Rect, colors: &Palette, window: &mut Window) {
        // Diff status indicator badge at the top-right corner of the card.
        if let Some(diff) = &self.archive.diff
            && let Some(kind) = diff.kind_for_route(&card.route)
        {
            let dot = px(8.);
            let badge = Rect {
                origin: point(rect.right() - dot - px(4.), rect.top() + px(4.)),
                size: size(dot, dot),
            };
            window.paint_quad(fill(badge, rgb(colors.diff_color(kind))));
        }

        // Open review comment indicator next to diff pip.
        let open_for_card = self
            .archive
            .comments
            .for_route(&card.route)
            .iter()
            .any(|c| c.status == super::evidence::CommentStatus::Open);
        if open_for_card {
            let dot = px(8.);
            let badge = Rect {
                origin: point(rect.right() - dot * 2. - px(8.), rect.top() + px(4.)),
                size: size(dot, dot),
            };
            window.paint_quad(fill(badge, rgb(colors.info)));
        }
    }

    /// The caption under a screen; none where it would not be readable.
    fn screen_label(&self, card: &Card, rect: Rect, unstyled: bool) -> Option<String> {
        let text = match &card.frame {
            Err(err) => missing_label(err),
            Ok(_) => &card.route,
        };
        let short = text
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(text);
        let max = (f32::from(rect.size.width) / 7.) as usize;
        let label = if text.chars().count() <= max {
            text
        } else {
            short
        };
        if max < 3 || self.camera.label_band < 23. || rect.size.width < px(38.) {
            return None;
        }
        if unstyled {
            return Some(unstyled_caption(label, max));
        }
        // A card without a picture shows no data and no other page.
        Some(if card.frame.is_ok() {
            caption_text(label, &Beside::of(card), max)
        } else {
            cut(label, max)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{LiveNotice, Rect, card_labels, point, px, shortened, size, unstyled_caption};
    use crate::viewer::camera::Camera;

    #[test]
    fn missing_build_stays_below_the_source_inside_the_card_shell() {
        let reason = "node_modules/a/very/long/path/index.css needs a build";
        let message = LiveNotice::Unstyled(vec![reason.to_owned()]);
        for (width, height) in [(316., 684.), (374., 810.), (88., 190.)] {
            let camera = Camera {
                label_band: 32.,
                pitch: width * 1.32,
                ..Camera::default()
            };
            let rect = Rect {
                origin: point(px(37.), px(68.)),
                size: size(px(width), px(height)),
            };
            let shell = camera.frame(rect);
            let labels = card_labels(Some(message.clone()), rect, shell);
            assert!(labels.banner.is_none() && labels.unstyled);
            let strip = labels.strip;
            assert!(strip.top() >= rect.bottom());
            assert!(strip.bottom() <= shell.bottom());
            assert!(strip.size.height >= px(19.));
            let max = (width / 7.) as usize;
            let text = unstyled_caption("/settings/account", max);
            assert!(text.contains("build") && text.chars().count() <= max);
            assert!(!text.contains("node_modules"));
            if width >= 316. {
                assert_eq!(text, "/settings/account · No styles · build needed");
            }
        }
    }

    #[test]
    fn a_reason_ends_in_an_ellipsis_inside_its_card() {
        let wide = |text: &str| text.chars().count() as f32 * 7.;
        let reason = "unverified · not-rendered";
        assert_eq!(shortened(reason, 200., wide), reason);
        assert_eq!(shortened(reason, 90., wide), "unverified…");
        assert_eq!(shortened(reason, 3., wide), "");
        for width in 0..200 {
            assert!(wide(&shortened(reason, width as f32, wide)) <= width as f32);
        }
    }
}
