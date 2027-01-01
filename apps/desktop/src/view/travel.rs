//! Follows the links on the selected screen, and goes back. Where a link leads is what the map
//! viewer says too ([`dui_render_gpui::viewer::links`]).
use super::DuiDesktopView;
use crate::{
    model_card::{CardModel, PaintedCard},
    options::ViewMode,
    store::{RunItem, ScreenItem},
    tokens::Palette,
};
use dui_render_gpui::viewer::links::{
    Destination, History, Link, Screens, SeenDeparture, outline, outset, under,
};
use gpui_kit::{
    Bounds, ClickEvent, Context, Div, MouseMoveEvent, PathBuilder, Pixels, Point, ScrollHandle,
    Stateful, Window, canvas, div, point, prelude::*, px,
};
use std::{
    cell::Cell,
    rc::{Rc, Weak},
};

/// A screen as somebody left it.
struct Stop {
    screen: String,
    chosen: Option<String>,
    width: u32,
    full: bool,
    scroll: Point<Pixels>,
    camera: (f32, f32, f32, bool),
    /// What the camera depends on.
    room: (f32, f32, bool),
}

/// What the view knows about the links of the selected screen.
#[derive(Default)]
pub(super) struct Travel {
    /// The link that the keyboard or a click chose.
    chosen: Option<String>,
    /// The link under the pointer.
    hovered: Option<String>,
    /// Whether a click on a link only chooses it.
    inspects: bool,
    /// Whether the inspector of a narrow window leaves the map to the links, so that a move is
    /// seen.
    pub(super) uncovers_map: bool,
    history: History<Stop>,
    /// The card that this frame shows, and where the last one drew it.
    card: Option<Rc<PaintedCard>>,
    /// All links on a card, in the order of the page.
    on_page: Option<(Weak<PaintedCard>, Rc<[String]>)>,
    area: Rc<Cell<Bounds<Pixels>>>,
    /// The place of the 1:1 preview.
    pub(super) scroll: ScrollHandle,
}

impl Travel {
    pub(super) fn begin_frame(&mut self) {
        self.card = None;
    }

    /// Another screen is selected.
    pub(super) fn deselect(&mut self) {
        self.chosen = None;
        self.hovered = None;
    }

    /// Another run has other screens.
    pub(super) fn reset(&mut self) {
        self.deselect();
        self.uncovers_map = false;
        self.history.clear();
    }

    pub(super) fn steps(&self) -> (usize, usize) {
        self.history.len()
    }

    pub(super) fn inspects(&self) -> bool {
        self.inspects
    }

    pub(super) fn switch_click(&mut self) {
        self.inspects = !self.inspects;
    }
}

/// The outlines of links on a card, drawn over it.
fn paint_outlines(
    card: &PaintedCard,
    links: [(&Option<String>, f32); 2],
    bounds: Bounds<Pixels>,
    p: &Palette,
    window: &mut Window,
) {
    let scale = f32::from(bounds.size.width) / card.card.env.width.max(1.0);
    for (link, width) in links {
        for corners in link.iter().flat_map(|link| outline(&card.card, link)) {
            let corners = corners
                .map(|(x, y)| bounds.origin + point(px(x as f32 * scale), px(y as f32 * scale)));
            let corners = outset(corners);
            // The line under it keeps it apart from any page.
            for (width, color) in [(width + 2.0, p.background), (width, p.foreground)] {
                let mut line = PathBuilder::stroke(px(width));
                line.add_polygon(&corners, true);
                if let Ok(path) = line.build() {
                    window.paint_path(path, color);
                }
            }
        }
    }
}

