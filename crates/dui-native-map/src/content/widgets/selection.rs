//! Toolkit ranges address UTF-16 units. The model's endpoints use bytes
//! and must never point inside a scalar value.
use super::{F, has, list, name, text};

fn position(value: &F) -> Option<usize> {
    let n = value.number()?;
    (n >= 0. && n.fract() == 0. && n < usize::MAX as f64).then_some(n as usize)
}

fn range(v: &F) -> Option<[usize; 2]> {
    if let F::List(items) = v {
        let [start, end] = items.as_slice() else {
            return None;
        };
        let (a, b) = (position(start)?, position(end)?);
        return (a < b).then_some([a, b]);
    }
    let args = v.field("arguments").unwrap_or(v);
    if let Some(start) = args.field("location") {
        let a = position(start)?;
        let b = a.checked_add(position(args.at("length"))?)?;
        return (a < b).then_some([a, b]);
    }
    let (from, to) = if args.has("baseOffset") {
        ("baseOffset", "extentOffset")
    } else {
        ("start", "end")
    };
    let (a, b) = (position(args.at(from))?, position(args.at(to))?);
    (a != b).then_some([a.min(b), a.max(b)])
}

pub fn ranges(mut v: &F) -> Option<Vec<[usize; 2]>> {
    while !name(v).is_empty() {
        let args = v.at("arguments");
        if ["location", "start", "baseOffset"]
            .iter()
            .any(|k| args.has(k))
        {
            break;
        }
        v = args
            .field("range")
            .filter(|v| **v != F::Null)
            .or_else(|| args.field("ranges"))
            .or_else(|| args.field("range"))?;
    }
    if *v == F::Null {
        return Some(vec![]);
    }
    if let F::List(items) = v
        && !(items.len() == 2 && items.iter().all(|v| v.number().is_some()))
    {
        return items.iter().map(range).collect();
    }
    Some(vec![range(v)?])
}

fn cursor(value: &F) -> Option<&F> {
    if value.string("type")? == "services.TextSelection.fromPosition" {
        return crate::flutter::position_offset(value);
    }
    let args = value.at("arguments");
    let (a, b) = if args.has("baseOffset") {
        ("baseOffset", "extentOffset")
    } else {
        ("start", "end")
    };
    let start = args
        .field(a)
        .or_else(|| args.field("index"))
        .or_else(|| args.field("offset"))?;
    (args.field(b).unwrap_or(start) == start).then_some(start)
}

pub fn read(value: &F, rule: &F) -> Option<F> {
    let mut patch = F::object([]);
    let selected = if let Some(when) = rule.field("selectsTexts") {
        let words = list(value)
            .iter()
            .map(|v| {
                if v.has("type") {
                    v.at("arguments").string("text")
                } else {
                    v.text()
                }
            })
            .collect::<Option<String>>()?;
        if words.is_empty() {
            return Some(patch);
        }
        F::object([("words", F::Text(words)), ("while", when.clone())])
    } else if rule.has("cursor")
        && let Some(at) = cursor(value)
    {
        if at.number() == Some(-1.) {
            return Some(patch);
        }
        F::object([("cursor", at.clone())])
    } else {
        let pairs = ranges(value)?;
        if pairs.is_empty() {
            return Some(patch);
        }
        if rule.has("cursor") {
            patch.put("selecting", F::numeric(1.))
        }
        let ranges = pairs
            .into_iter()
            .map(|pair| F::List(pair.map(|at| F::numeric(at as f64)).to_vec()))
            .collect();
        F::object([
            ("ranges", F::List(ranges)),
            ("while", rule.at("selects").clone()),
        ])
    };
    patch.put("selected", selected);
    Some(patch)
}

struct Run<'a> {
    id: &'a F,
    words: String,
}

fn collect<'a>(v: &'a F, runs: &mut Vec<Run<'a>>) -> Option<()> {
    if v.string("kind") == Some("text") {
        let words = v
            .at("parts")
            .items()
            .iter()
            .filter_map(|p| p.string("value"))
            .collect();
        runs.push(Run {
            id: v.at("id"),
            words,
        })
    } else {
        if v.has("symbol")
            || v.string("role") == Some("image")
            || v.field("control")
                .is_some_and(|c| c.string("kind") != Some("text-label"))
        {
            return None;
        }
        for child in v.at("children").items() {
            collect(child, runs)?
        }
    }
    Some(())
}

fn point(runs: &[Run<'_>], mut at: usize, start: bool) -> Option<F> {
    for run in runs {
        let len = run.words.encode_utf16().count();
        if at < len || (!start && at == len) {
            let mut offset = 0;
            for ch in run.words.chars() {
                if at == 0 {
                    break;
                }
                at = at.checked_sub(ch.len_utf16())?;
                offset += ch.len_utf8()
            }
            return Some(F::object([
                ("node", run.id.clone()),
                ("offset", F::numeric(offset as f64)),
            ]));
        }
        at -= len
    }
    None
}

fn locate(runs: &[Run<'_>], selected: &F) -> Option<F> {
    let [a, b] = if let Some(s) = selected.string("words") {
        let words = runs
            .iter()
            .map(|run| run.words.as_str())
            .collect::<String>();
        let pos = words.find(s)?;
        if words.get(pos + s.chars().next()?.len_utf8()..)?.contains(s) {
            return None;
        }
        let a = words[..pos].encode_utf16().count();
        [a, a + s.encode_utf16().count()]
    } else {
        range(selected.at("ranges").items().first()?)?
    };
    Some(F::object([
        ("start", point(runs, a, true)?),
        ("end", point(runs, b, false)?),
    ]))
}

pub fn apply(element: &F, selected: &F, occupied: bool) -> F {
    let control = element.at("control");
    let ids = control.at("slots").field("text");
    let state = control.at("state");
    let mut runs = vec![];
    let valid = element
        .at("children")
        .items()
        .iter()
        .filter(|child| ids.is_none_or(|v| v.items().contains(child.at("id"))))
        .all(|v| collect(v, &mut runs).is_some());
    if let Some(cursor) = selected.field("cursor") {
        let count = runs.iter().map(|r| r.words.encode_utf16().count()).sum();
        return if has(state, "focused") && (!valid || position(cursor) != Some(count)) {
            text("The look draws the text cursor behind the text only")
        } else {
            F::Null
        };
    }
    let when = selected.string("while").unwrap_or_default();
    if when != "always" && !has(state, when) {
        return F::Null;
    }
    if selected.at("ranges").items().len() > 1 {
        return text("The model has one range of selected text");
    }
    if occupied {
        return text("The model has selected text in one place of the screen");
    }
    if valid && let Some(pair) = locate(&runs, selected) {
        return pair;
    }
    text("The selected range is not one of the text that is shown")
}
