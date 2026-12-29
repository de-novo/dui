//! Where the pictures of the GTK host are read, by kind of control: named paints, corners and
//! marks of a picture, its case and its scene. The places follow from the frames GTK gives its
//! nodes, so a control of another size is read at the same parts.
use super::motion::{list, record};
use super::pictures::{
    Along::{X, Y},
    Rect, Run, Shot, round,
};
use dui_native_map::foundation::fact::FactValue as F;

type Read<T> = Result<T, String>;

/// What a probe can say. A part that is absent says nothing.
trait Said {
    fn said(self) -> Option<F>;
}
impl Said for F {
    fn said(self) -> Option<F> {
        Some(self)
    }
}
impl Said for String {
    fn said(self) -> Option<F> {
        Some(F::Text(self))
    }
}
impl Said for f64 {
    fn said(self) -> Option<F> {
        Some(F::numeric(self))
    }
}
impl Said for &Run {
    fn said(self) -> Option<F> {
        Some(self.fact())
    }
}
impl<T: Said> Said for Option<T> {
    fn said(self) -> Option<F> {
        self.and_then(Said::said)
    }
}
impl<T: Said> Said for Vec<T> {
    fn said(self) -> Option<F> {
        Some(F::List(self.into_iter().filter_map(Said::said).collect()))
    }
}
impl Said for &Vec<Run> {
    fn said(self) -> Option<F> {
        self.iter().collect::<Vec<_>>().said()
    }
}
/// A record of what a probe reads; `..facts` takes in another one.
macro_rules! seen {
    ($(..$more:expr;)? $($name:ident: $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut facts = F::object([]);
        $(spread(&mut facts, $more);)?
        $(if let Some(value) = Said::said($value) {
            facts.put(stringify!($name), value);
        })*
        facts
    }};
}
fn spread(facts: &mut F, more: F) {
    if let F::Record(fields) = more {
        for (name, value) in fields {
            facts.put(&name, value);
        }
    }
}

/// `usual` holds the sides that the frame may leave out.
fn rect(frame: &F, usual: [Option<f64>; 4]) -> Read<Rect> {
    record(frame, "a frame")?;
    let side = |at: usize, name| match (frame.field(name), usual[at]) {
        (None, Some(usual)) => Ok(usual),
        (side, _) => {
            let side = side.and_then(F::number);
            side.ok_or_else(|| format!("a frame has no {name}"))
        }
    };
    Ok(Rect {
        x: side(0, "x")?,
        y: side(1, "y")?,
        width: side(2, "width")?,
        height: side(3, "height")?,
    })
}
struct Node<'a> {
    fact: &'a F,
    name: &'a str,
    frame: Rect,
}
pub(crate) struct Case<'a> {
    fact: &'a F,
    kind: &'a str,
    source: &'a str,
    whole: Rect,
    nodes: Vec<Node<'a>>,
    labels: Vec<Rect>,
}
impl<'a> Case<'a> {
    pub fn new(fact: &'a F) -> Read<Self> {
        let parts = fact.at("parts");
        let labels = list(parts.at("labels"), "the labels")?.iter();
        let nodes = list(parts.at("nodes"), "the nodes")?.iter().map(|fact| {
            if let Some(classes) = fact.field("classes") {
                list(classes, "the classes of a node")?;
            }
            Ok(Node {
                fact,
                name: fact.string("name").ok_or("a node has no name")?,
                frame: rect(fact.at("frame"), [None; 4])?,
            })
        });
        let frame = fact.at("geometry").at("frame");
        list(fact.at("states"), "the states")?;
        Ok(Self {
            fact,
            kind: fact.string("kind").ok_or("a case has no kind")?,
            source: fact.string("source").ok_or("a case has no source")?,
            whole: rect(frame, [Some(0.), Some(0.), None, None])?,
            nodes: nodes.collect::<Read<_>>()?,
            labels: labels
                .map(|label| rect(label.at("frame"), [None; 4]))
                .collect::<Read<_>>()?,
        })
    }
    fn all(&self, name: &str) -> Vec<Rect> {
        let nodes = self.nodes.iter().filter(|node| node.name == name);
        nodes.map(|node| node.frame).collect()
    }
    fn nth(&self, name: &str, at: usize) -> Read<Rect> {
        let missing = || format!("{} has no {name}", self.kind);
        self.all(name).get(at).copied().ok_or_else(missing)
    }
    fn node(&self, name: &str) -> Read<Rect> {
        self.nth(name, 0)
    }
    fn first(&self, name: &str) -> Option<Rect> {
        self.all(name).first().copied()
    }
    fn is(&self, state: &str) -> bool {
        let states = self.fact.at("states").items();
        states.iter().any(|one| one.text() == Some(state))
    }
    fn variant(&self, name: &str) -> bool {
        self.fact.string("variant") == Some(name)
    }
    fn number(&self, name: &str) -> Read<f64> {
        let number = self.fact.at("numbers").at(name).number();
        number.ok_or_else(|| format!("{} has no number {name}", self.kind))
    }
}

