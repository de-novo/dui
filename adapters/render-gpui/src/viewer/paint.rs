//! Paints the map: the screens, their links, badges and captions.

use super::{
    Rect, Viewer,
    archive::{Card, DataMark, Frame, NO_ROOM, WAITING},
    edge,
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

fn caption(text: &str, rect: Rect, ink: u32, window: &mut Window, cx: &mut App) {
    let line = label_line(text, 12., ink, window);
    let origin = point(rect.center().x - line.width * 0.5, rect.bottom() + px(3.));
    let _ = line.paint(origin, px(16.), TextAlign::Left, None, window, cx);
}

/// Lines over the top of a screen whose picture is not what the source says.
fn notice(lines: &[String], rect: Rect, colors: &Palette, window: &mut Window, cx: &mut App) {
    const LINE: f32 = 18.;
    const EDGE: f32 = 8.;
    let width = f32::from(rect.size.width) - 2. * EDGE;
    if lines.is_empty() || width < 80. {
        return;
    }
    let height = px(LINE * lines.len() as f32 + EDGE);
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
    for (row, text) in lines.iter().enumerate() {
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

    /// Draws one of the screens that came into view without a picture; another frame draws the
    /// next one, so that the map stays usable meanwhile. None is drawn while the map moves.
    pub(super) fn draw_waiting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rect_at = self.card_rects();
        let mut in_view: Vec<_> = self
            .visible
            .iter()
            .enumerate()
            .filter(|(position, _)| self.in_view(rect_at(*position), window))
            .map(|(_, &card)| card)
            .collect();
        in_view.sort_by_key(|card| Some(*card) != self.selected);
        self.archive.show(in_view);
        let rests = self.map_rests(cx);
        // A layout takes long, so whoever waits sees each screen before the next one is laid out.
        if rests && self.pictures_ready.get() {
            self.laying_out = self.archive.draw_next(&self.env, &(&*window).into());
        }
        if rests && !self.laying_out {
            self.read_next(&rect_at, window, cx);
        }
        let reports = rests && !self.laying_out && self.make_reports();
        // Only when nothing else is to be done, so that nobody waits for it.
        let leaves = rests && !self.laying_out && !reports && self.tidy();
        if rests && self.laying_out || reports || leaves {
            // What is asked for while a frame is made does not make another one.
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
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
            .visible
            .iter()
            .enumerate()
            .filter(|(position, _)| self.camera.frame(rect_at(*position)).intersects(&around))
            .map(|(_, &card)| card)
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
            return self.visible.clone();
        }
        let inspects = self.inspecting() && self.tab == super::InspectorTab::Inspect;
        self.selected.filter(|_| inspects).into_iter().collect()
    }

    pub(super) fn paint(&self, window: &mut Window, cx: &mut App) {
        crate::raster::release(window);
        let colors = Palette::new(self.dark());
        let mut rects = vec![None; self.archive.cards.len()];
        let rect_at = self.card_rects();
        for (pos, &id) in self.visible.iter().enumerate() {
            rects[id] = Some(rect_at(pos));
        }
        let mut painted = Painted::default();
        if self.laying_out && self.rest.rests() {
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
                }
            }
            // A screen that waits to be seen needs the memory more.
            if painted.waiting == 0 && self.archive.has_room_to_spare() {
                self.prepare_to_move(&rects, &mut painted.pace, window, cx);
            }
        });
        // Before this frame no screen was looked for that waits, because the pictures were not
        // ready. When they are now, another frame looks for it; nobody else may ask for one.
        let ready = painted.pace.inexact() == 0;
        let became_ready = ready && !self.pictures_ready.replace(ready);
        if painted.pace.needs_frame() || became_ready {
            window.request_animation_frame();
        }
        let selected = self.selected.and_then(|i| rects[i]);
        (self.status)(self.status_report(&painted, selected, window));
        crate::raster::forward(cx);
    }

    fn prepare_to_move(
        &self,
        rects: &[Option<Rect>],
        pace: &mut crate::Pace,
        window: &mut Window,
        cx: &mut App,
    ) {
        for (card, rect) in self.archive.cards.iter().zip(rects) {
            if let (Some(rect), Ok(frame)) = (*rect, &card.frame)
                && self.in_view(rect, window)
            {
                frame.prepare_to_move(rect, pace, window, cx);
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
                if card.waits {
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
        window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
            notice(&self.live_notice(card), rect, &colors, window, cx);
        });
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
        }
        window.paint_quad(fill(rect, crate::hsla(frame.background)));
        let zoom = self.camera.zoom;
        let failures = frame.paint_on_map(rect.origin, zoom, &mut painted.pace, window, cx);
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
    fn screen_label(&self, card: &Card, rect: Rect) -> Option<String> {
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
        // A card without a picture shows no data and no other page.
        Some(if card.frame.is_ok() {
            caption_text(label, card.ends_at(), card.data_mark(), max)
        } else {
            cut(label, max)
        })
    }
}

