//! Where an element of a screen leads, and the way back.
//!
//! The links come from the step that left the screen in a replay, from the model's edges and from
//! the address on the element itself. Declared redirects can lead to another concrete address.
//! Nothing here matches a route pattern.

use super::archive::location;
use crate::Card;
use dui_core::action_replay::{self, ActionKind, ReplayEvidence, UnresolvedDestination};
use dui_core::source_model::{
    Edge, EdgeTarget, Expr, NoElement, RedirectEdge, RedirectTarget, Screen, normalize_route,
};
use dui_layout::{
    BoxNode,
    transform::{Homography, map_point},
};
use gpui::{Pixels, Point, point, px};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The elements around another one that are looked at. A page is less deep.
const DEEPEST: usize = 512;

/// The most moves that can be taken back.
const MOVES: usize = 100;

/// How it is known that one screen leads to another.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Evidence {
    /// The source or the built page has the link. Nobody went there.
    Discovered,
    /// A run went from one screen to the other.
    Observed,
}

/// The screens of the viewer that an element can lead to.
pub struct Screens<'a> {
    /// The number, the id and the address of each, in the order of the map.
    pub all: Vec<(usize, &'a str, &'a str)>,
    /// The number of the screen that the element is on.
    pub here: usize,
    /// The name of the state that this screen shows.
    pub state: &'a str,
}

impl Screens<'_> {
    /// The address of the screen that something leads to.
    fn route_of(&self, to: &Destination) -> Option<&str> {
        let wanted = match to {
            Destination::Screen { screen, .. } => *screen,
            Destination::Here => self.here,
            Destination::External(_) | Destination::Unresolved(_) => return None,
        };
        let mut all = self.all.iter();
        all.find(|(i, ..)| *i == wanted).map(|(.., route)| *route)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Destination {
    /// The first of the screens `of` that have the address.
    Screen {
        screen: usize,
        of: usize,
    },
    /// The screen that the element is on.
    Here,
    /// Another site or application.
    External(String),
    Unresolved(Unresolved),
}

/// Why nobody can say which screen it is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Unresolved {
    /// No screen has this address.
    NoScreen(String),
    /// The page computes the address while it runs.
    Computed,
    /// The element has several links that lead to different places.
    Several,
    /// A run came to this address, and several screens of the map match it.
    Ambiguous(String),
}

impl Destination {
    fn is_known(&self) -> bool {
        !matches!(self, Self::Unresolved(_))
    }
}

/// What an element leads to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Link {
    /// The element with the link, which can be around the one that was asked for.
    pub element: String,
    pub to: Destination,
    pub evidence: Evidence,
    /// The address on the element when it says something else than where the link leads.
    pub address: Option<Address>,
}

/// The address on an element whose link leads where a run or the source says.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Address {
    /// The declared chain from the link to its destination or unresolved end.
    Redirect(String),
    /// Another screen has it.
    Conflict(String),
    /// No screen has it, so nobody can say here whether it leads to the same one. It can be an
    /// address of a route with parameters.
    NoScreen(String),
}

