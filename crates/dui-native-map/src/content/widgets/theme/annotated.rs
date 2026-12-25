//! Turn UTF-16 ranges into runs and replace inline placeholders only
//! when every referenced placeholder has a supported alignment and size.
use super::super::{list, pair, with_args};
use super::{F, Tree, has, last, merge, name, node, present, text, without, word};
use std::collections::BTreeSet;

struct Span<'a> {
    start: usize,
    end: usize,
    facts: &'a [F],
}

fn position(v: &F) -> Option<usize> {
    let n = v.number()?;
    (n >= 0. && n.fract() == 0.).then_some(n as usize)
}

fn runs(value: &str, ranges: &F) -> Option<Vec<F>> {
    if ranges.items().is_empty() {
        return Some(vec![text(value)]);
    }
    let units = value.encode_utf16().collect::<Vec<_>>();
    let mut ends = BTreeSet::from([0, units.len()]);
    let mut spans = vec![];
    for range in ranges.items() {
        let args = range.at("arguments");
        let start = position(args.at("start"))?;
        let end = position(args.at("end"))?;
        let F::List(facts) = args.at("item").at("facts") else {
            return None;
        };
        if start > end || end > units.len() {
            return None;
        }
        ends.extend([start, end]);
        spans.push(Span { start, end, facts })
    }
    let mut out = vec![];
    let mut start = 0;
    for end in ends.into_iter().skip(1) {
        let content = F::Text(String::from_utf16(&units[start..end]).ok()?);
        let facts = spans
            .iter()
            .filter(|s| s.start <= start && s.end >= end)
            .flat_map(|s| s.facts)
            .cloned()
            .collect::<Vec<_>>();
        out.push(if facts.is_empty() {
            content
        } else {
            F::object([
                ("type", text("SpanStyle")),
                ("facts", F::List(facts)),
                ("children", F::List(vec![content])),
                ("declares", F::List(vec![pair("display", text("inline"))])),
            ])
        });
        start = end
    }
    Some(out)
}

fn offset(v: &F, length: usize, default: usize) -> usize {
    let Some(n) = v.number() else { return default };
    if n < 0. {
        length.saturating_sub((-n) as usize)
    } else {
        (n as usize).min(length)
    }
}

fn piece(value: &F, args: &F, names: &F) -> Option<Vec<F>> {
    let mut values = names
        .items()
        .iter()
        .filter_map(F::text)
        .map(|k| args.field(k));
    let start = values.next().flatten().unwrap_or(&F::Null);
    let end = values.next().flatten();
    if let Some(s) = value.text() {
        let units = s.encode_utf16().collect::<Vec<_>>();
        let first = offset(start, units.len(), 0);
        let last = offset(end.unwrap_or(&F::Null), units.len(), units.len());
        return Some(vec![F::Text(
            String::from_utf16(&units[first..last.max(first)]).ok()?,
        )]);
    }
    (value.has("type") && start.number().unwrap_or_default() == 0. && end.is_none())
        .then(|| vec![value.clone()])
}

fn resource(s: &str) -> bool {
    let mut words = s.rsplit('.');
    let valid = |part: &str| {
        !part.is_empty() && part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    };
    words.next().is_some_and(valid)
        && words.next().is_some_and(valid)
        && words.next() == Some("R")
        && words.all(valid)
}

pub fn annotated(rule: &F, value: &F, args: &F) -> Option<Vec<F>> {
    if let Some(key) = rule.string("styled") {
        return runs(value.text()?, args.at(key));
    }
    if let Some(names) = rule.field("piece") {
        return piece(value, args, names);
    }
    let values = list(value);
    values
        .iter()
        .all(|v| v.text().is_some_and(|s| !resource(s)))
        .then(|| values.to_vec())
}

fn size(value: &F) -> Option<F> {
    if !matches!(value.string("unit"), Some("sp" | "em")) || value.at("value").number().is_none() {
        return None;
    }
    Some(F::object([
        ("kind", text("length")),
        ("value", value.at("value").clone()),
        ("unit", value.at("unit").clone()),
    ]))
}

