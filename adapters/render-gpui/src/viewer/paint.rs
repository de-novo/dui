//! Paints the map: the screens, their links, badges and captions.

use super::{
    Pos, Rect, Viewer,
    archive::{Card, Drawing, Frame, NO_ROOM, REMOVED, UNREAD, WAITING},
    caption::{Beside, caption_text, cut},
    edge,
    links::{outline, outset},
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
    /// Keep the first report with a missing rendering capability for this paint only.
    pub(super) first_unsupported: Option<std::rc::Rc<crate::RenderReport>>,
    /// What the frame has still time for.
    pub(super) pace: crate::Pace,
}

/// What stands in place of a screen that has no frame.
fn missing_label(error: &str) -> &'static str {
    if error == WAITING {
        WAITING
    } else if error == UNREAD {
        UNREAD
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

/// The removed card still identifies the route the viewer selected.
/// Its picture already explains why the route is no longer available.
fn missing_caption<'a>(error: &str, route: &'a str) -> &'a str {
    if error == REMOVED && !route.is_empty() {
        route
    } else {
        missing_label(error)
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

/// The place on the window of a point of the screen that is painted at `origin`.
pub(super) fn on_map((x, y): (f64, f64), origin: Pos, zoom: f32) -> Pos {
    origin + point(px(x as f32), px(y as f32)) * zoom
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

fn caption(text: &str, rect: Rect, ink: u32, window: &mut Window, cx: &mut App) {
    let line = label_line(text, 12., ink, window);
    let origin = point(rect.center().x - line.width * 0.5, rect.bottom() + px(3.));
    let _ = line.paint(origin, px(16.), TextAlign::Left, None, window, cx);
}

const NOTICE_LINE: f32 = 18.;
const NOTICE_EDGE: f32 = 8.;

/// Lines over the top of a screen whose picture is not what the source says, or over its bottom.
fn notice(
    lines: &[String],
    rect: Rect,
    low: bool,
    colors: &Palette,
    window: &mut Window,
    cx: &mut App,
) {
    let width = f32::from(rect.size.width) - 2. * NOTICE_EDGE;
    if lines.is_empty() {
        return;
    }
    let height = px(notice_height(lines.len()));
    let down = rect.size.height - height;
    let place = point(px(0.), if low { down.max(px(0.)) } else { px(0.) });
    let band = Rect {
        origin: rect.origin + place,
        size: size(rect.size.width, height),
    };
    window.paint_quad(fill(band, rgb(colors.surface)));
    let mark = Rect {
        origin: band.origin,
        size: size(px(3.), height),
    };
    window.paint_quad(fill(mark, rgb(colors.removed)));
    for (row, text) in lines.iter().enumerate() {
        let text = shortened(text, width, |text| {
            f32::from(label_line(text, 12., colors.text, window).width)
        });
        let line = label_line(&text, 12., colors.text, window);
        let origin = band.origin
            + point(
                px(NOTICE_EDGE),
                px(NOTICE_EDGE * 0.5 + NOTICE_LINE * row as f32),
            );
        let _ = line.paint(origin, px(NOTICE_LINE), TextAlign::Left, None, window, cx);
    }
}

/// Whether a card is wide enough for the lines of its notice.
fn has_room_for_notice(rect: Rect) -> bool {
    f32::from(rect.size.width) - 2. * NOTICE_EDGE >= 80.
}

const SHORT_EDGE: f32 = 3.;

/// The size of the letters that makes `text` fit into `width`, when that can still be read.
/// `at_twelve` is how wide it is with letters of 12 pixels.
fn short_notice_size(width: f32, at_twelve: f32) -> Option<f32> {
    let size = 12. * (width - 3. * SHORT_EDGE) / at_twelve;
    (size >= 6.).then(|| size.min(12.))
}

/// The first of `words` that fits into `width`, with the size of its letters.
fn fitting(width: f32, words: [&str; 2], at_twelve: impl Fn(&str) -> f32) -> Option<(&str, f32)> {
    let mut sizes = words
        .into_iter()
        .map(|text| (text, short_notice_size(width, at_twelve(text))));
    sizes.find_map(|(text, size)| Some((text, size?)))
}

/// The one short line over a card that has no room for more.
fn short_notice(words: [&str; 2], rect: Rect, colors: &Palette, window: &mut Window, cx: &mut App) {
    let found = fitting(f32::from(rect.size.width), words, |text| {
        f32::from(label_line(text, 12., colors.text, window).width)
    });
    let letters = found.map(|(_, letters)| letters);
    let height = letters.unwrap_or(4.) * 1.5;
    let band = Rect {
        origin: rect.origin,
        size: size(rect.size.width, px(height)),
    };
    let mark = Rect {
        origin: band.origin,
        size: size(
            letters.map_or(rect.size.width, |_| px(SHORT_EDGE)),
            px(height),
        ),
    };
    window.paint_quad(fill(band, rgb(colors.surface)));
    window.paint_quad(fill(mark, rgb(colors.removed)));
    if let Some((text, letters)) = found {
        let line = label_line(text, letters, colors.text, window);
        let origin = band.origin + point(px(2. * SHORT_EDGE), px(0.));
        let _ = line.paint(origin, px(height), TextAlign::Left, None, window, cx);
    }
}

fn notice_height(lines: usize) -> f32 {
    NOTICE_LINE * lines as f32 + NOTICE_EDGE
}

fn placeholder_label(text: &str, rect: Rect, ink: u32, window: &mut Window, cx: &mut App) {
    if rect.size.height < px(28.) {
        return;
    }
    let width = f32::from(rect.size.width);
    let (text, size) = if width >= 48. {
        let size = (width * 0.08).clamp(9., 13.);
        let text = shortened(text, width - 8., |text| {
            f32::from(label_line(text, size, ink, window).width)
        });
        (text, size)
    } else if text == WAITING {
        let at_twelve = |text: &str| f32::from(label_line(text, 12., ink, window).width);
        let Some((text, size)) = fitting(width, [text, "Waiting"], at_twelve) else {
            return;
        };
        (text.to_owned(), size)
    } else {
        return;
    };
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
        crate::begin_frame(window);
        crate::shared::downsample::on_map(self.rest.rests());
        let colors = Palette::new(self.dark());
        let mut rects = vec![None; self.archive.cards.len()];
        let rect_at = self.card_rects();
        for (pos, id) in self.shown() {
            rects[id] = Some(rect_at(pos));
        }
        let mut painted = Painted::default();
        // A saved picture that is on its way does not wait for such a long frame.
        let began = web_time::Instant::now();
        if !self.live_awaited && self.rest.rests() {
            painted.pace = if self.laying_out {
                crate::Pace::with_time(BETWEEN_LAYOUTS)
            } else {
                crate::Pace::with_least(self.next_frame.time(began))
            };
        }
        let canvas = Rect {
            origin: point(px(0.), px(0.)),
            size: window.viewport_size(),
        };
        window.with_content_mask(Some(ContentMask { bounds: canvas }), |window| {
            self.paint_dots(canvas, window);
            let frames = |(a, b): (usize, usize)| {
                let (from, to) = (rects[a]?, rects[b]?);
                Some((self.camera.frame(from), self.camera.frame(to)))
            };
            // The visits of a replay follow each other because a run went there, and so do the
            // screens where another one ended and where a step of its replay led. The other links
            // are only in the source.
            let mut followed = Vec::new();
            if self.archive.is_replay() {
                followed.extend(self.archive.edges.iter().copied());
            } else {
                let mut links = edge::Unfollowed::default();
                for (from, to) in self.archive.edges.iter().copied().filter_map(frames) {
                    links.add(from, to);
                }
                links.paint(self.camera.origin, canvas, colors.link, window);
            }
            let left = self.archive.cards.iter().enumerate();
            let left = left.filter(|(_, card)| card.links().has_departures());
            let left = left.flat_map(|(i, card)| {
                let went = card.links().went_to(card.id(), &self.screens(i));
                went.into_iter().map(move |to| (i, to))
            });
            followed.extend(self.archive.ends().into_iter().chain(left));
            for (from, to) in followed.into_iter().filter_map(frames) {
                edge::paint(from, to, colors.link, window);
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
                    self.live.painted(self.archive.cards[i].id(), None);
                }
            }
            // A screen that waits to be seen needs the memory more.
            if painted.waiting == 0 && self.archive.has_room_to_spare() {
                self.prepare_to_move(&rects, &mut painted, window, cx);
            }
        });
        let pace = &painted.pace;
        if (self.next_frame).follows(began, pace.inexact(), pace.needs_frame()) {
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
                    if self.live.waits_to_be_drawn(card.id()) {
                        window.paint_quad(fill(rect, rgb(colors.muted)));
                        placeholder_label(WAITING, rect, colors.text, window, cx);
                    }
                });
            }
            Err(err) => {
                self.live.painted(card.id(), None);
                // One that came later waits for the server, and there is nothing here to draw.
                if card.waits || err == WAITING {
                    painted.waiting += 1;
                } else {
                    painted.unrenderable += 1;
                }
                window.paint_quad(fill(rect, rgb(colors.muted)));
                window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
                    let label = missing_label(self.archive.reason_shown(i, err));
                    placeholder_label(label, rect, colors.text, window, cx);
                });
            }
        }
        self.paint_badges(card, rect, &colors, window);
        let has_room = has_room_for_notice(rect);
        if !has_room && let Some(words) = self.short_notice(card) {
            window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
                short_notice(words, rect, &colors, window, cx);
            });
        }
        let words = self.live_notice(card);
        if has_room && !words.is_empty() {
            // The links of a page are mostly at its top. The chosen one is always in sight.
            let selected = self.selected == Some(i);
            let prefers_low = selected && !self.link_is_low();
            let frame = card.frame.as_ref().ok();
            let frame = frame.filter(|_| !(selected && self.travel.link.is_some()));
            let place = frame.map(|frame| {
                let zoom = f64::from(self.camera.zoom);
                let height = f64::from(f32::from(rect.size.height)) / zoom;
                frame.words_place(prefers_low, height, words.len(), |lines| {
                    let room = f64::from(notice_height(lines)) / zoom;
                    (room, room)
                })
            });
            let low = place.map_or(prefers_low, |place| place.low);
            let words = &words[..place.map_or(words.len(), |place| place.lines)];
            window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
                notice(words, rect, low, &colors, window, cx);
            });
        }
        if let Some(label) = self.screen_label(card, rect) {
            window.with_content_mask(Some(ContentMask { bounds: shell }), |window| {
                caption(&label, rect, colors.text, window, cx)
            });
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
            if !report.unrenderable.is_empty() {
                painted.first_unsupported.get_or_insert(report);
            }
        }
        window.paint_quad(fill(rect, crate::hsla(frame.background)));
        let zoom = self.camera.zoom;
        let pace = &mut painted.pace;
        let (inexact, blank) = (pace.inexact(), pace.blank());
        let failures = frame.paint_on_map(rect.origin, zoom, pace, window, cx);
        let shows = pace.blank() == blank;
        if shows {
            self.archive.preview_presented(i);
        }
        let id = self.archive.cards[i].id();
        if shows {
            self.live.painted(id, Some(pace.inexact() == inexact));
        } else {
            self.live.stands_blank(id);
        }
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
            let corners = corners.map(|corner| on_map(corner, rect.origin, self.camera.zoom));
            line.add_polygon(&corners, true);
            if let Ok(path) = line.build() {
                window.paint_path(path, rgb(Palette::new(self.dark()).accent));
            }
        }
        if self.selected == Some(i) {
            self.outline_links(frame, rect.origin, window);
        }
    }

    /// A line around the link under the pointer and a heavier one around the chosen link. The
    /// lighter line under them keeps them apart from any page.
    fn outline_links(&self, frame: &Frame, origin: Pos, window: &mut Window) {
        let colors = Palette::new(self.dark());
        for (link, width) in [(&self.travel.hovered, 1.), (&self.travel.link, 2.)] {
            for corners in link.iter().flat_map(|link| outline(frame, link)) {
                let corners = corners.map(|corner| on_map(corner, origin, self.camera.zoom));
                let corners = outset(corners);
                for (width, color) in [(width + 2., colors.surface), (width, colors.text)] {
                    let mut line = PathBuilder::stroke(px(width));
                    line.add_polygon(&corners, true);
                    if let Ok(path) = line.build() {
                        window.paint_path(path, rgb(color));
                    }
                }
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
    fn screen_label(&self, card: &Card, rect: Rect) -> Option<String> {
        let text = match &card.frame {
            Err(err) => missing_caption(err, &card.route),
            Ok(_) if self.archive.is_replay() => card
                .name
                .split_once(" · ")
                .map_or(&*card.name, |(_, visit)| visit),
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
    use super::{
        REMOVED, WAITING, fitting, missing_caption, missing_label, short_notice_size, shortened,
    };

    #[test]
    fn the_removal_notice_keeps_the_selected_address_in_the_caption() {
        assert_eq!(missing_label(REMOVED), REMOVED);
        assert_eq!(missing_caption(REMOVED, "/library"), "/library");
        assert_eq!(missing_caption(REMOVED, ""), REMOVED);
        assert_eq!(missing_caption(WAITING, "/library"), WAITING);
    }

    #[test]
    fn a_short_notice_fits_its_card_down_to_letters_that_can_be_read() {
        assert_eq!(short_notice_size(90., 50.), Some(12.));
        let small = short_notice_size(35., 50.).expect("letters");
        assert!((6.0..7.0).contains(&small), "{small}");
        assert!(small / 12. * 50. + 9. <= 35.01);
        assert_eq!(short_notice_size(30., 50.), None);
    }

    #[test]
    fn a_card_of_a_narrow_window_says_the_shorter_words_when_only_they_fit() {
        let wide = |text: &str| text.chars().count() as f32 * 6.;
        let words = ["Saved preview", "Preview"];
        let said = |width| fitting(width, words, wide).map(|(text, _)| text);
        assert_eq!(said(88.), Some("Saved preview"));
        assert_eq!(
            said(38.),
            Some("Preview"),
            "the map of 32 screens at 390 pixels"
        );
        assert_eq!(said(20.), None);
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
