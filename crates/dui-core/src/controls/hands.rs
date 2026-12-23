//! What a control hands to the controls inside it. The size and the disabled state of a
//! segmented control, for example, are those of each of its segments.
use super::{Chain, Looks};
use crate::source_model::{Control, ControlState, Element, Node};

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
    let controls: Vec<_> = element
        .children
        .iter_mut()
        .filter_map(|child| {
            let Node::Element(child) = child else {
                return None;
            };
            child.control.as_mut()
        })
        .collect();
    let last = controls.len().saturating_sub(1);
    for (index, inner) in controls.into_iter().enumerate() {
        handed.give(inner, index == 0, index == last);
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
    first: bool,
    last: bool,
}

impl Handed {
    /// Adds one entry of `hands`: `size`, `variant` with the one a control without any has
    /// (`variant:inset`), a number (`number:lines`) or one it always gives (`number:barred=1`),
    /// the places `first` and `last`, or a state.
    fn add(&mut self, name: &str, control: &Control) -> Result<(), String> {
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
            None if name == "first" => self.first = true,
            None if name == "last" => self.last = true,
            _ => {
                let state = ControlState::named(name)
                    .ok_or_else(|| format!("no control hands down {name}"))?;
                self.states.extend(control.state.get(&state).copied());
            }
        }
        Ok(())
    }

    fn give(&self, inner: &mut Control, first: bool, last: bool) {
        inner.state.extend(&self.states);
        let places = [("first", self.first && first), ("last", self.last && last)];
        let places = places.into_iter().filter(|(_, stands)| *stands);
        let places = places.map(|(name, _)| (name.to_owned(), 1.0));
        for (name, value) in self.numbers.iter().cloned().chain(places) {
            inner.numbers.entry(name).or_insert(value);
        }
        inner.size = inner.size.take().or_else(|| self.size.clone());
        inner.variant = inner.variant.take().or_else(|| self.variant.clone());
    }
}

/// What the parts of a repetition can ask about a node of the repeated slot.
#[derive(Default)]
pub(super) struct Item {
    kind: Option<String>,
    selected: bool,
    numbers: Vec<String>,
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
                numbers: one.numbers.keys().cloned().collect(),
            })
    }

    /// `selected`, a number it has (`has:lines`), or the kind of the control.
    pub(super) fn is(&self, name: &str) -> bool {
        if let Some(number) = name.strip_prefix("has:") {
            return self.numbers.iter().any(|one| one == number);
        }
        match name {
            "selected" => self.selected,
            kind => self.kind.as_deref() == Some(kind),
        }
    }
}