fn inline(value: &F) -> Option<F> {
    let args = value.at("arguments");
    let holder = args.at("placeholder").at("arguments");
    let align = match holder
        .string("placeholderVerticalAlign")
        .map(last)
        .unwrap_or("AboveBaseline")
    {
        "AboveBaseline" => "baseline",
        "Top" => "top",
        "Bottom" => "bottom",
        "TextTop" => "text-top",
        "TextBottom" => "text-bottom",
        _ => return None,
    };
    let mut child = F::object([]);
    child.put(
        "children",
        args.field("children")
            .cloned()
            .unwrap_or_else(|| F::object([("\0undefined", F::Bool(true))])),
    );
    let mut view = node("InlineTextContent", child);
    view.put(
        "declares",
        F::List(vec![
            pair("display", text("inline-block")),
            pair("width", size(holder.at("width"))?),
            pair("height", size(holder.at("height"))?),
            pair("overflowX", text("hidden")),
            pair("overflowY", text("hidden")),
            pair("verticalAlign", text(align)),
        ]),
    );
    Some(view)
}

fn replace(value: &mut F, map: &F) -> Option<()> {
    if !name(value).is_empty()
        && let Some(item) = value
            .at("arguments")
            .string("id")
            .and_then(|k| map.field(k))
    {
        *value = inline(item)?;
        return Some(());
    }
    match value {
        F::List(items) => {
            for v in items {
                replace(v, map)?
            }
        }
        F::Record(fields) => {
            for (_, v) in fields {
                replace(v, map)?
            }
        }
        F::Text(_) | F::Bool(_) | F::Number(_) | F::Null => {}
    }
    Some(())
}

pub(super) fn has_color(facts: &[F]) -> bool {
    facts
        .iter()
        .any(|f| word(f.at("path")) == "color" && present(f.at("value")))
}

impl Tree<'_> {
    pub fn text_call(&self, value: &F) -> Option<F> {
        let rule = self.rules.at("contentColors").at("text");
        Some(node(
            rule.string("type")?,
            F::object([(rule.string("argument")?, value.clone())]),
        ))
    }

    fn inline(&self, view: &F) -> Option<F> {
        let key = self.rules.at("inlineContent").string("map")?;
        let args = view.at("arguments");
        let map = args.field(key).filter(|v| v.is_object())?;
        let mut fields = without(args, &[key]);
        replace(&mut fields, map)?;
        Some(with_args(view, fields))
    }

    pub(super) fn colored(&self, mut view: F, around: &[F]) -> (F, Option<Vec<F>>) {
        if let Some(replaced) = self.inline(&view) {
            view = replaced
        }
        let Some(rules) = self.rules.field("contentColors") else {
            return (view, None);
        };
        let matches = |key: &str| self.lookup(rules.at(key), name(&view)) == &F::Bool(true);
        if matches("resets") {
            return (view, Some(vec![]));
        }
        let facts = view.at("facts").items();
        if matches("texts") {
            if !around.is_empty() && !present(view.at("arguments").at("color")) && !has_color(facts)
            {
                view.put("facts", F::List([around, facts].concat()))
            }
            return (view, Some(vec![]));
        }
        if !matches("providers") || !view.has("facts") {
            return (view, Some(around.to_vec()));
        }
        let mut texts = vec![];
        let mut rest = vec![];
        for fact in facts {
            let key = fact.string("path").unwrap_or_default();
            if has(rules.at("styles"), key) {
                texts.push(fact.clone())
            } else if let Some(path) = rules.at("content").field(key) {
                rest.push(merge(fact, &F::object([("path", path.clone())])))
            } else {
                rest.push(fact.clone())
            }
        }
        view.put("facts", F::List(rest));
        (
            view,
            Some(if texts.is_empty() {
                around.to_vec()
            } else {
                texts
            }),
        )
    }
}