impl Link {
    /// What the inspector says of the address on the element.
    pub fn address_note(&self) -> Option<String> {
        Some(match self.address.as_ref()? {
            Address::Redirect(chain) => format!("Redirect: {chain}"),
            Address::Conflict(address) => {
                format!("Its own address says {address}. The source's link decides.")
            }
            Address::NoScreen(address) => format!("Address: {address}"),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Target {
    /// The id of a screen and its address.
    Screen(String, Option<String>),
    Address(String),
    Computed,
    /// Where a run came to, when that is no screen.
    Unresolved(Destination),
}

/// The links that one model has, by the element and by the place in the source they come from.
#[derive(Debug, Default)]
pub struct ModelLinks {
    redirects: BTreeMap<String, RedirectTarget>,
    of_element: BTreeMap<String, Vec<(String, Target)>>,
    at_place: BTreeMap<String, Vec<Target>>,
    departures: Vec<Departure>,
}

/// A step of a replay that left a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Departure {
    /// The screen of the model, or nothing when the model is the picture of a single one.
    screen: Option<String>,
    from: From,
    /// The name of the state that the replay ran in.
    pub state: String,
    target: Target,
}

/// The element that the step acted on.
#[derive(Clone, Debug, PartialEq)]
enum From {
    /// Its ID in the page.
    Page(String),
    /// Its node in the model.
    Node(String),
    Nothing(NoElement),
}

/// A departure of the screen as somebody reads it. It is listed whatever state shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SeenDeparture {
    pub to: Destination,
    pub state: String,
    /// Why no element is outlined for it.
    pub no_element: Option<NoElement>,
}

impl Departure {
    /// Whether it happened in the state that the screen shows. The picture of a single screen is
    /// always the one of its own replay.
    fn is_shown(&self, id: &str, state: &str) -> bool {
        match &self.screen {
            Some(screen) => screen == id && self.state == state,
            None => true,
        }
    }

    pub fn seen(&self, screens: &Screens) -> SeenDeparture {
        SeenDeparture {
            to: self.target.find(screens),
            state: self.state.clone(),
            no_element: match &self.from {
                From::Page(_) | From::Node(_) => None,
                From::Nothing(reason) => Some(*reason),
            },
        }
    }
}

/// Where a departure led, as the viewer says it.
fn target_of(departure: &action_replay::Departure, screens: &[Screen]) -> Target {
    let route = departure.route.clone();
    match &departure.to {
        action_replay::Destination::Screen { screen } => {
            let found = screens.iter().find(|s| s.id == *screen);
            let known = found.and_then(address_of).or_else(|| {
                // The model can be of one screen, or lack this one. Its ID still says its address.
                let id = screen.strip_prefix("route-template:");
                let id = id.or_else(|| screen.strip_prefix("route:"))?;
                Some(id.to_owned())
            });
            Target::Screen(screen.clone(), Some(known.unwrap_or(route)))
        }
        action_replay::Destination::Unresolved { reason } => Target::Unresolved(match reason {
            UnresolvedDestination::External => Destination::External(route),
            UnresolvedDestination::Unmapped => Destination::Unresolved(Unresolved::NoScreen(route)),
            UnresolvedDestination::Ambiguous => {
                Destination::Unresolved(Unresolved::Ambiguous(route))
            }
        }),
    }
}

/// The route of a screen, or its template.
fn address_of(screen: &Screen) -> Option<String> {
    screen
        .route
        .clone()
        .or_else(|| screen.route_template.clone())
}

/// An element and what the model says of it.
struct Element<'a> {
    id: &'a str,
    place: Option<String>,
    address: Option<&'a str>,
    dom_id: Option<&'a str>,
    outermost: bool,
}

impl ModelLinks {
    pub fn new(edges: &[Edge], screens: &[Screen]) -> Self {
        let mut links = Self::default();
        for edge in edges {
            let at = &edge.location;
            let place = format!("{}:{}:{}", at.file, at.line, at.column);
            let target = match &edge.to {
                EdgeTarget::Screen { screen } => {
                    let found = screens.iter().find(|s| s.id == *screen);
                    Target::Screen(screen.clone(), found.and_then(address_of))
                }
                EdgeTarget::Route { route } => Target::Address(route.clone()),
                EdgeTarget::Opaque {
                    expr: Expr::Literal { value },
                } if value.is_string() => {
                    Target::Address(value.as_str().unwrap_or_default().to_owned())
                }
                EdgeTarget::Opaque { .. } => Target::Computed,
            };
            let of_element = links.of_element.entry(edge.from.clone()).or_default();
            of_element.push((place.clone(), target.clone()));
            links.at_place.entry(place).or_default().push(target);
        }
        for screen in screens {
            for left in &screen.departures {
                let reason = left.element_reason.unwrap_or(NoElement::Missing);
                links.departures.push(Departure {
                    screen: Some(screen.id.clone()),
                    from: (left.element.clone()).map_or(From::Nothing(reason), From::Node),
                    state: left.state.clone(),
                    target: target_of(&left.departure, screens),
                });
            }
        }
        links
    }

    pub fn with_redirects(mut self, edges: &[RedirectEdge]) -> Self {
        self.redirects = edges
            .iter()
            .map(|edge| (normalize_route(&edge.from).to_owned(), edge.to.clone()))
            .collect();
        self
    }

