//! Plan access to live Date instances and app callbacks. No object with
//! application identity crosses the JSON boundary.
use super::*;

pub(super) fn readers() -> F {
    let mut table = F::object([]);
    for (name, fields) in [
        ("date", "selected end shown today first last"),
        ("dates", "others"),
        ("allowed", "allowed"),
        ("whole", "year month day hour minute firstYear count chosen"),
        ("optionalWhole", "lastYear"),
        ("step", "minuteStep secondStep"),
        ("weekStart", "weekStart"),
        ("boolean", "is24Hour isEmpty"),
        ("seconds", "interval seconds"),
        ("week", "week"),
        ("decorations", "decorations"),
        ("format", "selectedFormat shownFormat"),
        ("mode", "mode"),
        ("last", "choice columns"),
        ("entered", "entered"),
        (
            "optionalText",
            "formatError outsideError orderError timeError",
        ),
        ("locale", "locale weekLocale"),
        ("identity", "words"),
        ("text", "zone"),
    ] {
        for key in fields.split_ascii_whitespace() {
            table.put(key, text(name));
        }
    }
    table
}

fn format(entry: &F, translated: bool) -> Option<&F> {
    if translated && entry.has("translated") {
        entry.field("translated")
    } else {
        entry.field("format")
    }
}

fn writing(entry: &F, translated: bool) -> F {
    let of = entry.string("of").unwrap_or_default();
    if entry.has("dated") {
        return entry.clone();
    }
    let mut out = entry.clone();
    if !entry.has("fields") {
        out.put("of", text(if of == "start" { "selected" } else { of }));
        let base = if matches!(of, "start" | "end") {
            "selected"
        } else {
            of
        };
        out.put("override", text(&format!("{base}Format")));
        out.put("range", F::Bool(of == "selected"));
        out.assign("format", format(entry, translated));
    }
    out
}

pub(super) fn start(v: &F) -> Option<F> {
    let mut plan = F::object([]);
    let rule = presentation::rule(v);
    if yes(v, "regional") {
        plan.put("weekSource", text("weekLocale"));
    } else if rule.as_ref().is_some_and(|r| yes(r, "localWeeks")) {
        plan.put("weekSource", text("locale"));
    }
    let Some(mut rule) = rule else {
        return Some(plan);
    };
    let translated = yes(v, "translated");
    let mut texts = F::object([]);
    let entries = rule.at("texts");
    if let Some(pattern) = format(entries.at("text"), translated) {
        plan.put("inputFormat", pattern.clone());
    }
    for (name, entry) in entries.pairs() {
        texts.put(name, writing(entry, translated));
    }
    rule.put("texts", texts);
    plan.put("rule", rule);
    Some(plan)
}

pub(super) fn timer(v: &F) -> Option<F> {
    let columns = v.string("columns").unwrap_or("hms");
    let parts = presentation::parts(n(v, "seconds")?);
    let mut shown = F::object([]);
    let mut labels = F::object([]);
    for (key, column) in v.field("wheels")?.pairs() {
        if !columns.contains(key.chars().next()?) {
            continue;
        }
        shown.put(key, column.clone());
        let plural = format!("{key}s");
        let unit = if key == "hour" && n(&parts, key) != Some(1.) {
            plural.as_str()
        } else {
            key
        };
        let mut label = F::object([
            ("value", parts.at(key).clone()),
            ("label", text(&format!("{key}-label"))),
            ("widest", text(&format!("{key}-widest"))),
            ("plural", text(&plural)),
        ]);
        label.assign("usual", v.at("usual").field(unit));
        labels.put(key, label);
    }
    Some(F::object([("columns", shown), ("labels", labels)]))
}

pub(super) fn closed(v: &F) -> Option<F> {
    let mut out = F::object([]);
    for (prefix, numbers) in v.pairs() {
        if !numbers.is_object() {
            return None;
        }
        for (key, value) in numbers.pairs() {
            out.put(&format!("{prefix}{key}"), value.clone());
        }
    }
    Some(out)
}

pub(super) fn names(v: &F) -> Option<F> {
    let start = n(v, "start").unwrap_or(0.);
    let words = v.at("names").items();
    Some(F::List(
        (0..words.len())
            .map(|i| {
                let at = (i as f64 + start) % 7.;
                if at < 0. || at.fract() != 0. {
                    F::Null
                } else {
                    words.get(at as usize).cloned().unwrap_or(F::Null)
                }
            })
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_time_uses_the_selected_format_but_keeps_its_own_end() {
        let entry = F::object([
            ("of", text("end")),
            ("format", text("short")),
            ("translated", text("local")),
        ]);
        let plan = writing(&entry, true);
        assert_eq!(plan.string("of"), Some("end"));
        assert_eq!(plan.string("override"), Some("selectedFormat"));
        assert_eq!(plan.string("format"), Some("local"));
        assert!(!yes(&plan, "range"));
    }
    #[test]
    fn missing_next_month_answers_invalidate_the_whole_set() {
        let one = F::object([("closed", num(0.))]);
        assert!(closed(&F::object([("", one.clone()), ("next-", F::Null)])).is_none());
        let both = closed(&F::object([("", one.clone()), ("next-", one)])).expect("closed days");
        assert_eq!(n(&both, "next-closed"), Some(0.));
    }
}
