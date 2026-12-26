//! The first and last visible carousel items can shrink. For weighted items
//! the intervening lengths progress toward the previous slot's weight.
use super::*;

const NEAR: f64 = 1e-10;

fn first_on(offset: f64, length: f64) -> (f64, f64) {
    let at = offset / length;
    let index = if (at - at.round()).abs() < NEAR {
        at.round()
    } else {
        at.floor()
    };
    (index, offset - index * length)
}

// The initial item occupies the largest slot. The leading item is the first
// visible item, which can be ambiguous when that slot has space before it.
fn offset(v: &F, length: f64, largest: usize, whole: bool) -> Result<f64> {
    if let Some(x) = v.field("offset") {
        return number(x, "offset");
    }
    let before = if let Some(x) = v.field("leadingItem") {
        let leading = number(x, "leadingItem")?;
        if whole && largest > 0 {
            if leading == 0. {
                return Err("The first item leads at several scroll positions, and the facts do not include how far the carousel is scrolled".into());
            }
            leading + largest as f64
        } else {
            leading
        }
    } else {
        let initial = number(v.at("initialItem"), "initialItem")?;
        (initial - if whole { 0. } else { largest as f64 }).max(0.)
    };
    Ok(before * length)
}

fn item(index: f64, size: f64, empty: &mut f64) -> Option<F> {
    if index < 0. {
        *empty += size;
        return None;
    }
    if index.is_nan() {
        return None;
    }
    Some(obj([
        ("on", text(format!("item-{}", js_text(index + 1.)))),
        ("value", scalar(six_decimals(size))),
    ]))
}

fn even(v: &F, viewport: f64, least: f64, empty: &mut f64) -> Result<F> {
    let most = number(v.at("most"), "itemExtent")?.min(viewport);
    let offset = offset(v, most, 0, true)?;
    let (first, gone) = first_on(offset, most);
    let smallest = (viewport % most).max(least);
    let last = first.max(((offset + viewport) / most - NEAR).ceil() - 1.);
    Ok(batch(v, last - first + 1., |at| {
        let index = first + at as f64;
        let size = if index == first {
            (most - gone).max(smallest)
        } else if index == last {
            (offset + viewport - most * index).max(smallest).min(most)
        } else {
            most
        };
        item(index, size, empty)
    }))
}

fn weighted(v: &F, viewport: f64, least: f64, empty: &mut f64) -> Result<F> {
    let weights = v
        .at("weights")
        .items()
        .iter()
        .map(|w| number(w, "flexWeights"))
        .collect::<Result<Vec<_>>>()?;
    let Some(&head) = weights.first() else {
        return Ok(obj([("items", F::List(vec![]))]));
    };
    let total: f64 = weights.iter().sum();
    let unit = viewport / total;
    let greatest = weights.iter().copied().fold(head, f64::max);
    let smallest = weights.iter().copied().fold(head, f64::min);
    let largest = weights.iter().position(|w| *w == greatest).unwrap_or(0);
    let whole = v.at("consumeMaxWeight") != &F::Bool(false);
    let offset = offset(v, viewport * head / total, largest, whole)?;
    let lead = head * unit;
    let shrunk = least.max(0.).min(smallest * unit);
    let (index, gone) = first_on(offset, lead);
    let first = if whole { index - largest as f64 } else { index };
    let progress = gone / lead;
    let mut items = Vec::new();
    items.extend(item(first, (lead - gone).max(shrunk), empty));
    let mut others = 0.;
    for (at, pair) in weights.windows(2).enumerate() {
        let growth = (pair[0] - pair[1]) / greatest * progress * (greatest * unit);
        let size = pair[1] * unit + growth;
        others += size;
        items.extend(item(first + (at + 1) as f64, size, empty));
    }
    let left = viewport - (lead - gone) - others;
    if left > NEAR {
        items.extend(item(first + weights.len() as f64, left.max(shrunk), empty));
    }
    Ok(obj([("items", F::List(items))]))
}

pub(super) fn items(v: &F) -> Result<F> {
    let viewport = number(v.at("viewport"), "viewport")?;
    let least = number(v.at("least"), "shrinkExtent")?;
    let mut empty = val(v, "empty");
    let mut output = if v.has("weights") {
        weighted(v, viewport, least, &mut empty)?
    } else {
        even(v, viewport, least, &mut empty)?
    };
    let down = v.string("axis") == Some("vertical");
    output.put("dimension", text(if down { "height" } else { "width" }));
    if output.has("next") {
        output.put("empty", n(empty));
    } else if empty != 0. && !empty.is_nan() {
        output.put(
            "before",
            obj([(if down { "top" } else { "start" }, dp(six_decimals(empty)))]),
        );
    }
    Ok(output)
}
