//! The navigation bars of two iOS screens while one comes over the other. The bars do not move
//! with their screens: each part of both flies above them on its own way, and a title turns into
//! the label of the back button. The ways are those of Flutter's public source.
use super::table::{Known, arguments_from, gap, gap_at};
use super::timing::{curve_of, curved, flipped};
use super::value::{
    count as number, finite, given, held as frames_held, is, keyword, moved, named, rec, same,
    scaled, spelled, truth, with,
};
use super::{Cx, F, Read};

/// What lies lower comes first.
const BELOW: [&str; 8] = [
    "background",
    "backChevron",
    "backLabel",
    "leading",
    "middle",
    "largeTitle",
    "trailing",
    "bottom",
];
const ABOVE: [&str; 8] = [
    "background",
    "leading",
    "backChevron",
    "backLabel",
    "middle",
    "largeTitle",
    "trailing",
    "bottom",
];

const NO_TEXT: &str = "The text style of a bar is not known";
const NO_PLACE: &str = "The place of a part of the bar is not known";

/// How the model writes a value of a way.
type Write = fn(&F) -> F;
fn as_number(value: &F) -> F {
    rec! {"kind" => "number", "value" => value}
}
fn as_length(value: &F) -> F {
    super::value::length(value, "px")
}
fn as_color(value: &F) -> F {
    rec! {"kind" => "color", "value" => value}
}
fn as_keyword(value: &F) -> F {
    rec! {"kind" => "keyword", "value" => value}
}
fn as_move(value: &F) -> F {
    let [x, y] = [0, 1].map(|axis| value.items().get(axis).and_then(F::number).unwrap_or(0.));
    moved(x, y)
}
fn as_scale(value: &F) -> F {
    let size = value.number().unwrap_or_default();
    scaled(size, size)
}
/// The properties of a text that the title takes from the label.
const TEXT: [(&str, Write); 5] = [
    ("fontSize", as_length),
    ("fontWeight", as_number),
    ("letterSpacing", as_length),
    ("color", as_color),
    ("fontFamily", as_keyword),
];

/// A value goes from one to the other in a part of the flight along a curve, or straight between
/// `stops`.
struct Way {
    property: String,
    part: Option<&'static str>,
    write: Write,
    from: F,
    to: F,
    over: [f64; 2],
    curve: F,
    stops: Option<Vec<(f64, F)>>,
}
fn linear() -> F {
    rec! {"kind" => "linear"}
}
fn way(property: &str, write: Write, from: F, to: F) -> Way {
    Way {
        property: property.to_owned(),
        part: None,
        write,
        from,
        to,
        over: [0., 1.],
        curve: linear(),
        stops: None,
    }
}
fn fades_out(end: f64, curve: &F) -> Way {
    Way {
        over: [0., end],
        curve: curve.clone(),
        ..way("opacity", as_number, F::numeric(1.), F::numeric(0.))
    }
}
fn fades_in(begin: f64, curve: &F) -> Way {
    Way {
        over: [begin, 1.],
        curve: curve.clone(),
        ..way("opacity", as_number, F::numeric(0.), F::numeric(1.))
    }
}
fn at(x: f64, y: f64) -> F {
    F::List(vec![F::numeric(x), F::numeric(y)])
}
fn moves(from: f64, to: f64, over: [f64; 2], curve: &F) -> Way {
    Way {
        part: Some("translate"),
        over,
        curve: curve.clone(),
        ..way("transform", as_move, at(from, 0.), at(to, 0.))
    }
}
const ALL: [f64; 2] = [0., 1.];

fn box_of(place: Option<&F>, what: &str) -> Read<[f64; 4]> {
    let sides: Option<Vec<f64>> = match place {
        Some(F::List(sides)) => sides.iter().map(|side| finite(Some(side))).collect(),
        _ => None,
    };
    sides
        .and_then(|sides| sides.try_into().ok())
        .or_gap_at(NO_PLACE, what)
}
fn part_of<'a>(bar: &'a F, role: &str) -> Option<&'a F> {
    bar.at("parts").field(role).filter(|v| truth(Some(v)))
}
fn is_large(bar: &F) -> bool {
    truth(bar.field("large"))
}
/// A large title hides the small one, unless the application wrote one.
fn shows_middle(bar: &F) -> bool {
    part_of(bar, "middle").is_some() && (!is_large(bar) || is(bar.field("userMiddle"), true))
}

