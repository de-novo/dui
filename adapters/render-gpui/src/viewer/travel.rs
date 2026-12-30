//! Follows the links on the selected screen, and goes back.

use super::{
    Action, InspectorTab, Rect, Viewer,
    archive::Frame,
    camera::Camera,
    links::{Destination, Evidence, Link, Screens, Unresolved, outline, under},
    paint::on_map,
    value_sets::SavedValueSet,
};
use dui_core::source_model::NoElement;
use gpui::*;
use serde_json::{Value, json};
use std::rc::{Rc, Weak};

/// A screen as somebody left it.
pub(super) struct Stop {
    screen: String,
    node: Option<String>,
    link: Option<String>,
    values: SavedValueSet,
    edited: bool,
    inspector_open: bool,
    tab: InspectorTab,
    camera: Camera,
    view: View,
}

/// What a camera depends on. In another view its numbers mean another place.
#[derive(PartialEq)]
struct View {
    area: Rect,
    viewport: Size<Pixels>,
    place: Option<usize>,
}

/// The links of the picture and the state that they were read from.
type PageLinks = Option<(Weak<Frame>, String, Rc<[String]>)>;

/// What the viewer knows about the links of the selected screen.
pub(super) struct Travel {
    /// The link that the keyboard or a click chose.
    pub(super) link: Option<String>,
    /// The link under the pointer.
    pub(super) hovered: Option<String>,
    /// Whether a click on a link goes where it leads. Otherwise it inspects.
    pub(super) follows: bool,
    history: super::links::History<Stop>,
    on_page: std::cell::RefCell<PageLinks>,
}

impl Default for Travel {
    fn default() -> Self {
        Self {
            link: None,
            hovered: None,
            follows: true,
            history: Default::default(),
            on_page: Default::default(),
        }
    }
}

impl Travel {
    /// Another element or screen is selected.
    pub(super) fn deselect(&mut self) {
        self.link = None;
        self.hovered = None;
    }

    /// Another project has other screens.
    pub(super) fn reset(&mut self) {
        let follows = self.follows;
        *self = Self {
            follows,
            ..Self::default()
        };
    }

    pub(super) fn steps(&self) -> (usize, usize) {
        self.history.len()
    }
}