    // The open map can include screens from more than one model. Resolve the
    // final address against that map, without navigating to an outside URL.
    fn redirect(&self, address: &str, screens: &Screens) -> Option<(Destination, Address)> {
        let address = address.trim();
        if self.redirects.is_empty()
            || is_external(address)
            || address.is_empty()
            || address.starts_with(['?', '#'])
        {
            return None;
        }
        let here = screens.route_of(&Destination::Here)?;
        let full = joined(here, address);
        let path = |value: &str| {
            normalize_route(value.split(['?', '#']).next().unwrap_or_default()).to_owned()
        };
        let mut route = path(full.as_deref().unwrap_or(address));
        let mut chain = vec![route.clone()];
        let mut seen = BTreeSet::new();
        let unknown = || Destination::Unresolved(Unresolved::NoScreen(address.to_owned()));
        let to = loop {
            if !seen.insert(route.clone()) {
                break unknown();
            }
            match self.redirects.get(&route)? {
                RedirectTarget::Unresolved { reason } => {
                    chain.push(reason.clone());
                    break unknown();
                }
                RedirectTarget::Route { route: next } => {
                    chain.push(next.clone());
                    route = path(next);
                    if is_external(next) || !self.redirects.contains_key(&route) {
                        break find(next, screens);
                    }
                }
            }
        };
        Some((to, Address::Redirect(chain.join(" → "))))
    }

    /// Adds where a replay of the screen left it.
    pub fn with_replay(mut self, replay: Option<&ReplayEvidence>, screens: &[Screen]) -> Self {
        let left = replay.and_then(|replay| {
            let departure = replay.departure.as_ref()?;
            let step = replay.steps.get(departure.step)?;
            let from = if matches!(step.kind, ActionKind::Back | ActionKind::Forward) {
                From::Nothing(NoElement::History)
            } else if step.scoped {
                From::Nothing(NoElement::TreeAddress)
            } else {
                From::Page(step.target_id.clone())
            };
            Some((departure, from, &replay.initial_state))
        });
        self.departures
            .extend(left.map(|(departure, from, state)| Departure {
                screen: None,
                from,
                state: state.clone(),
                target: target_of(departure, screens),
            }));
        self
    }

    pub fn has_departures(&self) -> bool {
        !self.departures.is_empty()
    }

    /// The departures of the screen `id` in any state.
    pub fn departures<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Departure> {
        let of = move |one: &&Departure| one.screen.as_deref().is_none_or(|screen| screen == id);
        self.departures.iter().filter(of)
    }

    /// The screens that runs went to from the screen `id` in the state that it shows.
    pub fn went_to(&self, id: &str, screens: &Screens) -> BTreeSet<usize> {
        let shown = (self.departures.iter()).filter(|one| one.is_shown(id, screens.state));
        shown
            .filter_map(|one| match one.target.find(screens) {
                Destination::Screen { screen, .. } => Some(screen),
                Destination::Here | Destination::External(_) | Destination::Unresolved(_) => None,
            })
            .collect()
    }

    /// Where the element led when somebody left the screen with it, in the state that it shows.
    fn left_with(&self, element: &Element, state: &str) -> Vec<&Target> {
        let shown = self.departures.iter().filter(|one| match &one.from {
            From::Page(id) => element.dom_id == Some(id),
            // The IDs of nodes are unique in the model.
            From::Node(id) => element.id == id && one.state == state,
            From::Nothing(_) => false,
        });
        shown.map(|one| &one.target).collect()
    }

    /// The links of this very element. A call that nobody could tie to an element starts at the
    /// outermost one, which it says nothing about.
    fn own(&self, element: &Element) -> Vec<&Target> {
        let own = self.of_element.get(element.id).into_iter().flatten();
        own.filter(|(place, _)| !element.outermost || element.place.as_ref() == Some(place))
            .map(|(_, target)| target)
            .collect()
    }

    /// The links that the source has where the element was written. A list writes many elements at
    /// one place.
    fn written(&self, element: &Element) -> Vec<&Target> {
        let place = element.place.as_ref();
        let links = place.and_then(|place| self.at_place.get(place));
        links.into_iter().flatten().collect()
    }

    fn is_link(&self, element: &Element, state: &str) -> bool {
        element.address.is_some()
            || !self.left_with(element, state).is_empty()
            || !self.own(element).is_empty()
            || !self.written(element).is_empty()
    }