/// The curves of the ways in the direction of the flight.
struct Curves {
    slide: F,
    header_below: F,
    header_above: F,
    ease_in: F,
    ease_out: F,
}
struct Flight<'a> {
    below: &'a F,
    above: &'a F,
    width_below: f64,
    width_above: f64,
    rtl: bool,
    forwards: bool,
    searchable: bool,
    curves: Curves,
}
struct Part {
    /// The part goes by the clock of the screens.
    screen: bool,
    tracks: Vec<Way>,
    /// The text changes its size, and the place it has in the bar does not.
    turns: bool,
}
fn flies(tracks: Vec<Way>) -> Part {
    Part {
        screen: false,
        tracks,
        turns: false,
    }
}
fn hidden() -> Part {
    let none = F::numeric(0.);
    flies(vec![way("opacity", as_number, none.clone(), none)])
}

impl Flight<'_> {
    fn side(&self) -> f64 {
        if self.rtl { -1. } else { 1. }
    }
    fn far_below(&self) -> f64 {
        self.side() * self.width_below
    }
    fn far_above(&self) -> f64 {
        self.side() * self.width_above
    }
    /// How far the text of one bar goes to the text of the other: its leading edge and the middle
    /// of its height until `arrives`, and the top of the text as long as its size changes. The
    /// label goes the same way to its own place.
    fn between(
        &self,
        from: Option<&F>,
        to: Option<&F>,
        arrives: f64,
        is_label: bool,
    ) -> Read<Vec<(f64, F)>> {
        let empty = rec! {};
        let (from, to) = (from.unwrap_or(&empty), to.unwrap_or(&empty));
        let [x, _, width, _] = box_of(from.field("box"), "from")?;
        let [to_x, _, target, _] = box_of(to.field("box"), "to")?;
        let text =
            |part: &F, what| box_of(given(part, "textBox").or_else(|| part.field("box")), what);
        let [_, top, _, high] = text(from, "from")?;
        let [_, end, _, low] = text(to, "to")?;
        let start = |bar: f64, left: f64, size: f64| {
            if self.rtl { bar - left - size } else { left }
        };
        let across = self.side()
            * (start(self.width_above, to_x, target) - start(self.width_below, x, width));
        let shrinks = (high - low) / 2.;
        let down = end - top - shrinks;
        // For the label the destination is the origin.
        let [dx, dy] = if is_label {
            [across, down + shrinks]
        } else {
            [0., 0.]
        };
        let stop = |offset: f64, x: f64, y: f64| (offset, at(x - dx, y - dy));
        let mut stops = vec![stop(0., 0., 0.)];
        if arrives < 1. {
            stops.push(stop(arrives, across, down + arrives * shrinks));
        }
        stops.push(stop(1., across, down + shrinks));
        Ok(stops)
    }
    /// The text of one bar takes the look of a text of the other on the way.
    fn restyled(&self, title: &str) -> Read<Vec<Way>> {
        let title = if title == "middle" {
            "title"
        } else {
            "largeTitle"
        };
        let from = self.below.at("styles").at(title);
        let to = self.above.at("styles").at("back");
        let (F::Record(_), F::Record(_)) = (from, to) else {
            return gap(NO_TEXT);
        };
        let mut ways = Vec::new();
        for (property, write) in TEXT {
            match (from.field(property), to.field(property)) {
                (from, to) if from.is_none() && to.is_none() => {}
                (Some(from), Some(to)) => {
                    let stays =
                        same(Some(from), Some(to)) && !matches!(from, F::List(_) | F::Record(_));
                    if !stays {
                        ways.push(way(property, write, from.clone(), to.clone()));
                    }
                }
                _ => return gap_at(NO_TEXT, property),
            }
        }
        Ok(ways)
    }
    /// A title on its way to the label of the back button. The label itself goes the same way,
    /// from the place and the look of the title.
    fn turned(&self, title: &str, fade: Way, is_label: bool) -> Read<Part> {
        let arrives = if title == "largeTitle" && self.forwards {
            0.7
        } else {
            1.
        };
        let stops = self.between(
            part_of(self.below, title),
            part_of(self.above, "backLabel"),
            arrives,
            is_label,
        )?;
        let moving = Way {
            stops: Some(stops),
            ..moves(0., 0., ALL, &linear())
        };
        let mut tracks = vec![moving, fade];
        tracks.extend(self.restyled(title)?);
        Ok(Part {
            screen: false,
            tracks,
            turns: true,
        })
    }
    /// The way of a part of the bar whose screen lies below the other one.
    fn below(&self, role: &str) -> Read<Option<Part>> {
        let Self { below, above, .. } = self;
        let Curves {
            slide,
            header_below,
            ease_out: out,
            ..
        } = &self.curves;
        let far = self.far_below();
        Ok(Some(match role {
            "background" => Part {
                screen: true,
                ..flies(vec![moves(0., -far, ALL, slide)])
            },
            "leading" => flies(vec![fades_out(0.4, out)]),
            "backChevron" | "trailing" => flies(vec![fades_out(0.6, out)]),
            "backLabel" => flies(vec![
                moves(0., -far / 2., ALL, &linear()),
                fades_out(0.2, out),
            ]),
            "middle" => {
                let user = truth(below.field("userMiddle"));
                let fade = fades_out(if user { 0.4 } else { 0.7 }, out);
                if !shows_middle(below) {
                    hidden()
                } else if part_of(above, "backLabel").is_some() {
                    self.turned("middle", fade, false)?
                } else if part_of(above, "leading").is_some() {
                    flies(vec![fade])
                } else {
                    hidden()
                }
            }
            "largeTitle" => {
                if !is_large(below) {
                    hidden()
                } else if part_of(above, "backLabel").is_some() {
                    self.turned("largeTitle", fades_out(0.6, out), false)?
                } else {
                    flies(vec![
                        moves(0., far / 4., ALL, &linear()),
                        fades_out(0.4, out),
                    ])
                }
            }
            "bottom" => {
                let mut tracks = vec![moves(0., -far, ALL, header_below)];
                if !self.searchable {
                    tracks.push(fades_out(0.8, header_below));
                }
                flies(tracks)
            }
            _ => return Ok(None),
        }))
    }
    /// The way of a part of the bar whose screen lies above the other one.
    fn above(&self, role: &str) -> Read<Option<Part>> {
        let Self {
            below,
            above,
            forwards,
            ..
        } = *self;
        let Curves {
            slide,
            header_above,
            ease_in,
            ..
        } = &self.curves;
        let far = self.far_above();
        Ok(Some(match role {
            "background" => Part {
                screen: true,
                ..flies(vec![moves(far, 0., ALL, slide)])
            },
            "leading" => flies(vec![fades_in(0.6, ease_in)]),
            "trailing" => flies(vec![fades_in(0.4, ease_in)]),
            // The first arrow of a stack grows as it comes, and goes sooner than the others.
            "backChevron" => {
                let first = part_of(below, "backChevron").is_none();
                let from = if first {
                    let arrow = part_of(above, "backChevron").and_then(|part| part.field("box"));
                    self.side() * 2. * box_of(arrow, "backChevron")?[2]
                } else {
                    0.
                };
                let over = if forwards { [0., 0.5] } else { [0.5, 1.] };
                let mut tracks = vec![moves(from, 0., over, &linear())];
                if first {
                    tracks.push(Way {
                        part: Some("scale"),
                        over: if forwards { [0., 0.2] } else { [0.8, 1.] },
                        ..way("transform", as_scale, F::numeric(0.), F::numeric(1.))
                    });
                }
                let begin = if first && !forwards { 0.9 } else { 0.4 };
                tracks.push(fades_in(begin, &linear()));
                Part {
                    screen: true,
                    ..flies(tracks)
                }
            }
            "backLabel" => {
                if is_large(below) {
                    self.turned("largeTitle", fades_in(0.4, ease_in), true)?
                } else if part_of(below, "middle").is_some() {
                    self.turned("middle", fades_in(0.3, ease_in), true)?
                } else {
                    hidden()
                }
            }
            // Its middle starts at the edge of the screen.
            "middle" if shows_middle(above) => {
                let title = part_of(above, "middle").and_then(|part| part.field("box"));
                let [x, _, width, _] = box_of(title, "middle")?;
                let bar = self.width_above;
                let start = if self.rtl { bar - x - width } else { x };
                let from = self.side() * (bar - width / 2. - start);
                flies(vec![
                    moves(from, 0., ALL, &linear()),
                    fades_in(0.25, ease_in),
                ])
            }
            "largeTitle" if is_large(above) => flies(vec![
                moves(far, 0., ALL, header_above),
                fades_in(0., header_above),
            ]),
            "middle" | "largeTitle" => hidden(),
            "bottom" => {
                let mut tracks = vec![moves(far, 0., ALL, header_above)];
                if !self.searchable {
                    tracks.push(fades_in(0., header_above));
                }
                flies(tracks)
            }
            _ => return Ok(None),
        }))
    }
}