/// A box filled with one color: read above its text and below its focus ring.
fn box_at(shot: &Shot, one: &Case, frame: Rect) -> F {
    let middle = frame.x + frame.width / 2.;
    let fill = shot.paint((middle, frame.y + 3.5));
    let inked = one.labels.first().copied().or(one.first("image"));
    let focused = one.is("focused");
    let ring = |y| focused.then(|| shot.paint((middle, frame.y + y)));
    seen! {
        fill: fill.clone(),
        strength: inked.map(|area| shot.strongest(area)),
        radius: (!focused && fill != "#00000000").then(|| shot.radius(frame)),
        ring: ring(1.),
        ringOutside: ring(-2.),
    }
}
fn boxed(shot: &Shot, one: &Case) -> F {
    box_at(shot, one, one.whole)
}
fn marks(shot: &Shot, areas: Vec<Rect>) -> Vec<F> {
    areas.into_iter().map(|area| shot.mark(area)).collect()
}
fn field(shot: &Shot, one: &Case) -> F {
    let icons = marks(shot, one.all("image"));
    seen! {
        ..boxed(shot, one);
        progress: one.all("progress").last().map(|bar| shot.paint((bar.x + 2., bar.y + 1.))),
        icons: (!icons.is_empty()).then_some(icons),
    }
}
fn number(shot: &Shot, one: &Case) -> Read<F> {
    let width = one.node("text")?.width;
    let lines = one.all("button").into_iter();
    Ok(seen! {
        ..box_at(shot, one, Rect { width, ..one.whole });
        lines: lines.map(|button| shot.paint((button.x + 0.5, 17.))).collect::<Vec<_>>(),
        icons: marks(shot, one.all("image")),
    })
}
fn toggle(shot: &Shot, one: &Case) -> Read<F> {
    let knob = one.node("slider")?;
    let middle = one.whole.width / 2.;
    Ok(seen! {
        track: shot.paint((middle, 1.5)),
        knob: shot.paint(knob.centre()),
        under: shot.paint((knob.x + knob.width / 2., knob.y + knob.height + 0.5)),
        ringOutside: one.is("focused").then(|| shot.paint((middle, -2.))),
    })
}
fn choice(shot: &Shot, one: &Case, node: &str) -> Read<F> {
    let frame = one.node(node)?;
    let middle = frame.centre().0;
    let focused = one.is("focused");
    let marked = one.is("checked") || one.is("mixed");
    Ok(seen! {
        edge: shot.paint((middle, frame.y + 1.)),
        fill: shot.paint((middle, frame.y + 2.5)),
        mark: marked.then(|| shot.mark(frame.inside(3.))),
        radius: (!focused).then(|| shot.radius(frame)),
        ring: focused.then(|| shot.paint((one.whole.width / 2., 1.))),
        ringRadius: focused.then(|| shot.radius(one.whole)),
    })
}
fn slider(shot: &Shot, one: &Case) -> Read<F> {
    let (trough, knob) = (one.node("trough")?, one.node("slider")?);
    let highlight = one.node("highlight")?;
    let upright = trough.height > trough.width;
    let at = |along| match upright {
        true => shot.paint((trough.x + 2., trough.y + along)),
        false => shot.paint((trough.x + along, trough.y + 2.)),
    };
    let done = Rect {
        width: highlight.width.min(20.),
        ..highlight
    };
    let ring = || shot.runs(Y, knob.x + knob.width / 2., knob.y - 5., knob.y + 5.);
    Ok(seen! {
        trough: at(trough.height.max(trough.width) - 10.),
        highlight: shot.paint(done.centre()),
        knob: shot.paint(knob.centre()),
        level: one.first("fill").map(|fill| at(fill.width - 5.)),
        indicator: one.first("indicator").map(|mark| shot.paint(mark.centre())),
        ring: one.is("focused").then(ring).as_ref(),
    })
}
fn bar(shot: &Shot, one: &Case, fill: &str) -> Read<F> {
    let trough = one.node("trough")?;
    // The first block of a gauge with steps, and the one that lies on the others of a smooth one.
    let last = one.all(fill).len().saturating_sub(1);
    let done = one.nth(fill, if one.variant("discrete") { 0 } else { last })?;
    let y = trough.centre().1;
    Ok(seen! {
        track: shot.paint((trough.x + trough.width - 10., y)),
        fill: shot.paint((done.x + 10., y)),
        radius: shot.radius(trough),
    })
}
/// Paints at places that are the same in every case of a kind.
fn lined(shot: &Shot, places: &[(&str, f64, f64)]) -> F {
    let paint = |&(name, x, y): &(&str, f64, f64)| (name.to_owned(), F::Text(shot.paint((x, y))));
    F::Record(places.iter().map(paint).collect())
}
fn page(shot: &Shot, one: &Case) -> Read<F> {
    let tab = one.node("tab")?;
    let places = [
        ("edge", 200., 0.5),
        ("side", 0.5, 60.),
        ("header", 200., 20.),
        ("headerLine", 200., 37.5),
        ("body", 200., 60.),
    ];
    let down = shot.runs(Y, tab.x + 2., tab.y + 25., tab.y + tab.height);
    Ok(seen! { ..lined(shot, &places); line: down.last() })
}
fn sidebar(shot: &Shot, one: &Case) -> Read<F> {
    let row = one.node("row")?;
    Ok(seen! {
        selected: shot.paint((80., row.y + 5.)),
        radius: shot.radius(row),
        line: shot.paint((one.whole.width - 0.5, 80.)),
    })
}
/// The opacity of the shadow around a box, from its edge outwards, above, beside and below it.
fn shadow(shot: &Shot, Rect { width, height, .. }: Rect) -> F {
    let steps = |place: &dyn Fn(f64) -> (f64, f64)| {
        let step = |at: i32| {
            let (x, y) = place(f64::from(at) / 2. + 0.25);
            round(shot.opacity(x, y), 3)
        };
        (0..16).map(step).collect::<Vec<_>>()
    };
    seen! {
        above: steps(&|step| (width / 2., -step)),
        beside: steps(&|step| (width + step, height / 2.)),
        below: steps(&|step| (width / 2., height + step)),
    }
}
fn popup(shot: &Shot, one: &Case) -> Read<F> {
    let first = one.node("contents")?;
    let item = match one.is("hovered") {
        true => Some(one.node("modelbutton")?),
        false => None,
    };
    Ok(seen! {
        fill: shot.paint((first.width / 2., 3.)),
        radius: shot.shadowed_radius(first),
        shadow: shadow(shot, first),
        separator: one.first("separator").map(|line| shot.paint((60., line.y + 0.5))),
        hovered: item.map(|item| shot.paint((90., item.y + 16.))),
        itemRadius: item.map(|item| shot.radius(item)),
    })
}
fn calendar(shot: &Shot, one: &Case) -> Read<F> {
    // Two labels name the month and the year and seven the weekdays; three days of March come
    // before the first of April.
    let day = 2. + 7. + one.number("firstWeekday")? + one.number("index")?;
    let day = one.nth("label", day as usize)?;
    let places = [
        ("edge", 60., 0.5),
        ("view", 30., 200.),
        ("headerLine", 100., 35.5),
    ];
    Ok(seen! {
        ..lined(shot, &places);
        current: shot.paint((day.x + day.width / 2., day.y + 1.5)),
        currentRadius: shot.radius(day),
        arrows: marks(shot, one.all("image")),
    })
}
fn window_controls(shot: &Shot, one: &Case) -> Read<F> {
    let first = one.node("button")?;
    let icon = |button: Rect| Rect {
        x: button.x + 9.,
        y: button.y + 9.,
        width: 16.,
        height: 16.,
    };
    Ok(seen! {
        circle: shot.paint((first.x + 17., first.y + 7.5)),
        marks: marks(shot, one.all("button").into_iter().map(icon).collect()),
    })
}
fn dialog(shot: &Shot, one: &Case) -> Read<F> {
    let cancel = one.node("button")?;
    Ok(seen! {
        fill: shot.paint((30., 5.)),
        action: shot.paint((cancel.x + 40., cancel.y + 3.5)),
        actionRadius: shot.radius(cancel),
    })
}
/// The runs of the color that `keep` takes, as the place of the first and the end of the last.
fn span(runs: &[Run], keep: impl Fn(&Run) -> bool) -> Read<(f64, f64)> {
    let mut kept = runs.iter().filter(|run| keep(run));
    let first = kept.next().ok_or("a cell has no color of its own")?;
    let last = kept.next_back().unwrap_or(first);
    Ok((first.start, last.start + last.length))
}
/// Where a progress cell begins and ends: its part that is done and the rest, between the gaps.
fn cell_bar(shot: &Shot, one: &Case, (x, y): (f64, f64)) -> Read<F> {
    let end = one.whole.width;
    let view = shot.color(x + 0.5, y);
    let (from, to) = span(&shot.runs(X, y, x, end), |run| run.color != view)?;
    Ok(seen! { start: from - x, end: end - to })
}
/// Below the header the tree draws its cells itself, without nodes: the marks of its arrow, of
/// the two numbers in the second column, and of the arrow of the sorted column.
fn tree(shot: &Shot, one: &Case) -> Read<F> {
    if one.source.contains("Spinner") {
        let spokes = [(120., 3.), (114., 9.), (120., 15.)];
        return Ok(seen! { spokes: spokes.map(|place| shot.paint(place)).to_vec() });
    }
    let Rect { width, height, .. } = one.whole;
    let Some(second) = one.first("button") else {
        // A tree without a header has no cell of a known place.
        return Ok(seen! { view: shot.paint((width - 10., height - 5.)) });
    };
    let below = second.height + 1.;
    let arrow = Rect {
        x: 0.,
        y: below,
        width: 20.,
        height: 20.,
    };
    let row = |at| Rect {
        x: second.x + 1.,
        y: below + at * 22.,
        width: 60.,
        height: 20.,
    };
    let bars = one.source.contains("Progress");
    let low = height - 5.;
    Ok(seen! {
        ..lined(shot, &[("view", 230., 45.), ("headerLine", 110., 30.5)]);
        arrow: shot.mark(arrow),
        fill: bars.then(|| shot.paint((second.x + 5., low))),
        track: bars.then(|| shot.paint((width - 5., low))),
        bar: bars.then(|| cell_bar(shot, one, (second.x, low))).transpose()?,
        numbers: (!bars).then(|| marks(shot, vec![row(0.), row(1.)])),
        sorted: one.first("sort-indicator").map(|head| shot.mark(head)),
    })
}
fn swatch(shot: &Shot, one: &Case) -> F {
    let inner = one.whole.inside(5.);
    seen! {
        ..boxed(shot, one);
        swatch: shot.paint(inner.centre()),
        swatchRadius: shot.radius(inner),
    }
}
/// The palette of the color chooser, or its editor: the corners of the color and of the field, and
/// a line of the plane where the plane is black.
fn chooser(shot: &Shot, one: &Case) -> Read<F> {
    let Some(plane) = one.first("plane") else {
        if one.first("grid").is_none() || one.first("label").is_none() {
            return Ok(F::object([]));
        }
        return Ok(seen! {
            radius: shot.radius(one.node("overlay")?),
            add: shot.paint((10., one.nth("box", 1)?.y + 5.)),
        });
    };
    let entry = one.node("entry")?;
    let lines = shot.runs(Y, plane.x + 0.5, plane.y, plane.y + plane.height);
    let line = lines.into_iter().find(|run| run.color != "#000000");
    Ok(seen! {
        swatchRadius: shot.radius(one.node("colorswatch")?),
        entry: shot.paint((entry.x + 5., entry.y + 3.5)),
        entryRadius: shot.radius(entry),
        line: line.map(|run| run.color),
    })
}
/// The frame of a window that the screen draws without a compositor, a key of the first row and
/// the buttons of the pages.
fn shortcuts_window(shot: &Shot, one: &Case) -> Read<F> {
    let key = one.nth("label", 1)?;
    let round = |node: &&Node| {
        let classes = node.fact.at("classes").items();
        let has = |class| classes.iter().any(|one| one.text() == Some(class));
        has("circular") && has("toggle")
    };
    let pages: Vec<_> = one
        .nodes
        .iter()
        .filter(round)
        .map(|node| node.frame)
        .collect();
    let pages = match pages[..] {
        [] => [None, None],
        [_] => return Err(format!("{} has one page", one.kind)),
        [on, off, ..] => [Some(on), Some(off)],
    };
    let [on, off] = pages.map(|page| page.map(|page| shot.paint((page.x + 16., page.y + 4.))));
    Ok(seen! {
        frame: &shot.runs(X, one.whole.height / 2., 0., 8.),
        key: shot.paint((key.x + 6., key.y + key.height / 2.)),
        keyLines: &shot.runs(Y, key.x + 8., key.y, key.y + key.height + 1.),
        keyRadius: shot.radius(key),
        header: shot.paint((one.whole.width / 4., 30.)),
        pageOn: on,
        pageOff: off,
    })
}
/// The dialog about an app: the frame of the window, the page that scrolls, and the name while it
/// is selected.
fn about_app(shot: &Shot, one: &Case) -> Read<F> {
    let name = one.labels.first().ok_or("an app has no name")?;
    let view = one.first("scrolledwindow");
    Ok(seen! {
        frame: &shot.runs(X, one.whole.height / 2., 0., 8.),
        selected: shot.paint((name.x + 1., name.y + 1.)),
        edge: view.map(|view| shot.paint((view.x + 10., view.y + 0.5))),
        view: view.map(|view| shot.paint((view.x + 3., view.y + 3.))),
    })
}
fn divided(shot: &Shot, one: &Case) -> F {
    let wide = one.number("wide").is_ok_and(|wide| wide != 0.);
    let along = if one.variant("vertical") { X } else { Y };
    seen! { lines: &shot.runs(along, 40., 0., if wide { 5. } else { 1. }) }
}
/// The list of applications in a line, and the row that is selected.
fn app_list(shot: &Shot, one: &Case) -> Read<F> {
    let frame = one.node("scrolledwindow")?;
    let right = frame.x + frame.width - 10.;
    Ok(seen! {
        edge: shot.paint((right, frame.y + 0.5)),
        view: shot.paint((right, frame.y + 3.)),
        chosen: one.first("row").map(|row| shot.paint((right, row.y + row.height / 2.))),
    })
}
/// The line between the two ends of the search, that around the list, and the chosen font.
fn font_list(shot: &Shot, one: &Case) -> Read<F> {
    let (button, frame) = (one.node("button")?, one.node("scrolledwindow")?);
    let chosen = one.nth("row", one.number("scrolled")? as usize)?;
    let middle = frame.width / 2.;
    Ok(seen! {
        joint: shot.paint((button.x + 0.5, button.height / 2.)),
        edge: shot.paint((middle, frame.y + 0.5)),
        chosen: shot.paint((middle, chosen.y + chosen.height / 2.)),
    })
}
/// The second cell of an icon view, which draws its cells itself, without nodes: the run of its
/// own color between the first and the third one, past its corners.
fn icon_cell(shot: &Shot, height: f64) -> Read<Rect> {
    let chosen = shot.color(90., 10.);
    let filled = |along, across, from, to| {
        let runs = shot.runs(along, across, from, to);
        span(&runs, |run| run.color == chosen).map(|(from, to)| (from, to - from))
    };
    let (x, width) = filled(X, 17., 70., 140.)?;
    let (y, height) = filled(Y, x + 10., 0., height)?;
    Ok(Rect {
        x,
        y,
        width,
        height,
    })
}
/// The view, and the chosen cell beside what it holds.
fn grid_view(shot: &Shot, one: &Case) -> Read<F> {
    let cell = match one.nth("child", 1) {
        Ok(cell) => cell,
        Err(_) => icon_cell(shot, one.whole.height)?,
    };
    let Rect {
        x,
        y,
        width,
        height,
    } = cell;
    Ok(seen! {
        view: shot.paint((1., 1.)),
        cell: seen! { x: x, y: y, width: width, height: height },
        chosen: shot.paint((x + width / 2., y + 2.)),
        radius: shot.radius(cell),
    })
}
fn scrollbar(shot: &Shot, one: &Case) -> Read<F> {
    let slider = one.nodes.iter().find(|node| node.name == "slider");
    let slider = slider.ok_or("scrollbar has no slider")?;
    let whole = one.whole;
    let usual = [whole.x, whole.y, whole.width, whole.height].map(Some);
    let thumb = slider.fact.field("content");
    let thumb = thumb.map_or(Ok(whole), |content| rect(content, usual))?;
    Ok(seen! { thumb: shot.paint(thumb.centre()), radius: shot.radius(thumb) })
}
fn segments(shot: &Shot, one: &Case) -> F {
    let paints = |left| {
        let buttons = one.all("button").into_iter();
        buttons
            .map(|button| shot.paint((button.x + left, 17.)))
            .collect::<Vec<_>>()
    };
    let attention = one.fact.at("numbers").has("attention") || one.source.contains("attention");
    let dot = Rect {
        x: 215.5,
        y: 1.,
        width: 14.,
        height: 12.,
    };
    seen! {
        fills: paints(20.),
        joints: paints(0.5).into_iter().skip(1).collect::<Vec<_>>(),
        radius: shot.radius(Rect { width: 134., ..one.whole }),
        dot: attention.then(|| shot.mark(dot)),
    }
}

