//! What a control hands to the controls inside it. The size and the disabled state of a
//! segmented control, for example, are those of each of its segments.
use super::{Chain, Looks};
use crate::source_model::{ControlState, Element, Node};

pub(super) fn hand_down(element: &mut Element, looks: &Looks) -> Result<(), String> {
    let Some(control) = element.control.as_deref() else {
        return Ok(());
    };
    let chain = Chain::new(looks.chain(&control.look));
    let Some((_, look)) = chain.control(&control.kind) else {
        return Ok(());
    };
    let (mut states, mut numbers) = (Vec::new(), Vec::new());
    let own = |field: &str| look.hands.iter().any(|name| name == field);
    for name in look
        .hands
        .iter()
        .filter(|name| !matches!(name.as_str(), "size" | "variant"))
    {
        if let Some(name) = name.strip_prefix("number:") {
            numbers.extend(
                control
                    .numbers
                    .get_key_value(name)
                    .map(|(name, value)| (name.clone(), *value)),
            );
            continue;
        }
        let state =
            ControlState::named(name).ok_or_else(|| format!("no control hands down {name}"))?;
        states.extend(control.state.get(&state).copied());
    }
    let size = control.size.clone().filter(|_| own("size"));
    let variant = control.variant.clone().filter(|_| own("variant"));
    for child in &mut element.children {
        if let Node::Element(child) = child
            && let Some(inner) = &mut child.control
        {
            inner.state.extend(&states);
            for (name, value) in &numbers {
                inner.numbers.entry(name.clone()).or_insert(*value);
            }
            inner.size = inner.size.take().or_else(|| size.clone());
            inner.variant = inner.variant.take().or_else(|| variant.clone());
        }
    }
    Ok(())
}

/// Whether a node is a control in this state.
pub(super) fn is_in(node: &Node, state: ControlState) -> bool {
    let Node::Element(element) = node else {
        return false;
    };
    let control = element.control.as_ref();
    control.is_some_and(|control| control.state.contains(&state))
}