impl Viewer {
    pub(super) fn screens(&self, here: usize) -> Screens<'_> {
        let cards = self.archive.cards.iter().enumerate();
        Screens {
            all: cards
                .filter(|(i, _)| !self.archive.is_gone(*i))
                .map(|(i, card)| (i, card.id(), card.route.as_str()))
                .collect(),
            here,
            state: self.archive.cards[here].shown_state_name(),
        }
    }

    /// Where the element `id` of the selected screen leads.
    pub(super) fn leads_to(&self, id: &str) -> Option<Link> {
        let here = self.selected?;
        let card = &self.archive.cards[here];
        let frame = card.frame.as_ref().ok()?;
        card.links().leads_to(frame, id, &self.screens(here))
    }

    /// The link that the label and the outline are about: the one under the pointer, else the
    /// chosen one.
    pub(super) fn shown_link(&self) -> Option<Link> {
        let of = |id: &Option<String>| self.leads_to(id.as_ref()?);
        of(&self.travel.hovered).or_else(|| of(&self.travel.link))
    }

    /// All links on the selected screen, in the order of the page.
    pub(super) fn links_on_page(&self) -> Rc<[String]> {
        let Some(card) = self.selected.map(|i| &self.archive.cards[i]) else {
            return Rc::default();
        };
        let Ok(frame) = &card.frame else {
            return Rc::default();
        };
        let mut known = self.travel.on_page.borrow_mut();
        let state = card.shown_state_name();
        if let Some((of, in_state, links)) = &*known
            && in_state == state
            && std::ptr::eq(of.as_ptr(), Rc::as_ptr(frame))
        {
            return links.clone();
        }
        let links: Rc<[String]> = card.links().all(frame, state).into();
        *known = Some((Rc::downgrade(frame), state.to_owned(), links.clone()));
        links
    }

    /// The overlay of the selected screen that a link opens. It stays on the card.
    fn overlay_at(&self, to: &Destination) -> Option<usize> {
        let Destination::Screen { screen, .. } = to else {
            return None;
        };
        let target = self.archive.cards[*screen].id();
        let overlays = &self.archive.cards[self.selected?].overlays;
        overlays.iter().position(|overlay| overlay.id == target)
    }

    /// Whether following the link shows something else.
    pub(super) fn goes(link: &Link) -> bool {
        matches!(link.to, Destination::Screen { .. })
    }

    /// A few words about where a link leads. The end is cut where there is no room, so the screen
    /// comes first, and before an address that leads to none comes why.
    pub(super) fn destination_label(&self, link: &Link) -> String {
        match &link.to {
            Destination::Screen { screen, of } => {
                let route = &self.archive.cards[*screen].route;
                if let Some(overlay) = self.overlay_at(&link.to) {
                    let name = &self.archive.cards[self.selected.unwrap_or_default()].overlays
                        [overlay]
                        .name;
                    return format!("Opens overlay · {name}");
                }
                let how = match link.evidence {
                    Evidence::Discovered => "Discovered",
                    Evidence::Observed => "Observed",
                };
                if *of > 1 {
                    format!("{route} · {how}, first of {of} screens")
                } else {
                    format!("{route} · {how}")
                }
            }
            Destination::Here => "Stays on this screen".into(),
            Destination::External(address) => format!("External, not opened · {address}"),
            Destination::Unresolved(why) => match why {
                Unresolved::NoScreen(address) => format!("Unresolved, no screen · {address}"),
                Unresolved::Computed => "Unresolved · address computed at run time".into(),
                Unresolved::Several => "Unresolved · leads to several places".into(),
                Unresolved::Ambiguous(address) => {
                    format!("Unresolved, several screens match · {address}")
                }
            },
        }
    }

    /// Where replays left the selected screen, in this state or another one.
    pub(super) fn departure_lines(&self) -> Vec<String> {
        let Some(here) = self.selected else {
            return Vec::new();
        };
        let screens = self.screens(here);
        let departures = self.archive.cards[here].departures().into_iter();
        let seen = departures.map(|one| one.seen(&screens));
        seen.map(|seen| {
            let to = self.destination_label(&Link {
                element: String::new(),
                to: seen.to,
                evidence: Evidence::Observed,
                address: None,
            });
            let element = match seen.no_element {
                None => "",
                Some(NoElement::TreeAddress) => " · no element: the step names a place in the tree",
                Some(NoElement::History) => " · no element: the step went through the history",
                Some(NoElement::Missing) => " · no element with the ID that the step names",
                Some(NoElement::Several) => " · several elements have the ID that the step names",
            };
            format!("{to} · in the state {}{element}", seen.state)
        })
        .collect()
    }

    /// The element of the selected screen under the pointer.
    pub(super) fn element_under(&self, at: Point<Pixels>) -> Option<String> {
        let i = self.selected.filter(|_| !self.camera.fitted)?;
        let rect = self.selected_rect()?;
        if !rect.contains(&at) {
            return None;
        }
        let frame = self.archive.cards[i].frame.as_ref().ok()?;
        under(frame, (at - rect.origin) * (1. / self.camera.zoom))
    }

    fn selected_rect(&self) -> Option<Rect> {
        let i = self.selected?;
        let place = self.visible.iter().position(|card| *card == i)?;
        Some(self.card_rects()(place))
    }

    /// Notes the link under the pointer.
    pub(super) fn hover(&mut self, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        let link = at
            .and_then(|at| self.element_under(at))
            .and_then(|id| self.leads_to(&id))
            .map(|link| link.element);
        if self.travel.hovered != link {
            self.travel.hovered = link;
            cx.notify();
        }
    }

    /// Whether a click goes where the link under the pointer leads.
    pub(super) fn click_goes(&self) -> bool {
        let hovered = self.travel.hovered.as_ref();
        self.travel.follows
            && hovered
                .and_then(|id| self.leads_to(id))
                .is_some_and(|link| Self::goes(&link))
    }

    /// Goes where the chosen link leads. One that leads to no other screen only says so.
    pub(super) fn follow_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(link) = self.travel.link.clone().and_then(|id| self.leads_to(&id)) else {
            return;
        };
        if let Some(overlay) = self.overlay_at(&link.to) {
            self.action(Action::Overlay(Some(overlay)), window, cx);
        } else if let Destination::Screen { screen, .. } = link.to
            && let Some(left) = self.stop()
        {
            self.travel.history.leave(left);
            self.select_screen(screen, window);
        }
    }

    /// Chooses the link `step` places after the chosen one and brings it into view.
    pub(super) fn step_link(&mut self, step: isize, window: &mut Window) {
        let links = self.links_on_page();
        if links.is_empty() {
            return;
        }
        if self.camera.fitted
            && let Some(i) = self.selected
        {
            self.focus_card(i, window);
        }
        let chosen = self.travel.link.as_ref();
        let chosen = chosen.and_then(|id| links.iter().position(|link| link == id));
        let count = links.len() as isize;
        let next = match chosen {
            Some(at) => (at as isize + step).rem_euclid(count),
            None if step < 0 => count - 1,
            None => 0,
        };
        let link = links[next as usize].clone();
        self.travel.hovered = None;
        self.node = Some(link.clone());
        self.comment_source = None;
        self.travel.link = Some(link);
        self.show_link();
    }

    /// Moves the map just as far as the chosen link is out of view.
    fn show_link(&mut self) {
        let Some(bounds) = self.link_bounds() else {
            return;
        };
        let area = self.area.dilate(px(-16.));
        let by = |low: Pixels, high: Pixels, least: Pixels, most: Pixels| {
            if low < least || high - low > most - least {
                least - low
            } else {
                (most - high).min(px(0.))
            }
        };
        self.camera.origin += point(
            by(bounds.left(), bounds.right(), area.left(), area.right()),
            by(bounds.top(), bounds.bottom(), area.top(), area.bottom()),
        );
    }

    /// Whether the chosen link is in the lower half of the selected screen.
    pub(super) fn link_is_low(&self) -> bool {
        let sides = self.link_bounds().zip(self.selected_rect());
        sides.is_some_and(|(link, screen)| link.center().y > screen.center().y)
    }

    /// The part of the window that the chosen link takes.
    fn link_bounds(&self) -> Option<Rect> {
        let frame = self.archive.cards[self.selected?].frame.as_ref().ok()?;
        let origin = self.selected_rect()?.origin;
        let parts = outline(frame, self.travel.link.as_ref()?);
        let corners = parts.iter().flatten();
        let mut corners = corners.map(|&corner| on_map(corner, origin, self.camera.zoom));
        let first = corners.next()?;
        let (low, high) = corners.fold((first, first), |(low, high), corner| {
            (low.min(&corner), high.max(&corner))
        });
        Some(Rect::from_corners(low, high))
    }

    /// The selected screen as it is now.
    fn stop(&self) -> Option<Stop> {
        let i = self.selected?;
        let card = &self.archive.cards[i];
        Some(Stop {
            screen: card.id().to_owned(),
            node: self.node.clone(),
            link: self.travel.link.clone(),
            values: card.capture_value_set(None, 0),
            edited: card.edited_inputs,
            inspector_open: self.inspector_open,
            tab: self.tab,
            camera: self.camera,
            view: self.view_of(i),
        })
    }

    fn view_of(&self, card: usize) -> View {
        View {
            area: self.area,
            viewport: self.viewport(),
            place: self.visible.iter().position(|i| *i == card),
        }
    }

    /// Goes back to the screen of the last followed link, or forth again.
    pub(super) fn travel(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.stop();
        let archive = &self.archive;
        let at = |stop: &Stop| {
            let mut cards = archive.cards.iter().enumerate();
            let found = cards.find(|(i, card)| card.id() == stop.screen && !archive.is_gone(*i));
            found.map(|(i, _)| i)
        };
        let exists = |stop: &Stop| at(stop).is_some();
        let history = &mut self.travel.history;
        let stop = if forward {
            history.forward(here, exists)
        } else {
            history.back(here, exists)
        };
        if let Some(stop) = stop
            && let Some(i) = at(&stop)
        {
            self.return_to(i, stop, window, cx);
        }
    }

    fn return_to(&mut self, i: usize, stop: Stop, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = stop.tab;
        self.select_screen(i, window);
        self.inspector_open = stop.inspector_open;
        self.focus_card(i, window);
        self.restore_values(i, &stop, window, cx);
        self.node = stop.node;
        self.travel.link = stop.link;
        if self.view_of(i) == stop.view {
            self.camera = stop.camera;
        }
    }

    /// Most screens still have the state that they were left in.
    fn restore_values(
        &mut self,
        i: usize,
        stop: &Stop,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let card = &self.archive.cards[i];
        if self.archive.is_replay()
            || card.edited_inputs == stop.edited && card.matches_value_set(&stop.values)
        {
            return;
        }
        let wanted = stop.values.state.as_ref();
        let state = card.states.iter().position(|s| Some(&s.id) == wanted);
        let edited = (stop.edited || stop.values.overlay.is_some()).then(|| stop.values.clone());
        if let Some(state) = state {
            self.choose_state(i, state, edited, window, cx);
        } else if let Some(values) = edited {
            self.restore_preview(i);
            self.archive.cards[i].apply_value_set(&values);
            self.archive.layout(&self.env, window, Some(i));
        }
        self.archive.cards[i].edited_inputs = stop.edited;
    }

    /// What the page or a test reads about links after each paint.
    pub(super) fn link_report(&self) -> Value {
        let (back, forward) = self.travel.steps();
        let link = self.shown_link();
        let bounds = self
            .link_bounds()
            .map(|at| [at.origin.x, at.origin.y, at.size.width, at.size.height].map(f32::from));
        json!({
            "count": self.links_on_page().len(),
            "chosen": self.travel.link,
            "hovered": self.travel.hovered,
            "bounds": bounds,
            "label": link.as_ref().map(|link| self.destination_label(link)),
            "departures": self.departure_lines(),
            "note": link.as_ref().and_then(Link::address_note),
            "leads": link.as_ref().is_some_and(Self::goes),
            "follows": self.travel.follows,
            "back": back,
            "forward": forward,
        })
    }
}
