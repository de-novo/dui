//! Place contributions in source order. Replacements and counts happen
//! before image fitting, including when the requested fit is unknown.
use super::*;

pub(super) fn shows(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let F::Bool(show) = i.value else { return None };
    if *show {
        let k = i.rule.string("in")?;
        out.replace(k);
        out.put(
            k,
            vec![F::object([
                ("control", F::object([("kind", i.rule.at("shows").clone())])),
                ("content", F::List(vec![])),
            ])],
        );
    }
    Some(())
}

pub(super) fn stands(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let name = key(i.value);
    let entry = i
        .rule
        .at("stands")
        .field(last(&name))
        .filter(|v| truthy(v))?;
    for (k, v) in entry.pairs() {
        match k.as_str() {
            "variant" => {
                if truthy(v) {
                    out.fields.put(k, v.clone())
                }
            }
            "numbers" => out.numbers = v.clone(),
            "calendar" => out.fields.put(k, v.clone()),
            _ => out.put(k, vec![v.clone()]),
        }
    }
    Some(())
}

pub(super) fn places(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let by = i.rule.at("in");
    let places = by
        .string("by")
        .and_then(|k| defined(i.given, k))
        .and_then(|v| by.field(last(&key(v))))
        .filter(present)
        .unwrap_or(i.rule.at("places"))
        .items();
    for (n, item) in items(i.value)?.into_iter().enumerate() {
        if let Some(place) = places
            .get(n)
            .or_else(|| places.last())
            .and_then(F::text)
            .filter(|s| !s.is_empty())
        {
            out.put(place, vec![item])
        }
    }
    Some(())
}

fn fit(mut item: F, mode: &str) -> F {
    if let F::Text(s) = &item {
        item = F::Record(
            s.chars()
                .enumerate()
                .map(|(i, c)| (i.to_string(), F::Text(c.to_string())))
                .collect(),
        );
    }
    item.put(
        "declares",
        F::List(vec![
            pair("width", text("100%")),
            pair("height", text("100%")),
            pair("replacedContentFit", text(mode)),
        ]),
    );
    item
}
fn pictures(i: &Input<'_>, values: &mut [F]) -> Option<()> {
    if let Some(class) = i.rule.string("picture") {
        for item in values.iter_mut() {
            *item = fit(node(class, F::object([("image", item.clone())])), "cover")
        }
    }
    if i.rule.has("fitted") {
        let mode = match i.arg("fitted").filter(present).map_or("scaleToFill", word) {
            "scaleToFill" => "fill",
            "scaleAspectFit" => "contain",
            "scaleAspectFill" => "cover",
            "center" => "none",
            _ => return None,
        };
        for item in values.iter_mut() {
            *item = fit(item.clone(), mode)
        }
    }
    Some(())
}

pub(super) fn slot(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let rule = i.rule;
    let slot = rule.string("slot")?;
    let mut values = items(i.value)?;
    if truthy(rule.at("needed")) && values.is_empty() {
        return None;
    }
    if let Some(k) = rule.string("counts")
        && i.value.number().is_some()
    {
        out.numbers.put(k, i.value.clone())
    }
    if truthy(rule.at("before")) {
        out.first = values;
        return Some(());
    }
    if truthy(rule.at("over")) {
        out.replace(slot)
    }
    pictures(i, &mut values)?;
    if !values.is_empty() {
        styles::mark(rule.at("mark"), out)?
    }
    for item in &values {
        let shown = rule
            .string("entry")
            .filter(|_| class(item).is_some())
            .and_then(|key| item.at("arguments").field(key))
            .unwrap_or(item);
        let place = if shown.text().is_some_and(|s| s.chars().count() == 1) {
            rule.string("letter")
        } else {
            class(shown).and_then(|name| rule.at("typed").string(last(name)))
        }
        .unwrap_or(slot);
        let child = if truthy(rule.at("item")) {
            part(shown.clone(), rule.at("item"), vec![])
        } else {
            shown.clone()
        };
        out.put(place, vec![child])
    }
    for (name, sort) in rule.at("numbered").pairs() {
        let [arg, kind] = sort.items() else {
            return None;
        };
        let key = arg.text()?;
        if let Some(n) = values
            .iter()
            .position(|v| Some(word(v.at("arguments").at(key))) == kind.text())
        {
            out.numbers.put(name, index(n))
        }
    }
    Some(())
}