/// What every theme is read for, or nothing for a kind that needs no picture.
fn usual(shot: &Shot, one: &Case) -> Read<Option<F>> {
    let mark = |name: &str| one.first(name).map(|frame| shot.mark(frame));
    let whole = one.whole;
    Ok(Some(match one.kind {
        "about-dialog" => about_app(shot, one)?,
        "app-picker" => app_list(shot, one)?,
        "alert-dialog" => dialog(shot, one)?,
        "button" | "icon-button" | "link" | "toggle-button" | "volume-button" => boxed(shot, one),
        "calendar" => calendar(shot, one)?,
        "checkbox" => choice(shot, one, "check")?,
        "color-button" => swatch(shot, one),
        "color-picker" => chooser(shot, one)?,
        "divider" => seen! { line: shot.paint(whole.centre()) },
        "drop-down-list" => {
            seen! { ..boxed(shot, one); arrow: shot.mark(one.node("arrow")?) }
        }
        "expander" => seen! { arrow: shot.mark(one.node("expander")?) },
        "gauge" => bar(shot, one, "block")?,
        "font-picker" => font_list(shot, one)?,
        "group-box" => seen! { edge: shot.paint((200., 0.5)), radius: shot.radius(whole) },
        "keyboard-shortcuts-window" => shortcuts_window(shot, one)?,
        "grid-list" => grid_view(shot, one)?,
        "list" => seen! { view: shot.paint((200., 10.)), arrow: mark("expander") },
        "list-row" => seen! { fill: shot.paint((200., 11.)) },
        "menu" | "popover" => popup(shot, one)?,
        "menu-bar" => lined(shot, &[("line", 150., 26.5), ("fill", 150., 10.)]),
        "menu-button" => seen! { ..boxed(shot, one); arrow: mark("arrow") },
        "message-bar" => seen! {
            ..lined(shot, &[("fill", 200., 20.), ("line", 200., 38.5)]);
            close: shot.mark(one.node("image")?),
        },
        "navigation-sidebar" => sidebar(shot, one)?,
        "number-field" => number(shot, one)?,
        "page" => page(shot, one)?,
        "pane-divider" => divided(shot, one),
        "password-field" | "search-field" | "text-field" => field(shot, one),
        "progress-bar" => bar(shot, one, "progress")?,
        "radio-button" => choice(shot, one, "radio")?,
        "scrollbar" => scrollbar(shot, one)?,
        "segmented-control" => segments(shot, one),
        "slider" => slider(shot, one)?,
        "switch" => toggle(shot, one)?,
        "tab-strip" => seen! { header: shot.paint((200., 20.)) },
        "table" => seen! {
            ..lined(shot, &[("view", 230., 15.), ("selected", 230., 47.), ("row", 230., 80.)]);
            sorted: mark("sort-indicator"),
        },
        "text-area" => seen! { fill: shot.paint(whole.centre()) },
        "title-bar" => lined(
            shot,
            &[("fill", 30., 20.), ("line", 30., 46.5), ("side", 0.5, 20.)],
        ),
        "tooltip" => seen! {
            edge: shot.paint((whole.width / 2., 0.5)),
            fill: shot.paint((4., whole.height / 2.)),
            radius: shot.radius(whole),
        },
        "toolbar" => lined(shot, &[("fill", 200., 24.), ("line", 200., 0.5)]),
        "tree" => tree(shot, one)?,
        "window" => seen! { frame: &shot.runs(X, whole.height - 30., 0., 8.) },
        "window-controls" => window_controls(shot, one)?,
        _ => return Ok(None),
    }))
}