    /// Where a link leads. What a run saw decides, then the source's link of this element, then the address on the
    /// element, then what the source has at the element's place.
    fn follow(&self, element: &Element, screens: &Screens) -> Link {
        let went = self.left_with(element, screens.state).into_iter();
        let went = one(went.map(|target| target.find(screens)));
        let evidence = if went.is_some() {
            Evidence::Observed
        } else {
            Evidence::Discovered
        };
        let own = self.own(element);
        let written = self.written(element);
        let source = match (own.as_slice(), written.as_slice()) {
            ([Target::Address(value)], _) | ([], [Target::Address(value)]) => Some(value.as_str()),
            _ => None,
        };
        let redirect = element
            .address
            .or(source)
            .and_then(|address| self.redirect(address, screens));
        let own = one(own.into_iter().map(|t| t.find(screens)));
        let written = one(written.into_iter().map(|t| t.find(screens)));
        let address = redirect
            .as_ref()
            .map(|(to, _)| to.clone())
            .or_else(|| element.address.map(|address| find(address, screens)));
        let mut other = None;
        if let (Some(sure), Some(said), Some(text)) =
            (went.as_ref().or(own.as_ref()), &address, element.address)
            && sure.is_known()
            && said != sure
        {
            let said = screens.route_of(said);
            if said.is_none() {
                other = Some(Address::NoScreen(text.to_owned()));
            } else if said != screens.route_of(sure) {
                other = Some(Address::Conflict(text.to_owned()));
            }
        }
        let found: Vec<_> = [own, address, written].into_iter().flatten().collect();
        let known = found.iter().find(|to| to.is_known());
        let named = || {
            let named = |to: &&Destination| **to != Destination::Unresolved(Unresolved::Computed);
            found.iter().find(named)
        };
        let to = went.or_else(|| known.or_else(named).cloned());
        if let Some((redirected, note)) = redirect
            && to.as_ref() == Some(&redirected)
        {
            other = Some(note);
        }
        Link {
            element: element.id.to_owned(),
            to: to.unwrap_or(Destination::Unresolved(Unresolved::Computed)),
            evidence,
            address: other,
        }
    }

    /// Where the element `id` of a card leads: what the nearest link around it says. `None` when
    /// it is in no link.
    pub fn leads_to(&self, card: &Card, id: &str, screens: &Screens) -> Option<Link> {
        around(card, id)
            .map(|id| element(card, id))
            .find(|element| self.is_link(element, screens.state))
            .map(|link| self.follow(&link, screens))
    }