/// The keyframes of a way, or of the way back.
fn keyframes(way: &Way, forwards: bool) -> Vec<F> {
    let frame = |offset: f64, value: &F, easing: Option<F>| {
        let composition = way.part.map(|_| "accumulate");
        rec! {
            "offset" => offset,
            "value" => (way.write)(value),
            "easing" => easing,
            "composition" => composition,
        }
    };
    if let Some(stops) = &way.stops {
        let there = stops
            .iter()
            .map(|(offset, value)| frame(*offset, value, None));
        if forwards {
            return there.collect();
        }
        return stops
            .iter()
            .rev()
            .map(|(offset, value)| frame(1. - offset, value, None))
            .collect();
    }
    let [begin, end] = way.over;
    let (first, last, start, stop, easing) = if forwards {
        (&way.from, &way.to, begin, end, way.curve.clone())
    } else {
        let back = flipped(way.curve.clone());
        (&way.to, &way.from, 1. - end, 1. - begin, back)
    };
    let mut frames = Vec::new();
    if start > 0. {
        frames.push(frame(0., first, None));
    }
    frames.push(frame(start, first, curved(easing)));
    frames.push(frame(stop, last, None));
    if stop < 1. {
        frames.push(frame(1., last, None));
    }
    frames
}

fn held(property: &str, value: F) -> F {
    rec! {"property" => property, "keyframes" => frames_held(&value)}
}

