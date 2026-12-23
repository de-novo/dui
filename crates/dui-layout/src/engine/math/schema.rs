//! Which layout each element of a formula has, and what it says about operators.

use super::{
    attribute::{Length, boolean, length},
    edges::Styled,
    enlarge::{Ask, Target},
    fraction,
    limits::{self, Kind, Mark},
    metrics::Arrangement,
    operator::{Core, Form},
    part::{Content, Part},
    prepare::Setter,
    row::{self, Item},
    scripts::{self, Pair},
};
use dui_core::source_model::{self as sm, StyleProperty as P};

/// How the parts of an element are arranged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Schema {
    Row,
    Padded,
    Fraction,
    /// The scripts of a base: a lower one, an upper one or both.
    Scripts(bool, bool),
    /// The parts under and over a base.
    Limits(bool, bool),
    /// Columns of scripts, with those before the base from this part on.
    Columns(Option<usize>),
    /// A row under a root sign, or a base under it and its index.
    Root {
        index: bool,
    },
}

impl Schema {
    /// Whether the parts are in a row, which operators in it stretch to.
    fn is_row(self) -> bool {
        matches!(self, Self::Row | Self::Padded | Self::Root { index: false })
    }

    /// Whether an operator in the parts stretches to what is beside the whole. In Chrome 161
    /// the base of scripts, the top of a fraction and what is in `mpadded` do not.
    fn passes_on(self) -> bool {
        matches!(self, Self::Row | Self::Limits(..))
    }
}

/// The columns of `mmultiscripts`, when the element has pairs of scripts on each side
/// (§3.4.3).
fn columns(parts: &[Part]) -> Option<Schema> {
    let divides = |part: &Part| part.element.tag == "mprescripts";
    let divider = parts.iter().position(divides);
    let after = divider.unwrap_or(parts.len());
    let before = divider.map_or(0, |at| parts.len() - at - 1);
    let once = parts.iter().filter(|part| divides(part)).count() <= 1;
    (once && after % 2 == 1 && before % 2 == 0).then_some(Schema::Columns(divider))
}

fn schema(tag: &str, parts: &[Part]) -> Schema {
    let count = parts.len();
    match tag {
        "mpadded" => Schema::Padded,
        "mfrac" if count == 2 => Schema::Fraction,
        "msub" if count == 2 => Schema::Scripts(true, false),
        "msup" if count == 2 => Schema::Scripts(false, true),
        "msubsup" if count == 3 => Schema::Scripts(true, true),
        "munder" if count == 2 => Schema::Limits(true, false),
        "mover" if count == 2 => Schema::Limits(false, true),
        "munderover" if count == 3 => Schema::Limits(true, true),
        "mmultiscripts" => columns(parts).unwrap_or(Schema::Row),
        "msqrt" => Schema::Root { index: false },
        "mroot" if count == 2 => Schema::Root { index: true },
        _ => Schema::Row,
    }
}

/// Whether the first child decides what operator the element is (§3.2.4.1): it is a fraction
/// or has scripts.
fn led(tag: &str) -> bool {
    matches!(
        tag,
        "mfrac" | "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover" | "mmultiscripts"
    )
}

fn root_sign(tag: &str) -> bool {
    matches!(tag, "msqrt" | "mroot")
}

/// Gives the operators among the parts the form of their place (§3.2.4.2). As in Chrome, spaces
/// count as operands here, scripts and fractions are rows like any other, and the innermost
/// element decides.
fn place_operators(parts: &mut [Part]) {
    let last = parts.len().saturating_sub(1);
    for (index, part) in parts.iter_mut().enumerate() {
        let Some(core) = part.core.as_mut().filter(|core| core.placed.is_none()) else {
            continue;
        };
        core.placed = Some(if last == 0 {
            Form::Infix
        } else if index == 0 {
            Form::Prefix
        } else if index == last {
            Form::Postfix
        } else {
            Form::Infix
        });
    }
}

/// The part that makes the whole element an operator, if any.
fn embellished(tag: &str, parts: &[Part]) -> Option<usize> {
    if led(tag) {
        return parts.first()?.core.is_some().then_some(0);
    }
    let mut operators = parts
        .iter()
        .enumerate()
        .filter(|(_, part)| part.core.is_some());
    let (index, _) = operators.next()?;
    let alone = operators.next().is_none()
        && parts
            .iter()
            .enumerate()
            .all(|(at, part)| at == index || part.space);
    alone.then_some(index)
}

