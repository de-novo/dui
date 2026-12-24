//! What a control hands to the controls inside it. The size and the disabled state of a
//! segmented control, for example, are those of each of its segments.
use super::{Chain, Looks};
use crate::source_model::{Control, ControlState, Element, Node};
use std::collections::BTreeMap;

pub(super) fn hand_down(element: &mut Element, looks: &Looks) -> Result<(), String> {
    let Some(control) = element.control.as_deref() else {
        return Ok(());
    };
    let chain = Chain::new(looks.chain(&control.look));
    let Some((_, look)) = chain.control(&control.kind) else {
        return Ok(());
    };
    let mut handed = Handed::default();
    for name in &look.hands {
        handed.add(name, control)?;
    }
    let (mut controls, mut plain) = (Vec::new(), Vec::new());
    for child in &mut element.children {
        let Node::Element(child) = child else {
            continue;
        };
        if child.control.is_some() {
            controls.extend(&mut child.control);
        } else {
            plain.push(child);
        }
    }
    for child in plain {
        handed.count_in(child);
    }
    let last = controls.len().saturating_sub(1);
    let chosen: Vec<_> = controls
        .iter()
        .map(|inner| inner.state.contains(&ControlState::Selected))
        .collect();
    for (index, inner) in controls.into_iter().enumerate() {
        let place = Place {
            first: index == 0,
            last: index == last,
            before_chosen: chosen.get(index + 1).is_some_and(|one| *one),
        };
        handed.give(inner, &place);
    }
    Ok(())
}

/// What a look says that a control hands down.
#[derive(Default)]
struct Handed {
    states: Vec<ControlState>,
    numbers: Vec<(String, f64)>,
    size: Option<String>,
    variant: Option<String>,
    places: Vec<&'static str>,
}

/// Where a control stands among those beside it.
struct Place {
    first: bool,
    last: bool,
    before_chosen: bool,
}

impl Handed {
    /// Adds one entry of `hands`: `size`, `variant` with the one a control without any has
    /// (`variant:inset`), a number (`number:lines`) or one it always gives (`number:barred=1`),
    /// the places `first`, `last` and `before-chosen`, or a state. ` if variant:inset|plain`
    /// after it hands it down only in a control of one of these variants, and ` if selected`
    /// only in one with that state. `slot:title` asks for something in that slot, and `!` turns a
    /// condition around; of several with spaces between them all have to hold.
    fn add(&mut self, name: &str, control: &Control) -> Result<(), String> {
        if let Some((name, conditions)) = name.split_once(" if ") {
            for condition in conditions.split(' ') {
                if !holds(condition, control)? {
                    return Ok(());
                }
            }
            return self.add(name, control);
        }
        match name.split_once(':') {
            None if name == "size" => self.size = control.size.clone(),
            None if name == "variant" => self.variant = control.variant.clone(),
            Some(("variant", assumed)) => {
                let own = control.variant.clone();
                self.variant = own.or_else(|| Some(assumed.to_owned()));
            }
            Some(("number", number)) if number.contains('=') => {
                let given = number.split_once('=');
                let given = given.and_then(|(name, value)| Some((name, value.parse().ok()?)));
                let (name, value) = given.ok_or_else(|| format!("no number in {number}"))?;
                self.numbers.push((name.to_owned(), value));
            }
            Some(("number", number)) => {
                let found = control.numbers.get_key_value(number);
                self.numbers
                    .extend(found.map(|(name, value)| (name.clone(), *value)));
            }
            None if name == "first" => self.places.push("first"),
            None if name == "last" => self.places.push("last"),
            None if name == "before-chosen" => self.places.push("before-chosen"),
            _ => {
                let state = ControlState::named(name)
                    .ok_or_else(|| format!("no control hands down {name}"))?;
                self.states.extend(control.state.get(&state).copied());
            }
        }
        Ok(())
    }

    /// Gives the numbers to the controls that stand in an element which is none, such as the view
    /// around the label in a cell. Such an element has no size, state or variant to hand on.
    fn count_in(&self, element: &mut Element) {
        for child in &mut element.children {
            let Node::Element(child) = child else {
                continue;
            };
            let Some(inner) = child.control.as_mut() else {
                self.count_in(child);
                continue;
            };
            for (name, value) in self.numbers.iter().cloned() {
                inner.numbers.entry(name).or_insert(value);
            }
        }
    }

    fn give(&self, inner: &mut Control, place: &Place) {
        inner.state.extend(&self.states);
        let stands = |name: &&str| match *name {
            "first" => place.first,
            "last" => place.last,
            _ => place.before_chosen,
        };
        let places = self.places.iter().filter(|name| stands(name));
        let places = places.map(|name| ((*name).to_owned(), 1.0));
        for (name, value) in self.numbers.iter().cloned().chain(places) {
            inner.numbers.entry(name).or_insert(value);
        }
        inner.size = inner.size.take().or_else(|| self.size.clone());
        inner.variant = inner.variant.take().or_else(|| self.variant.clone());
    }
}

/// Whether a control has one of the variants `variant:inset|plain`, something in one of the slots
/// `slot:title|subtitle`, or the state of that name.
fn holds(condition: &str, control: &Control) -> Result<bool, String> {
    if let Some(other) = condition.strip_prefix('!') {
        return Ok(!holds(other, control)?);
    }
    if let Some(slots) = condition.strip_prefix("slot:") {
        let is_filled = |slot: &str| control.slots.get(slot).is_some_and(|one| !one.is_empty());
        return Ok(slots.split('|').any(is_filled));
    }
    if let Some(variants) = condition.strip_prefix("variant:") {
        let own = control.variant.as_deref();
        return Ok(variants.split('|').any(|one| Some(one) == own));
    }
    let state = ControlState::named(condition);
    let state = state.ok_or_else(|| format!("no control hands something down if {condition}"))?;
    Ok(control.state.contains(&state))
}

/// What the parts of a repetition can ask about a node of the repeated slot.
#[derive(Default)]
pub(super) struct Item {
    kind: Option<String>,
    selected: bool,
    numbers: BTreeMap<String, f64>,
}

impl Item {
    pub(super) fn of(node: &Node) -> Self {
        let Node::Element(element) = node else {
            return Self::default();
        };
        element
            .control
            .as_ref()
            .map_or_else(Self::default, |one| Self {
                kind: Some(one.kind.clone()),
                selected: one.state.contains(&ControlState::Selected),
                numbers: one.numbers.clone(),
            })
    }

    /// `selected`, a number it has (`has:lines`), or the kind of the control.
    pub(super) fn is(&self, name: &str) -> bool {
        if let Some(number) = name.strip_prefix("has:") {
            return self.numbers.contains_key(number);
        }
        match name {
            "selected" => self.selected,
            kind => self.kind.as_deref() == Some(kind),
        }
    }

    /// A number of the control, or none of it where the app states no such number.
    pub(super) fn number(&self, name: &str) -> f64 {
        self.numbers.get(name).copied().unwrap_or_default()
    }
}