/// The caption of a card with a picture: its name, where the application went, and where the data
/// is from. A card that ends elsewhere keeps its own name first, so that the two stay apart.
fn caption_text(name: &str, ends_at: Option<&str>, data: Option<DataMark>, max: usize) -> String {
    let whole = captioned(name, &marks(ends_at, data), max);
    match ends_at.filter(|_| data.is_none()) {
        Some(route) if !whole.starts_with(name) || whole.contains('…') => {
            cut(&format!("{name} → {route}"), max)
        }
        _ => whole,
    }
}

/// What a caption says beside the name, from the fullest wording to the shortest.
fn marks(ends_at: Option<&str>, data: Option<DataMark>) -> Vec<String> {
    let end = ends_at.map(|route| format!("ends at {route}"));
    let data = data.map_or(&[][..], DataMark::words);
    let with_data = data.iter().map(|words| match &end {
        Some(end) => format!("{end} · {words}"),
        None => (*words).to_owned(),
    });
    // Where a picture is from matters most when there is no room for both.
    let shortest = data.last().filter(|_| end.is_some());
    let shortest = shortest.map(|words| (*words).to_owned());
    let mut marks: Vec<String> = with_data.chain(shortest).collect();
    if marks.is_empty() {
        marks.extend(end);
    }
    marks
}

/// The least of a name that a caption keeps beside a mark.
const LEAST_NAME: usize = 3;

/// A caption of at most `max` characters. The mark stays when the name does not fit.
fn captioned(name: &str, marks: &[String], max: usize) -> String {
    let beside = marks.iter().find_map(|words| {
        let room = max.checked_sub(words.chars().count() + 3)?;
        (room >= LEAST_NAME).then(|| format!("{} · {words}", cut(name, room)))
    });
    beside.unwrap_or_else(|| cut(marks.last().map_or(name, String::as_str), max))
}

fn cut(text: &str, max: usize) -> String {
    if text.chars().count() > max {
        format!("{}…", text.chars().take(max - 1).collect::<String>())
    } else {
        text.into()
    }
}

#[cfg(test)]
mod tests {
    use super::{caption_text, shortened};
    use crate::viewer::archive::DataMark;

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
    #[test]
    fn a_caption_says_that_data_is_mocked_at_every_width() {
        let captioned = |name, data, max| caption_text(name, None, data, max);
        let mocked = Some(DataMark::Mocked);
        assert_eq!(captioned("/orders", None, 40), "/orders");
        assert_eq!(captioned("/orders", mocked, 40), "/orders · mock data");
        assert_eq!(captioned("/orders", mocked, 16), "/or… · mock data");
        assert_eq!(captioned("/orders", mocked, 10), "mock data");
        let own = Some(DataMark::OwnSignIn);
        let full = "/orders · signed in by the app's own form";
        assert_eq!(captioned("/orders", own, 41), full);
        assert_eq!(captioned("/orders", own, 21), "/orders · own sign-in");
        assert_eq!(captioned("/orders", own, 12), "own sign-in");
        for max in 3..60 {
            for mark in [None, mocked, own] {
                assert!(captioned("/orders/archive", mark, max).chars().count() <= max);
            }
        }
    }

    #[test]
    fn a_caption_says_where_the_application_went() {
        let caption = |data, max| caption_text("/start", Some("/home"), data, max);
        assert_eq!(caption(None, 40), "/start · ends at /home");
        assert_eq!(caption(None, 16), "/start → /home");
        assert_eq!(caption(None, 11), "/start → /…");
        assert_eq!(caption(None, 4), "/st…");
        let own = Some(DataMark::OwnSignIn);
        assert_eq!(caption(own, 40), "/start · ends at /home · own sign-in");
        assert_eq!(caption(own, 23), "/start · own sign-in");
    }
}