/// Whether the operator a part stands for stretches along the line or, with `false`, across it.
fn stretches(part: &Part) -> Option<bool> {
    let core = part.core.as_ref()?;
    core.properties().stretchy.then(|| core.along_line())
}

/// What operators stretch to beside these parts: along the line their width, across it their
/// height.
fn largest<'a>(along: bool, parts: impl Iterator<Item = &'a Part>) -> Target {
    if along {
        return Target::Inline(parts.map(|part| part.metrics.width).fold(0.0, f64::max));
    }
    let (ascent, descent) = parts.fold((0.0_f64, 0.0_f64), |(ascent, descent), part| {
        let size = part.metrics;
        (ascent.max(size.ascent), descent.max(size.descent))
    });
    Target::Block { ascent, descent }
}

impl Setter<'_> {
    /// The content of an element whose parts are elements.
    pub(super) fn arranged(
        &mut self,
        element: &sm::Element,
        own: Styled<'_>,
        target: Option<Target>,
    ) -> Content {
        let tag = element.tag.as_str();
        let (mut parts, sources, others) = self.parts(&element.children, own);
        place_operators(&mut parts);
        let operator = embellished(tag, &parts);
        // What is under a root sign is a row of its own, and may be an operator.
        let spaced = operator.is_none();
        let operator = operator.filter(|_| !root_sign(tag));
        let schema = schema(tag, &parts);
        self.enlarge(&mut parts, &sources, own, schema, operator.zip(target));
        let (arrangement, sign) = if let Schema::Root { index } = schema {
            self.root(element, own, &parts, (index, spaced))
        } else {
            (self.arrange(element, own, &parts, spaced), None)
        };
        Content {
            core: operator.and_then(|index| parts[index].core.clone()),
            space: !led(tag) && !root_sign(tag) && parts.iter().all(|part| part.space),
            arrangement,
            sign,
            parts,
            others,
            ..Content::default()
        }
    }

    /// Lays the operators out again that look different at their place, now that the parts
    /// beside them are known (§3.3.1.1 and §3.4.2.2). In a part that is an operator itself only
    /// that one stretches, to what is beside the part.
    fn enlarge(
        &mut self,
        parts: &mut [Part],
        sources: &[&sm::Element],
        own: Styled<'_>,
        schema: Schema,
        given: Option<(usize, Target)>,
    ) {
        let given = given.filter(|_| schema.passes_on());
        if let Some((index, target)) = given {
            self.again(&mut parts[index], sources[index], own, Some(target));
        }
        let given = given.map(|(index, _)| index);
        let along = matches!(schema, Schema::Limits(..));
        let asks = along || (schema.is_row() && given.is_none());
        let stretchy = |(at, part): (usize, &Part)| {
            asks && given != Some(at) && stretches(part) == Some(along)
        };
        let stretchy: Vec<bool> = parts.iter().enumerate().map(stretchy).collect();
        if !stretchy.contains(&false) {
            // Nothing says how large they are to be: the largest of them does, each as small
            // as it can be.
            let nothing = largest(along, std::iter::empty());
            for (part, source) in parts.iter_mut().zip(sources) {
                self.again(part, source, own, Some(nothing));
            }
        }
        let all = !stretchy.contains(&false);
        let sized = parts
            .iter()
            .zip(&stretchy)
            .filter(|(_, stretchy)| all || !**stretchy);
        let target = largest(along, sized.map(|(part, _)| part));
        for (index, stretchy) in stretchy.into_iter().enumerate() {
            let core = parts[index].core.as_ref();
            let differs = stretchy || core.is_some_and(Core::looks_by_form);
            if differs && given != Some(index) {
                let target = stretchy.then_some(target);
                self.again(&mut parts[index], sources[index], own, target);
            }
        }
    }

    /// Lays a part out again with what is now known of the operator in it.
    fn again(
        &mut self,
        part: &mut Part,
        source: &sm::Element,
        own: Styled<'_>,
        target: Option<Target>,
    ) {
        let form = part.core.as_ref().and_then(|core| core.placed);
        if let Some(mut again) = self.part(source, own, Ask { target, form }) {
            if let Some(core) = &mut again.core {
                core.placed = form;
            }
            *part = again;
        }
    }

    fn arrange(
        &mut self,
        element: &sm::Element,
        own: Styled<'_>,
        parts: &[Part],
        spaced: bool,
    ) -> Arrangement {
        let metrics = |index: usize| parts[index].metrics;
        match schema(&element.tag, parts) {
            Schema::Row | Schema::Root { .. } => in_row(parts, element.tag == "math" || spaced),
            Schema::Padded => padded(element, own, in_row(parts, spaced)),
            Schema::Fraction => {
                let font = self.font(own);
                let units = (own.env, own.font_size());
                let rule = font.fraction_rule_thickness;
                let thickness = length(element, "linethickness", units)
                    .and_then(|length| length.px(rule))
                    .unwrap_or(rule);
                fraction::arrange([metrics(0), metrics(1)], &font, own.display(), thickness)
            }
            Schema::Scripts(sub, sup) => self.scripts(own, parts, (sub, sup)),
            Schema::Limits(under, over) => {
                let core = parts[0].core.as_ref();
                let properties = core.map(|core| core.properties());
                if properties.is_some_and(|own| own.movable_limits) && !own.display() {
                    return self.scripts(own, parts, (under, over));
                }
                let kind = match (core, properties) {
                    (_, Some(own)) if own.large => Kind::Large,
                    (Some(core), Some(own)) if own.stretchy && core.along_line() => Kind::Along,
                    (_, _) => Kind::Plain,
                };
                let mark = |index: usize, attribute: &str| Mark {
                    metrics: metrics(index),
                    accent: boolean(element, attribute) == Some(true),
                };
                limits::arrange(
                    metrics(0),
                    kind,
                    under.then(|| mark(1, "accentunder")),
                    over.then(|| mark(parts.len() - 1, "accent")),
                    &self.font(own),
                )
            }
            Schema::Columns(divider) => self.columns(own, parts, divider),
        }
    }

    fn scripts(
        &mut self,
        own: Styled<'_>,
        parts: &[Part],
        (sub, sup): (bool, bool),
    ) -> Arrangement {
        let pair = Pair {
            sub: sub.then(|| parts[1].metrics),
            sup: sup.then(|| parts[parts.len() - 1].metrics),
        };
        let cramped = own.word(P::MathShift) == Some("compact");
        let base = (parts[0].metrics, parts[0].italic);
        scripts::arrange(base, &[pair], &[], &self.font(own), cramped)
    }

    fn columns(&mut self, own: Styled<'_>, parts: &[Part], divider: Option<usize>) -> Arrangement {
        let pairs = |parts: &[Part]| -> Vec<Pair> {
            parts
                .as_chunks::<2>()
                .0
                .iter()
                .map(|[sub, sup]| Pair {
                    sub: Some(sub.metrics),
                    sup: Some(sup.metrics),
                })
                .collect()
        };
        let after = pairs(&parts[1..divider.unwrap_or(parts.len())]);
        let before = divider.map_or_else(Vec::new, |at| pairs(&parts[at + 1..]));
        let cramped = own.word(P::MathShift) == Some("compact");
        let base = (parts[0].metrics, parts[0].italic);
        let mut out = scripts::arrange(base, &after, &before, &self.font(own), cramped);
        if let Some(at) = divider {
            // The divider itself is an empty box at the base.
            out.places.insert(at, out.places[0]);
        }
        out
    }
}

pub(super) fn in_row(parts: &[Part], spaced: bool) -> Arrangement {
    let items: Vec<Item> = parts
        .iter()
        .map(|part| Item {
            metrics: part.metrics,
            spaces: part.core.as_ref().map(|core| {
                let properties = core.properties();
                (properties.before, properties.after)
            }),
        })
        .collect();
    row::arrange(&items, spaced)
}

/// `mpadded`: a row in a box of the size its attributes ask for (§3.3.6). Its width is a
/// declared one.
fn padded(element: &sm::Element, own: Styled<'_>, mut row: Arrangement) -> Arrangement {
    let units = (own.env, own.font_size());
    let asked = |name: &str| length(element, name, units).and_then(Length::absolute);
    let sized = |name: &str, inner: f64| asked(name).map_or(inner, |px| px.max(0.0));
    row.size.ascent = sized("height", row.size.ascent);
    row.size.descent = sized("depth", row.size.descent);
    let right = asked("lspace").map_or(0.0, |px| px.max(0.0));
    let up = asked("voffset").unwrap_or(0.0);
    for place in &mut row.places {
        place.x += right;
        place.down -= up;
    }
    row
}