/// The animations of one part of a bar, which the fact names by its `role`. `side` says whether
/// its screen lies `below` or `above` the other one, and `bars` gives both.
pub(super) fn flying_bar_motion(c: &Cx, platform: &str, rule: &F, fact: &F) -> Read<Vec<F>> {
    let values = arguments_from(rule, fact)?;
    if !is(named(&values, rule.at("flies")), true) {
        return Ok(vec![]);
    }
    let bars = fact.at("bars");
    let (below, above) = (bars.at("below"), bars.at("above"));
    let widths = [below, above].map(|bar| finite(bar.field("width")));
    let [Some(width_below), Some(width_above)] = widths else {
        return gap("The two navigation bars are not known");
    };
    let [side, role] = ["side", "role"].map(|key| fact.string(key).unwrap_or("undefined"));
    let order = match side {
        "below" => BELOW.iter().position(|one| *one == role),
        "above" => ABOVE
            .iter()
            .position(|one| *one == role)
            .map(|place| place + BELOW.len()),
        _ => None,
    };
    let words = ["side", "role"].map(|key| match given(fact, key) {
        Some(word) => spelled(Some(word)),
        None => String::new(),
    });
    let not_known = words.join(" ");
    let order = order.or_gap_at("The part of the bar is not known", &not_known)?;
    let is_background = role == "background";
    if is_background && is(bars.at(side).field("background"), false) {
        return Ok(vec![]);
    }
    let curve = |name: &str| curve_of(platform, rule.at("curves").field(name));
    let mut animations = Vec::new();
    for phase in ["enter", "exit"] {
        let forwards = (phase == "enter") == (side == "above");
        // These curves run the same way in both directions.
        let same_way = |name: &str| {
            let curve = curve(name)?;
            Read::Ok(if forwards { curve } else { flipped(curve) })
        };
        let searchable = |bar: &F| is(bar.field("searchable"), true);
        let flight = Flight {
            below,
            above,
            width_below,
            width_above,
            rtl: c.rtl,
            forwards,
            searchable: searchable(below) && searchable(above),
            curves: Curves {
                slide: same_way("screen")?,
                header_below: same_way("headerBelow")?,
                header_above: same_way("headerAbove")?,
                ease_in: curve("in")?,
                ease_out: curve("out")?,
            },
        };
        let part = if side == "below" {
            flight.below(role)?
        } else {
            flight.above(role)?
        };
        let Part {
            screen,
            tracks,
            turns,
        } = part.or_gap_at("The part of the bar is not known", &not_known)?;
        let mut all: Vec<F> = tracks
            .iter()
            .map(|way| {
                rec! {
                    "property" => way.property.as_str(),
                    "part" => way.part,
                    "keyframes" => keyframes(way, forwards),
                }
            })
            .collect();
        // A bar whose border the flight draws has that of the bar above.
        if is_background && !same(below.field("border"), above.field("border")) {
            let none = F::Text("#00000000".into());
            all.push(held(
                "borderBottomColor",
                as_color(given(above, "border").unwrap_or(&none)),
            ));
        }
        if turns {
            all.push(held("whiteSpace", keyword("nowrap")));
        }
        all.push(held("topLayer", keyword("painted")));
        all.push(held("zIndex", number(order as f64)));
        let flight = if screen {
            None
        } else {
            curved(curve("flight")?)
        };
        let animation = rec! {
            "trigger" => rec!{"kind" => "presence", "phase" => phase},
            "timing" => rec!{
                "durationMs" => named(&values, rule.at("duration")),
                "easing" => flight,
            },
            "tracks" => all,
        };
        animations.push(if turns {
            let geometry = rec! {"changes" => "both", "holds" => true};
            with(&animation, rec! {"geometry" => geometry})
        } else {
            animation
        });
    }
    Ok(animations)
}