    /// The elements of a card in this state that are links, in the order of the page.
    pub fn all(&self, card: &Card, state: &str) -> Vec<String> {
        let mut known = BTreeMap::new();
        let mut all = Vec::new();
        let mut seen = BTreeSet::new();
        let mut boxes = vec![(&card.layout.tree.root, None)];
        while let Some((node, parent)) = boxes.pop() {
            let page = node.transform.as_ref().map(|t| &t.page).or(parent);
            let owners = node.text_lines.iter().filter_map(|l| l.node_id.as_deref());
            for id in std::iter::once(node.id.as_str()).chain(owners) {
                let link = around(card, id).find(|id| {
                    *known
                        .entry(*id)
                        .or_insert_with(|| self.is_link(&element(card, id), state))
                });
                if let Some(link) = link.filter(|link| seen.insert(*link)) {
                    // The page can be longer than its viewport. Only skip a link
                    // entirely before its origin, such as an off-page skip link.
                    if link != node.id || !before_page(node, page) {
                        all.push(link.to_owned());
                    }
                }
            }
            boxes.extend(node.children.iter().rev().map(|child| (child, page)));
        }
        all
    }
}

/// The one destination that all of them name.
fn one(found: impl Iterator<Item = Destination>) -> Option<Destination> {
    let mut found: Vec<_> = found.collect();
    if found.iter().any(Destination::is_known) {
        found.retain(Destination::is_known);
    }
    let first = found.first()?.clone();
    Some(if found.iter().all(|to| *to == first) {
        first
    } else {
        Destination::Unresolved(Unresolved::Several)
    })
}

impl Target {
    fn find(&self, screens: &Screens) -> Destination {
        match self {
            Self::Screen(id, address) => {
                let found = screens.all.iter().find(|(_, known, _)| known == id);
                match (found, address) {
                    (Some((screen, ..)), _) if *screen == screens.here => Destination::Here,
                    (Some((screen, ..)), _) => Destination::Screen {
                        screen: *screen,
                        of: 1,
                    },
                    (None, Some(address)) => find(address, screens),
                    (None, None) => Destination::Unresolved(Unresolved::NoScreen(id.clone())),
                }
            }
            Self::Address(address) => find(address, screens),
            Self::Computed => Destination::Unresolved(Unresolved::Computed),
            Self::Unresolved(to) => to.clone(),
        }
    }
}

/// The screen with an address: the same one, else without its fragment, else also without its
/// query. A slash at the end makes no difference. A base path stays part of the address.
fn find(address: &str, screens: &Screens) -> Destination {
    let address = address.trim();
    if is_external(address) {
        return Destination::External(address.to_owned());
    }
    let here = screens.all.iter().find(|(i, ..)| *i == screens.here);
    let full = here.and_then(|(.., here)| joined(here, address));
    let whole = full.as_deref().unwrap_or(address);
    let page = whole.split('#').next().unwrap_or(whole);
    let path = page.split('?').next().unwrap_or(page);
    for wanted in [address, whole, page, path] {
        let has = |(.., known): &&(usize, &str, &str)| {
            !wanted.is_empty() && normalize_route(known) == normalize_route(wanted)
        };
        let found: Vec<_> = screens.all.iter().filter(has).map(|(i, ..)| *i).collect();
        if found.contains(&screens.here) {
            return Destination::Here;
        }
        if let Some(&screen) = found.first() {
            let of = found.len();
            return Destination::Screen { screen, of };
        }
    }
    // These name a part of the page that they are on, whatever its address is.
    if address.is_empty() || address.starts_with(['#', '?']) {
        return Destination::Here;
    }
    Destination::Unresolved(Unresolved::NoScreen(address.to_owned()))
}

/// Whether an address names its own scheme or host.
fn is_external(address: &str) -> bool {
    let scheme = address.split_once(':').map(|(scheme, _)| scheme);
    address.starts_with("//")
        || scheme.is_some_and(|scheme| {
            scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        })
}

/// A relative address on the page `here`, from the root. `None` when it is from there already.
fn joined(here: &str, address: &str) -> Option<String> {
    if address.starts_with('/') || !here.starts_with('/') {
        return None;
    }
    let page = here.split('#').next().unwrap_or(here);
    let path = page.split('?').next().unwrap_or(page);
    match address.chars().next() {
        None => return Some(page.to_owned()),
        Some('#') => return Some(format!("{page}{address}")),
        Some('?') => return Some(format!("{path}{address}")),
        Some(_) => {}
    }
    let end = address.find(['?', '#']).unwrap_or(address.len());
    let (relative, rest) = address.split_at(end);
    let mut parts: Vec<_> = path.split('/').skip(1).collect();
    parts.pop();
    for part in relative.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    Some(format!("/{}{rest}", parts.join("/")))
}

/// The address that a link has on itself, as the page was built. Of the elements of HTML only
/// these two lead anywhere. A component names it as its framework does.
pub(crate) fn own_address(node: &Value) -> Option<String> {
    let tag = node.get("tag")?.as_str()?;
    let html = |name: &str| tag.eq_ignore_ascii_case(name);
    let is_component = tag.contains(|c: char| c.is_ascii_uppercase() || c == '-');
    let address = if html("a") || html("area") {
        crate::string_prop(node, "href")?
    } else if is_component {
        crate::string_prop(node, "href").or_else(|| crate::string_prop(node, "to"))?
    } else {
        return None;
    };
    // This runs a script and leads nowhere.
    let script = address.trim_start().to_ascii_lowercase();
    (!script.starts_with("javascript:")).then_some(address)
}

fn element<'a>(card: &'a Card, id: &'a str) -> Element<'a> {
    let node = card.context.nodes.get(id);
    Element {
        id,
        place: node.and_then(|node| location(&node["location"])),
        address: node.and_then(|node| node["address"].as_str()),
        dom_id: node.and_then(|node| node["domId"].as_str()),
        outermost: !card.context.parents.contains_key(id),
    }
}

/// An element and those around it, from the inside out.
fn around<'a>(card: &'a Card, id: &'a str) -> impl Iterator<Item = &'a str> {
    let parents = &card.context.parents;
    std::iter::successors(Some(id), |id| parents.get(*id).map(String::as_str)).take(DEEPEST)
}

/// The innermost element under a point of a card. A link in the middle of a text has no box of
/// its own, so its words answer for it.
pub fn under(card: &Card, at: Point<Pixels>) -> Option<String> {
    let root = card.context.scrolled_root(&card.layout.tree.root);
    let (node, at) = card.context.hit_at(&root, at)?;
    let (x, y) = (f64::from(at.x) - node.x, f64::from(at.y) - node.y);
    let holds = |x0: f64, y0: f64, w: f64, h: f64| x >= x0 && y >= y0 && x < x0 + w && y < y0 + h;
    let mut words = node.text_lines.iter().rev();
    let owner = words
        .find(|line| holds(line.x, line.y, line.width, line.height))
        .and_then(|line| line.node_id.clone());
    Some(owner.unwrap_or_else(|| node.id.clone()))
}

fn before_page(node: &BoxNode, page: Option<&Homography>) -> bool {
    let (x, y) = (node.x, node.y);
    let (right, bottom) = (x + node.width, y + node.height);
    let corners = [(x, y), (right, y), (right, bottom), (x, bottom)];
    let shown = corners.map(|(x, y)| page.map_or(Some((x, y)), |p| map_point(p, x, y)));
    let before = |axis: fn((f64, f64)) -> f64| {
        shown
            .iter()
            .all(|point| point.is_some_and(|p| axis(p) <= 0.0))
            && shown.iter().flatten().any(|&p| axis(p) < 0.0)
    };
    before(|(x, _)| x) || before(|(_, y)| y)
}

/// The corners of an element on its card, once for each part that it has on another line.
pub fn outline(card: &Card, id: &str) -> Vec<[(f64, f64); 4]> {
    let root = card.context.scrolled_root(&card.layout.tree.root);
    let mut parts = Vec::new();
    let mut boxes: Vec<(&BoxNode, Option<&Homography>)> = vec![(&root, None)];
    while let Some((node, page)) = boxes.pop() {
        let page = node.transform.as_ref().map(|t| &t.page).or(page);
        if node.id == id {
            // Its words stand in the lines around it too.
            parts.clear();
        }
        let mut add = |x: f64, y: f64, width: f64, height: f64| {
            let (left, top) = (node.x + x, node.y + y);
            let (right, bottom) = (left + width, top + height);
            let corners = [(left, top), (right, top), (right, bottom), (left, bottom)];
            let shown = corners.map(|(x, y)| page.map_or(Some((x, y)), |p| map_point(p, x, y)));
            if let [Some(a), Some(b), Some(c), Some(d)] = shown {
                parts.push([a, b, c, d]);
            }
        };
        if node.id == id {
            for part in &node.inline_fragments {
                add(part.x, part.y, part.width, part.height);
            }
            if node.inline_fragments.is_empty() {
                add(0., 0., node.width, node.height);
            }
            return parts;
        }
        for line in &node.text_lines {
            let owner = line.node_id.as_deref().filter(|owner| *owner != node.id);
            if owner.is_some_and(|owner| {
                around(card, owner)
                    .take_while(|around| *around != node.id)
                    .any(|around| around == id)
            }) {
                add(line.x, line.y, line.width, line.height);
            }
        }
        boxes.extend(node.children.iter().map(|child| (child, page)));
    }
    parts
}

/// The corners of an outline that leaves what it goes around free.
pub fn outset(corners: [Point<Pixels>; 4]) -> [Point<Pixels>; 4] {
    const ROOM: Pixels = px(3.);
    let middle = corners.iter().fold(Point::default(), |sum, at| sum + *at) * 0.25;
    let out = |at: Pixels, middle: Pixels| if at < middle { at - ROOM } else { at + ROOM };
    corners.map(|at| point(out(at.x, middle.x), out(at.y, middle.y)))
}

/// The places that links left, to go back to and forth again.
#[derive(Debug)]
pub struct History<T> {
    back: Vec<T>,
    forward: Vec<T>,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        Self {
            back: Vec::new(),
            forward: Vec::new(),
        }
    }
}