const EDGE: f64 = 1.;
/// The paints down a box of GTK's own theme at `across` of it. Its boxes have an edge, a fill that
/// is graded from top to bottom, and a line below them.
fn column(shot: &Shot, Rect { x, y, height, .. }: Rect, across: f64) -> F {
    // Places in the fill: below the top edge, in the middle, and at and above the bottom edge.
    const NEAR: f64 = 0.25;
    const LOW: f64 = 1.25;
    let at = |down: f64| shot.paint((x + across, y + down));
    let low = height - EDGE;
    seen! {
        edge: vec![at(EDGE / 2.), at(height - EDGE / 2.)],
        fill: vec![at(EDGE + NEAR), at(height / 2.), at(low - LOW), at(low - NEAR)],
        below: at(height + EDGE / 2.),
    }
}
/// Where a knob that points at marks begins and ends down its middle.
fn pointed_span(shot: &Shot, knob: Rect) -> Vec<f64> {
    let downs = (0..(2. * knob.height + 4.) as u32).map(|at| knob.y - 1. + f64::from(at) / 2.);
    let mut inked = downs.filter(|down| shot.opacity(knob.x + knob.width / 2., *down) > 0.5);
    let first = inked.next().unwrap_or(f64::NAN);
    vec![first, inked.next_back().unwrap_or(first) + 0.5]
}
fn own_slider(shot: &Shot, one: &Case) -> Read<F> {
    if one.variant("vertical") {
        return Ok(F::object([]));
    }
    let (knob, trough) = (one.node("slider")?, one.node("trough")?);
    // A knob that points at marks is a shape in a larger node.
    let marked = one.first("indicator").is_some();
    Ok(seen! {
        column: column(shot, trough, trough.width - 10.),
        pointed: (marked && shot.pair.is_some()).then(|| pointed_span(shot, knob)),
        knobColumn: (!marked).then(|| column(shot, knob, knob.width / 2.)),
    })
}
/// What GTK's own theme shows of a control besides what every theme is read for.
fn own(shot: &Shot, one: &Case) -> Read<F> {
    let whole = one.whole;
    let paint = |x, y| shot.paint((x, y));
    let middle = |frame: Rect| column(shot, frame, frame.width / 2.);
    // Left of the text and the icons, right of the corner.
    let beside = || column(shot, whole, 7.);
    Ok(match one.kind {
        "button" | "toggle-button" | "icon-button" | "menu-button" | "drop-down-list"
        | "text-field" | "password-field" | "search-field" | "number-field" => {
            seen! { column: beside() }
        }
        "color-button" => seen! { column: beside(), swatchColumn: middle(whole.inside(5.)) },
        "calendar" => seen! { line: paint(100., 33.5) },
        "checkbox" => seen! { column: middle(one.node("check")?) },
        "radio-button" => seen! { column: middle(one.node("radio")?) },
        "switch" => {
            let knob = one.node("slider")?;
            let free = if knob.x == 0. { whole.width - 12. } else { 12. };
            seen! { column: column(shot, whole, free), knobColumn: middle(knob) }
        }
        "slider" => own_slider(shot, one)?,
        "segmented-control" => {
            let buttons = one.all("button").into_iter().take(2);
            seen! { columns: buttons.map(|frame| column(shot, frame, 20.)).collect::<Vec<_>>() }
        }
        "progress-bar" => {
            let trough = one.node("trough")?;
            seen! { column: column(shot, trough, trough.width - 10.) }
        }
        "title-bar" => seen! { column: column(shot, whole, 30.) },
        "menu" | "popover" => seen! { column: middle(one.node("contents")?) },
        "menu-bar" => seen! { edge: paint(150., 25.5) },
        "message-bar" => seen! { edge: paint(200., whole.height - EDGE / 2.) },
        "navigation-sidebar" => seen! { fill: paint(80., 2.) },
        "page" => seen! { tabLine: shot.runs(Y, 11., 25., 38.).last() },
        "scrollbar" => seen! { trough: paint(7., 150.) },
        "table" => seen! { headerLine: paint(230., 24.5), columnLine: paint(0.5, 5.) },
        "tree" => {
            let button = one.first("button");
            seen! {
                headerLine: button.map(|_| paint(110., 24.5)),
                columnLine: button.map(|button| paint(button.x + 0.5, 5.)),
            }
        }
        "text-area" => seen! { low: paint(100., whole.height - 2.) },
        "color-picker" => {
            let palette = one.first("plane").is_none() && one.first("grid").is_some();
            seen! { swatchLine: palette.then(|| paint(20., 0.5)) }
        }
        _ => F::object([]),
    })
}
/// What the picture of a control shows. `themed` is for GTK's own theme.
pub(crate) fn read(shot: &Shot, one: &Case, themed: bool) -> Read<Option<F>> {
    let Some(mut facts) = usual(shot, one)? else {
        return Ok(None);
    };
    if themed {
        spread(&mut facts, own(shot, one)?);
    }
    Ok(Some(facts))
}
