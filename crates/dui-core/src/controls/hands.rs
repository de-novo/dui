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
    let mut states = Vec::new();
    for name in look.hands.iter().filter(|name| *name != "size") {
        let state =
            ControlState::named(name).ok_or_else(|| format!("no control hands down {name}"))?;
        states.extend(control.state.get(&state).copied());
    }
    let sized = look.hands.iter().any(|name| name == "size");
    let size = control.size.clone().filter(|_| sized);
    for child in &mut element.children {
        if let Node::Element(child) = child
            && let Some(inner) = &mut child.control
        {
            inner.state.extend(&states);
            inner.size = inner.size.take().or_else(|| size.clone());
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