impl DuiDesktopView {
    /// Takes the pointer over the selected screen and outlines its links. Nothing over another
    /// screen or over a captured picture.
    pub(super) fn link_layer(
        &mut self,
        run: &RunItem,
        screen: &ScreenItem,
        aspect: f32,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let selected = self.active_screen().is_some_and(|s| s.id == screen.id);
        if !selected || self.view_mode != ViewMode::Detail || self.show_capture_evidence {
            return None;
        }
        let width = self.card_viewport_width(screen);
        let height = ((width as f32) * aspect).round().max(1.0) as u32;
        let Ok(CardModel::Painted(card)) = self.model_card(run, screen, width, height) else {
            return None;
        };
        let known = self.travel.on_page.as_ref();
        if known.is_none_or(|(of, _)| !std::ptr::eq(of.as_ptr(), Rc::as_ptr(&card))) {
            let links = card.links.all(&card.card, &card.state).into();
            self.travel.on_page = Some((Rc::downgrade(&card), links));
        }
        self.travel.card = Some(card.clone());
        let hovered = self.travel.hovered.as_ref();
        let goes = !self.travel.inspects
            && hovered
                .and_then(|id| self.leads_to(id))
                .is_some_and(|link| goes(&link));
        let area = self.travel.area.clone();
        let links = (self.travel.hovered.clone(), self.travel.chosen.clone());
        let p = self.pal();
        let outlines = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                area.set(bounds);
                let links = [(&links.0, 1.0), (&links.1, 2.0)];
                paint_outlines(&card, links, bounds, &p, window);
            },
        );
        Some(
            div()
                .id("card-links")
                .absolute()
                .inset_0()
                .when(goes, |layer| layer.cursor_pointer())
                .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                    this.hover_link(Some(event.position), cx);
                }))
                .on_hover(cx.listener(|this, over: &bool, _, cx| {
                    if !over {
                        this.hover_link(None, cx);
                    }
                }))
                .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                    this.click_link(event.position(), event.modifiers().alt);
                    cx.notify();
                }))
                .child(outlines.size_full()),
        )
    }

    /// Where the element `id` of the selected screen leads.
    pub(super) fn leads_to(&self, id: &str) -> Option<Link> {
        let card = self.travel.card.as_ref()?;
        card.links
            .leads_to(&card.card, id, &self.known_screens(&card.state)?)
    }

    fn known_screens<'a>(&'a self, state: &'a str) -> Option<Screens<'a>> {
        let screens = self.active_run()?.screens.iter().enumerate();
        Some(Screens {
            all: screens
                .map(|(i, screen)| (i, screen.id.as_str(), screen.path.as_str()))
                .collect(),
            here: self.selected_screen,
            state,
        })
    }

    /// Where replays left the selected screen, in this state or another one.
    pub(super) fn departures(&self) -> Vec<SeenDeparture> {
        let Some(card) = &self.travel.card else {
            return Vec::new();
        };
        let Some(screens) = self.known_screens(&card.state) else {
            return Vec::new();
        };
        let departures = card.links.departures(&card.screen);
        departures.map(|one| one.seen(&screens)).collect()
    }

    fn link_under(&self, at: Point<Pixels>) -> Option<Link> {
        let card = &self.travel.card.as_ref()?.card;
        let area = self.travel.area.get();
        let scale = card.env.width / f32::from(area.size.width).max(1.0);
        self.leads_to(&under(card, (at - area.origin) * scale)?)
    }

    fn hover_link(&mut self, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        let link = at.and_then(|at| self.link_under(at));
        let link = link.map(|link| link.element);
        if self.travel.hovered != link {
            self.travel.hovered = link;
            cx.notify();
        }
    }

    fn click_link(&mut self, at: Point<Pixels>, inspect: bool) {
        let link = self.link_under(at);
        let follows = !inspect && !self.travel.inspects;
        self.travel.uncovers_map = follows && link.as_ref().is_some_and(goes);
        self.travel.chosen = link.map(|link| link.element);
        if follows {
            self.follow_link();
        }
    }

    /// Whether the card of the selected screen can be clicked for its links.
    pub(super) fn has_links(&self) -> bool {
        self.view_mode == ViewMode::Detail && self.travel.card.is_some()
    }

    /// Goes where a link leads, or only chooses it.
    pub(super) fn open_link(&mut self, link: String) {
        self.travel.chosen = Some(link);
        self.follow_link();
        self.travel.uncovers_map = true;
        self.show_link();
    }

    pub(super) fn links_on_page(&self) -> Rc<[String]> {
        let shown = self.travel.card.as_ref().and(self.travel.on_page.as_ref());
        shown.map(|(_, links)| links.clone()).unwrap_or_default()
    }

    pub(super) fn chosen_link(&self) -> Option<Link> {
        self.leads_to(self.travel.chosen.as_ref()?)
    }

    /// The link under the pointer, else the chosen one.
    pub(super) fn shown_link(&self) -> Option<Link> {
        let hovered = self.travel.hovered.as_ref();
        hovered
            .and_then(|id| self.leads_to(id))
            .or_else(|| self.chosen_link())
    }

    /// Goes where the chosen link leads. One that leads to no other screen only says so.
    pub(super) fn follow_link(&mut self) {
        if let Some(link) = self.chosen_link()
            && let Destination::Screen { screen, .. } = link.to
        {
            self.go_to(screen);
        }
    }

    /// Selects the screen that a link leads to and remembers where it was followed.
    pub(super) fn go_to(&mut self, screen: usize) {
        if screen == self.selected_screen {
            return;
        }
        if let Some(left) = self.stop() {
            self.travel.history.leave(left);
        }
        self.show_screen(screen);
        self.travel.uncovers_map = true;
        self.travel.scroll.set_offset(Point::default());
        self.show_card();
    }

    /// The map of a narrow window is too small to tell its screens apart. Fills the window with
    /// the selected one, and says whether the map changed.
    fn enlarge_card(&mut self) -> bool {
        const READABLE: f32 = 120.0;
        if !self.narrow() || self.full_1x_detail {
            return false;
        }
        let Some([left, top, right, _]) = self.card_sides(self.selected_screen) else {
            return false;
        };
        let width = right - left;
        if width >= READABLE {
            return false;
        }
        let room = self.viewport_w - self.rail_room() - 84.0;
        self.adjust_zoom_at(room / width.max(1.0), left, top);
        true
    }

    /// The map moves to the selected screen. The 1:1 preview shows it anyway.
    fn show_card(&mut self) {
        self.enlarge_card();
        if !self.full_1x_detail
            && let Some(sides) = self.card_sides(self.selected_screen)
        {
            self.bring_into_view(sides);
        }
    }

    /// Chooses the link `step` places after the chosen one and brings it into view.
    pub(super) fn step_link(&mut self, step: isize) {
        let links = self.links_on_page();
        if links.is_empty() {
            return;
        }
        let chosen = self.travel.chosen.as_ref();
        let chosen = chosen.and_then(|id| links.iter().position(|link| link == id));
        let count = links.len() as isize;
        let next = match chosen {
            Some(at) => (at as isize + step).rem_euclid(count),
            None if step < 0 => count - 1,
            None => 0,
        };
        self.travel.uncovers_map = true;
        self.travel.hovered = None;
        self.travel.chosen = Some(links[next as usize].clone());
        self.show_link();
    }

    /// Whether the chosen link is in the lower half of the selected screen.
    pub(super) fn link_is_low(&self) -> bool {
        let middle = f32::from(self.travel.area.get().center().y);
        self.link_sides()
            .is_some_and(|[_, top, _, bottom]| (top + bottom) / 2.0 > middle)
    }

    /// The left, top, right and bottom of the chosen link in the window.
    pub(super) fn link_sides(&self) -> Option<[f32; 4]> {
        let card = &self.travel.card.as_ref()?.card;
        let area = self.travel.area.get();
        let scale = f64::from(f32::from(area.size.width) / card.env.width.max(1.0));
        let parts = outline(card, self.travel.chosen.as_ref()?);
        let corners = parts.iter().flatten();
        let none = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let sides = corners.fold(none, |[left, top, right, bottom], &(x, y)| {
            [left.min(x), top.min(y), right.max(x), bottom.max(y)]
        });
        let (x, y) = (f32::from(area.origin.x), f32::from(area.origin.y));
        let at = |side: f64, origin: f32| origin + (side * scale) as f32;
        let [left, top, right, bottom] = sides;
        (left <= right).then(|| [at(left, x), at(top, y), at(right, x), at(bottom, y)])
    }

    fn show_link(&mut self) {
        // The next frame says where the links of a larger card are.
        if self.enlarge_card() {
            self.show_card();
            return;
        }
        let Some([left, top, right, bottom]) = self.link_sides() else {
            return;
        };
        if !self.full_1x_detail {
            // The map starts under the title bar.
            let bar = f32::from(gpui_kit::component::TITLE_BAR_HEIGHT);
            self.bring_into_view([left, top - bar, right, bottom - bar]);
            return;
        }
        let stage = self.travel.scroll.bounds();
        let (least, most) = (
            f32::from(stage.top()) + 16.0,
            f32::from(stage.bottom()) - 104.0,
        );
        let by = if top < least {
            least - top
        } else {
            (most - bottom).min(0.0)
        };
        let mut offset = self.travel.scroll.offset();
        offset.y += px(by);
        self.travel.scroll.set_offset(offset);
    }

    /// The selected screen as it is now.
    fn stop(&self) -> Option<Stop> {
        if self.view_mode != ViewMode::Detail {
            return None;
        }
        Some(Stop {
            screen: self.active_screen()?.id.clone(),
            chosen: self.travel.chosen.clone(),
            width: self.selected_width,
            full: self.full_1x_detail,
            scroll: self.travel.scroll.offset(),
            camera: (self.pan_x, self.pan_y, self.zoom, self.auto_fit),
            room: self.room(),
        })
    }

    fn room(&self) -> (f32, f32, bool) {
        (self.viewport_w, self.viewport_h, self.rail_collapsed)
    }

    /// Goes back to the screen of the last followed link, or forth again.
    pub(super) fn travel(&mut self, forward: bool) {
        let here = self.stop();
        let Some(run) = self.workspace.runs.get(self.selected_run) else {
            return;
        };
        let at = |stop: &Stop| run.screens.iter().position(|s| s.id == stop.screen);
        let exists = |stop: &Stop| at(stop).is_some();
        let history = &mut self.travel.history;
        let stop = if forward {
            history.forward(here, exists)
        } else {
            history.back(here, exists)
        };
        let Some((stop, screen)) = stop.and_then(|stop| at(&stop).map(|at| (stop, at))) else {
            return;
        };
        self.view_mode = ViewMode::Detail;
        self.full_1x_detail = stop.full;
        self.selected_width = stop.width;
        self.show_screen(screen);
        self.travel.uncovers_map = true;
        self.travel.hovered = None;
        self.travel.chosen = stop.chosen;
        self.travel.scroll.set_offset(stop.scroll);
        if self.room() == stop.room {
            (self.pan_x, self.pan_y, self.zoom, self.auto_fit) = stop.camera;
        } else {
            self.show_card();
        }
        if self.enlarge_card() {
            self.show_card();
        }
    }
}

/// Whether following the link shows another screen.
pub(super) fn goes(link: &Link) -> bool {
    matches!(link.to, Destination::Screen { .. })
}
