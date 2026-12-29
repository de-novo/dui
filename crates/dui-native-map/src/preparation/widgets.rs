use super::*;

// Text is returned directly. Non-text pieces retain their original
// host identity and callback objects through indices.
pub(super) fn inline(v: &F, join: bool) -> Option<F> {
    let F::List(items) = v.field("items")? else {
        return None;
    };
    let mut children = Vec::new();
    if join && let Some(prior) = v.string("prior") {
        children.push(text(prior));
    }
    for (at, item) in items.iter().enumerate() {
        let value = if let Some(s) = item.text() {
            s
        } else if node(item) {
            if !join || !flag(item, "written") {
                children.push(index(at)?);
                continue;
            }
            item.string("output")?
        } else {
            return None;
        };
        if join && let Some(F::Text(s)) = children.last_mut() {
            s.push_str(value);
        } else {
            children.push(text(value));
        }
    }
    Some(F::List(children))
}

pub(super) fn output(v: &F) -> Option<F> {
    if !node(v) {
        return None;
    }
    Some(text(v.string("output")?))
}

pub(super) fn steps(v: &F) -> Option<F> {
    let F::List(steps) = v.field("steps")? else {
        return None;
    };
    let open = v.at("open").number().filter(|n| n.fract() == 0.)?;
    let lying = v.string("type").map(last) == Some("horizontal");
    let labels = lying && steps.iter().any(|s| flag(s, "label"));
    let mut places = Vec::new();
    let mut body = None;
    let mut after = false;
    for (at, step) in steps.iter().enumerate() {
        if !node(step) {
            return None;
        }
        let selected = index(at)?.number()? == open;
        if selected && lying {
            body = Some(index(at)?);
        }
        let numbers = holding(&[
            ("lying", lying),
            ("labelled", labels),
            ("first-step", at == 0),
            ("last-step", at + 1 == steps.len()),
            ("after-active", after),
            ("open", selected && !lying),
        ]);
        let mut place = F::object([("numbers", numbers)]);
        if !flag(step, "icon") {
            place.put("number", F::Text((at + 1).to_string()));
        }
        places.push(place);
        after = flag(step, "active");
    }
    let mut out = F::object([
        ("places", F::List(places)),
        ("numbers", holding(&[("lying", lying)])),
    ]);
    out.assign("body", body.as_ref());
    if !flag(v, "custom") {
        out.put(
            "buttons",
            holding(&[
                ("can-continue", flag(v, "continue")),
                ("can-cancel", flag(v, "cancel")),
            ]),
        );
    }
    Some(out)
}

pub(super) fn ticks(v: &F, even: bool) -> Option<F> {
    let limits = v.at("range").items();
    let low = limits.first()?.number()?;
    let range = limits.get(1)?.number()? - low;
    let near = |a: f64, b: f64, span: f64| (a - b).abs() <= span * 1e-6;
    if even {
        let values = v.at("values").items();
        if values.len() < 2 {
            return None;
        }
        let count = index(values.len())?;
        let step = range / (count.number()? - 1.);
        for (at, entry) in values.iter().enumerate() {
            if !near(entry.number()?, low + index(at)?.number()? * step, range) {
                return None;
            }
        }
        return Some(count);
    }
    let step = v.at("step").number().filter(|x| *x > 0.)?;
    let steps = range / step;
    near(steps, steps.round(), steps).then_some(num(steps.round() + 1.))
}
