//! Pages, selection, and controls whose entries form a finite sequence.
use super::*;

// Text attributes may contain decimal bounds. Do not coerce a missing
// bound, a boolean or an array into a number when picking an icon.
fn bound(v: &F) -> Option<f64> {
    v.number()
        .or_else(|| v.text()?.trim().parse().ok())
        .filter(|n| n.is_finite())
}

pub(super) fn icons(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let [low, high] = i.rule.at("within").items() else {
        return None;
    };
    let min = bound(i.given.at(low.text()?))?;
    let max = bound(i.given.at(high.text()?))?;
    let current = defined(i.given, "value")
        .filter(present)
        .map_or(Some(min), bound)?;
    let at = (current - min) / (max - min);
    if !at.is_finite() {
        return None;
    }
    let icon = match i.value.items() {
        [] => return None,
        [one] => one,
        [low, high] => {
            if at < 0.5 {
                low
            } else {
                high
            }
        }
        [low, high, between @ ..] => {
            if at <= 0. {
                low
            } else if at >= 1. {
                high
            } else {
                &between[((at * between.len() as f64).floor() as usize).min(between.len() - 1)]
            }
        }
    };
    out.put(
        "icon",
        vec![node(
            i.rule.string("icons")?,
            F::object([(i.rule.string("name")?, icon.clone())]),
        )],
    );
    Some(())
}

fn at<'a>(values: &'a [F], wanted: &F) -> Option<&'a F> {
    let name = key(wanted);
    let index = name.parse::<usize>().ok()?;
    if index.to_string() != name {
        return None;
    }
    values.get(index)
}

pub(super) fn pages(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let F::List(pages) = i.value else { return None };
    let index = i
        .arg("current")
        .filter(present)
        .cloned()
        .unwrap_or_else(|| index(0));
    let title = i.rule.string("title")?;
    let mut names = vec![];
    for page in pages {
        class(page)?;
        names.push(
            defined(page.at("arguments"), title)
                .filter(present)
                .cloned()
                .unwrap_or_else(|| text("")),
        );
    }
    out.put("pages", names);
    if let Some(page) = at(pages, &index) {
        for (slot, k) in [("title", title), ("content", i.rule.string("pages")?)] {
            if let Some(value) = defined(page.at("arguments"), k) {
                out.put(slot, vec![value.clone()])
            }
        }
    }
    out.numbers.put("index", index);
    Some(())
}

pub(super) fn length(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let length = expansion_count(i.value)?;
    let k = i.rule.string("length")?;
    let prior = i.prior.items();
    let mut parts = Vec::new();
    parts.try_reserve_exact(length).ok()?;
    for at in 0..length {
        parts.push(
            prior
                .get(at)
                .filter(present)
                .cloned()
                .unwrap_or_else(|| part(text(""), i.rule.at("item"), vec![])),
        )
    }
    out.reset_slot = Some(k.to_owned());
    out.put(k, parts);
    Some(())
}

pub(super) fn entries(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let F::Record(entries) = i.value else {
        return None;
    };
    let disabled = i
        .arg("disabled")
        .filter(present)
        .map(list)
        .unwrap_or_default()
        .iter()
        .map(key)
        .collect::<Vec<_>>();
    let selected = i.arg("entries").map_or_else(|| "undefined".to_owned(), key);
    let mut values = vec![];
    for (k, v) in entries {
        let mut states = vec![];
        if disabled.contains(k) {
            states.push(text("disabled"))
        }
        if k == &selected {
            states.push(text("selected"))
        }
        values.push(part(v.clone(), i.rule.at("item"), states))
    }
    out.put("content", values);
    Some(())
}

fn wanted<'a>(i: &Input<'a>) -> Option<&'a F> {
    let field = i.arg("chosen")?;
    let Some(F::List(sources)) = i.arg("among") else {
        return Some(field);
    };
    let name = key(field);
    let (head, rest) = sources.split_first()?;
    let first = defined(head, &name)?;
    rest.iter()
        .all(|other| defined(other, &name).is_some_and(|v| same(v, first)))
        .then_some(first)
}

pub(super) fn chosen(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let zero = index(0);
    let Some(wanted) = wanted(i)
        .filter(present)
        .or_else(|| yes(i.rule, "first").then_some(&zero))
    else {
        out.answer = Some(F::Bool(
            !i.given.has(i.rule.string("among").unwrap_or("undefined")),
        ));
        return Some(());
    };
    let values = if let F::List(values) = i.value {
        values.as_slice()
    } else {
        defined(i.value.at("arguments"), "strings")
            .filter(present)
            .map_or_else(|| std::slice::from_ref(i.value), F::items)
    };
    let item = if yes(i.rule, "at") {
        at(values, wanted)?
    } else {
        let key = i.rule.string("by").unwrap_or("value");
        values
            .iter()
            .find(|o| defined(o.at("arguments"), key).is_some_and(|v| same(v, wanted)))?
    };
    let shown = if item.text().is_some() || !truthy(i.rule.at("label")) {
        item
    } else {
        i.rule
            .at("label")
            .items()
            .iter()
            .filter_map(F::text)
            .find_map(|k| defined(item.at("arguments"), k))?
    };
    out.put(i.rule.string("into")?, items(shown)?);
    Some(())
}
