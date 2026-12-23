//! Which layout each element of a formula has, and what it says about operators.

use super::{
    attribute::{Length, boolean, length},
    edges::Styled,
    fraction,
    limits::{self, Kind, Mark},
    metrics::{Arrangement, Metrics},
    operator::Form,
    part::{Content, Part},
    prepare::{Setter, Stretch},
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

/// Gives the operators of a row the form of their place (§3.2.4.2). As in Chrome, spaces
/// count as operands here, and the innermost row decides.
fn place_operators(tag: &str, parts: &mut [Part]) {
    let last = parts.len().saturating_sub(1);
    let leads = led(tag);
    for (index, part) in parts.iter_mut().enumerate() {
        let Some(core) = part.core.as_mut().filter(|core| core.placed.is_none()) else {
            continue;
        };
        core.placed = match (leads, index) {
            (true, 0) => None,
            (true, _) => Some(Form::Postfix),
            (false, _) if last == 0 => Some(Form::Infix),
            (false, 0) => Some(Form::Prefix),
            (false, index) if index == last => Some(Form::Postfix),
            (false, _) => Some(Form::Infix),
        };
    }
}

/// The part that makes the whole element an operator, if any.
fn embellished(tag: &str, parts: &[Part]) -> Option<usize> {
    if led(tag) {
        return parts.first()?.core.is_some().then_some(0);
    }
    if root_sign(tag) {
        return None;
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

impl Setter<'_> {
    /// The content of an element whose parts are elements.
    pub(super) fn arranged(
        &mut self,
        element: &sm::Element,
        own: Styled<'_>,
        stretch: Option<Stretch>,
    ) -> Content {
        let tag = element.tag.as_str();
        let (mut parts, sources, others) = self.parts(&element.children, own);
        place_operators(tag, &mut parts);
        let operator = embellished(tag, &parts);
        self.stretch(&mut parts, &sources, own, (operator, stretch, led(tag)));
        let arrangement = self.arrange(element, own, &parts, operator.is_some());
        if root_sign(tag) {
            let reason = "display: the root sign is not drawn";
            self.notes.reason(&element.id, reason);
        }
        Content {
            core: operator.and_then(|index| parts[index].core.clone()),
            space: !led(tag) && !root_sign(tag) && parts.iter().all(|part| part.space),
            arrangement,
            parts,
            others,
            baseline: None,
        }
    }

    /// Lays the operators that stretch out again, now that the parts beside them are known
    /// (§3.3.1.1). In a part that is an operator itself only that one stretches, to what is
    /// beside the part.
    fn stretch(
        &mut self,
        parts: &mut [Part],
        sources: &[&sm::Element],
        own: Styled<'_>,
        (operator, stretch, leads): (Option<usize>, Option<Stretch>, bool),
    ) {
        if let Some(index) = operator
            && let Some(stretch) = stretch
        {
            self.stretch_one(parts, sources, own, (index, stretch));
            return;
        }
        if leads {
            return;
        }
        let stretches: Vec<Option<bool>> = parts
            .iter()
            .map(|part| {
                let core = part.core.as_ref()?;
                let properties = core.properties();
                (properties.stretchy && !core.along_line()).then_some(properties.symmetric)
            })
            .collect();
        let beside: Vec<Metrics> = parts
            .iter()
            .zip(&stretches)
            .filter(|(_, stretches)| stretches.is_none())
            .map(|(part, _)| part.metrics)
            .collect();
        let most = |edge: fn(&Metrics) -> f64| beside.iter().map(edge).fold(0.0, f64::max);
        let (ascent, descent) = (most(|part| part.ascent), most(|part| part.descent));
        for (index, symmetric) in stretches.into_iter().enumerate() {
            if let Some(symmetric) = symmetric {
                let target = Stretch {
                    ascent,
                    descent,
                    symmetric,
                };
                self.stretch_one(parts, sources, own, (index, target));
            }
        }
    }

    fn stretch_one(
        &mut self,
        parts: &mut [Part],
        sources: &[&sm::Element],
        own: Styled<'_>,
        (index, stretch): (usize, Stretch),
    ) {
        let (Some(part), Some(source)) = (parts.get_mut(index), sources.get(index)) else {
            return;
        };
        let placed = part.core.as_ref().and_then(|core| core.placed);
        if let Some(mut again) = self.part(source, own, Some(stretch)) {
            if let Some(core) = &mut again.core {
                core.placed = placed;
            }
            *part = again;
        }
    }

    fn arrange(
        &mut self,
        element: &sm::Element,
        own: Styled<'_>,
        parts: &[Part],
        operator: bool,
    ) -> Arrangement {
        let metrics = |index: usize| parts[index].metrics;
        match schema(&element.tag, parts) {
            Schema::Row => in_row(parts, element.tag == "math" || !operator),
            Schema::Padded => padded(element, own, in_row(parts, !operator)),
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
        scripts::arrange(parts[0].metrics, &[pair], &[], &self.font(own), cramped)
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
        let mut out = scripts::arrange(parts[0].metrics, &after, &before, &self.font(own), cramped);
        if let Some(at) = divider {
            // The divider itself is an empty box at the base.
            out.places.insert(at, out.places[0]);
        }
        out
    }
}

fn in_row(parts: &[Part], spaced: bool) -> Arrangement {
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