impl<T> History<T> {
    /// A link leads away from `left`. What was taken back before cannot be done again.
    pub fn leave(&mut self, left: T) {
        self.forward.clear();
        self.back.push(left);
        let extra = self.back.len().saturating_sub(MOVES);
        self.back.drain(..extra);
    }

    /// The place before the last move, unless none is left that still `exists`. `here` is what
    /// going forward comes back to.
    pub fn back(&mut self, here: Option<T>, exists: impl Fn(&T) -> bool) -> Option<T> {
        Self::turn(&mut self.back, &mut self.forward, here, exists)
    }

    /// The place that the last step back left.
    pub fn forward(&mut self, here: Option<T>, exists: impl Fn(&T) -> bool) -> Option<T> {
        Self::turn(&mut self.forward, &mut self.back, here, exists)
    }

    fn turn(
        from: &mut Vec<T>,
        to: &mut Vec<T>,
        here: Option<T>,
        exists: impl Fn(&T) -> bool,
    ) -> Option<T> {
        while let Some(place) = from.pop() {
            if exists(&place) {
                to.extend(here);
                return Some(place);
            }
        }
        None
    }

    /// How many steps there are back and forward.
    pub fn len(&self) -> (usize, usize) {
        (self.back.len(), self.forward.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == (0, 0)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
#[path = "links_tests.rs"]
mod tests;
