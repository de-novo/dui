//! The tick marks that a style gives a slider or a level (`tickMarks`, such as
//! `NSSlider.numberOfTickMarks`). A look counts them as a number of the control, so a control
//! that states no number of its own takes the one of the style. Where a look has a variant for
//! controls with marks, a plain control becomes that one.
use super::{Chain, Looks};
use crate::source_model::{Element, StyleProperty as P, StyleValue as V};

const NUMBER: &str = "tickMarks";
const VARIANT: &str = "ticks";

/// How many marks the element's own style asks for.
fn stated(element: &Element) -> Option<f64> {
    let declared = (element.style.iter().rev())
        .find(|one| one.property == P::TickMarks && one.when.is_none())?;
    let value = match &declared.value {
        V::Token { resolved, .. } => resolved.as_deref()?,
        value => value,
    };
    match value {
        V::Number { value } if *value > 0.0 => Some(*value),
        _ => None,
    }
}

pub(super) fn take(element: &mut Element, looks: &Looks) {
    let Some(marks) = stated(element) else {
        return;
    };
    let Some(control) = element.control.as_deref_mut() else {
        return;
    };
    if control.numbers.contains_key(NUMBER) {
        return;
    }
    control.numbers.insert(NUMBER.to_owned(), marks);
    let chain = Chain::new(looks.chain(&control.look));
    if control.variant.is_none()
        && let Some((_, look)) = chain.control(&control.kind)
        && look.knows("variant", VARIANT)
    {
        control.variant = Some(VARIANT.to_owned());
    }
}
