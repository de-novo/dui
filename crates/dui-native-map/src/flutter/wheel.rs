//! Geometry and center-row painting in Flutter rendering/list_wheel_viewport.dart
//! and cupertino/picker.dart. Scrollbar thumb dimensions share the painter axis.
use super::{Change, Result, Scope, V, json, last};

pub(super) fn bounds(s: &Scope, c: &mut Change) -> Result<()> {
    for &i in &s.ids {
        let fact = &s.facts[i];
        let n = fact["value"].as_f64();
        let problem = match last(&fact["path"]) {
            "itemExtent" if !n.is_some_and(|x| x > 0.) => "The wheel item extent must be positive",
            "perspective" if !n.is_some_and(|x| x > 0. && x <= 0.01) => {
                "Wheel perspective must be positive and at most 0.01"
            }
            "overAndUnderCenterOpacity" if !n.is_some_and(|x| (0. ..=1.).contains(&x)) => {
                "Wheel off-center opacity must be between 0 and 1"
            }
            _ => {
                c.gives.push(fact.clone());
                continue;
            }
        };
        return Err(problem.into());
    }
    Ok(())
}

fn sibling(s: &Scope, fact: &V, path: &V) -> Option<usize> {
    s.facts.iter().rposition(|other| {
        other["path"] == *path
            && other["platform"] == fact["platform"]
            && other["state"] == fact["state"]
            && other["on"] == fact["on"]
    })
}

// RenderListWheelViewport paints through the magnifier for a dimmed wheel
// even if useMagnifier is false. CupertinoPicker always dims outer rows.
pub(super) fn lens(s: &Scope, c: &mut Change) -> Result<()> {
    for &i in &s.ids {
        let fact = &s.facts[i];
        let opacity = &s.rule["opacity"];
        let alpha = if let Some(n) = opacity.as_f64() {
            n
        } else if let Some(j) = sibling(s, fact, opacity) {
            let dim = &s.facts[j];
            dim["value"]
                .as_f64()
                .filter(|x| {
                    (0. ..=1.).contains(x) && dim["unit"].is_null() && dim["problem"].is_null()
                })
                .ok_or("The wheel needs a resolved off-center opacity between 0 and 1")?
        } else {
            1.
        };
        if alpha == 1. || !fact["problem"].is_null() {
            c.gives.push(fact.clone());
            continue;
        }
        let scale = fact["value"]
            .as_f64()
            .filter(|n| *n > 0. && fact["unit"].is_null())
            .ok_or("Wheel magnification must be a positive number")?;
        if let Some(j) = sibling(s, fact, &s.rule["switch"])
            && s.facts[j]["value"] == false
            && s.facts[j]["problem"].is_null()
            && s.facts[j]["unit"].is_null()
        {
            c.take.push(j);
        }
        let mut result = fact.clone();
        result["path"] = json!("model");
        result.as_object_mut().expect("widget fact").remove("value");
        result["model"] =
            json!({"property":"lensMagnification","value":{"kind":"number","value":scale}});
        c.gives.push(result);
    }
    Ok(())
}

pub(super) fn orientation(s: &Scope, c: &mut Change) -> Result<()> {
    // The raw thumb's thickness and minimum length are selected by the same
    // orientation that Material Scrollbar forwards to ScrollbarPainter.
    for &i in &s.ids {
        let mut fact = s.facts[i].clone();
        fact["path"] = s.rule["gives"].clone();
        c.gives.push(fact);
    }
    Ok(())
}
