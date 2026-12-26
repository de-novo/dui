//! A UIKit list layout reuses a table's section rules. Unrecognized
//! separator options stay on the view for normal unresolved reporting.
use super::{
    F, Reader, args, entry, field, get, mark, merge, present, pushed, text, truthy, with_args,
    without, word,
};

pub(super) fn lines(config: &F) -> Option<F> {
    let given = args(config);
    if given.pairs().iter().any(|(k, _)| {
        !matches!(
            k.as_str(),
            "listAppearance"
                | "topSeparatorVisibility"
                | "bottomSeparatorVisibility"
                | "bottomSeparatorInsets"
        )
    }) || field(given, "bottomSeparatorInsets").is_some_and(|v| word(v) != "automaticInsets")
    {
        return None;
    }
    let visibility = |key: &str| {
        let v = given.at(key);
        if !present(v) {
            return Some("automatic");
        }
        match word(v) {
            "automatic" => Some("automatic"),
            "visible" => Some("visible"),
            "hidden" => Some("hidden"),
            _ => None,
        }
    };
    let mut facts = F::object([]);
    mark(&mut facts, "cell");
    if visibility("topSeparatorVisibility")? == "visible" {
        mark(&mut facts, "line-above")
    }
    let bottom = visibility("bottomSeparatorVisibility")?;
    if bottom == "visible" {
        mark(&mut facts, "line-last")
    }
    if bottom == "hidden" {
        mark(&mut facts, "no-line-below")
    }
    Some(F::object([
        ("numbers", facts),
        ("isLined", F::Bool(bottom != "hidden")),
    ]))
}

pub(super) fn collection(view: &F, rule: &F) -> F {
    let layout = get(args(view), rule, "by");
    if layout.at("type") != rule.at("layout") {
        return view.clone();
    }
    let facts = args(get(args(layout), rule, "using"));
    let Some(appearance) = field(facts, "appearance") else {
        return view.clone();
    };
    if args(layout).pairs().len() != 1 {
        return view.clone();
    }
    let mut out = view.clone();
    out.put("type", rule.at("as").clone());
    let mut extra = without(facts, &["appearance"]);
    // The implicit configuration supplies defaults only when omitted.
    if field(facts, "separatorConfiguration") == Some(&F::Null) {
        pushed(&mut out, "unread", text("separatorConfiguration"));
        extra.assign("separatorConfiguration", None)
    } else if let Some(cells) = lines(facts.at("separatorConfiguration")) {
        out.put("cells", cells);
        extra.assign("separatorConfiguration", None)
    }
    let mut given = merge(
        &without(args(view), &[rule.string("by").unwrap_or_default()]),
        &extra,
    );
    given.put("style", appearance.clone());
    with_args(&out, given)
}

pub(super) fn position(kinds: &[Option<&str>], at: usize, plain: bool, lined: bool) -> F {
    let mut numbers = F::object([]);
    if kinds[at] == Some("list-section-header") && at > 0 {
        mark(&mut numbers, "below")
    }
    let row = Some("list-row");
    if kinds[at] != row {
        return numbers;
    }
    let last = kinds.get(at + 1) != Some(&row);
    if lined && (plain || !last) {
        mark(&mut numbers, "line")
    }
    if !plain {
        if !lined {
            mark(&mut numbers, "bare")
        }
        if at == 0 || kinds[at - 1] != row {
            mark(&mut numbers, "first")
        }
        if last {
            mark(&mut numbers, "last")
        }
        if at == 0 {
            mark(&mut numbers, "untitled")
        }
    }
    numbers
}

impl Reader<'_> {
    pub(super) fn sectioned(&self, view: &F, rule: &F) -> F {
        let mut out = without(view, &["cells"]);
        let given = args(view);
        let style = rule
            .at("styles")
            .field(word(given.at("style")))
            .unwrap_or(rule.at("usual"));
        let gives = F::object([("variant", style.clone())]);
        out.put("gives", gives.clone());
        let key = rule
            .at("among")
            .items()
            .iter()
            .filter_map(F::text)
            .find(|k| matches!(given.at(k), F::List(_)));
        let slot = if present(view.at("children")) {
            "children"
        } else {
            "content"
        };
        let F::List(entries) = key.map_or(view.at(slot), |k| given.at(k)) else {
            return out;
        };
        // Number sections after removing absent views. Otherwise a gap
        // can split a group or take the first position from its first row.
        let shown = entries.iter().filter(|v| present(v)).collect::<Vec<_>>();
        if shown.len() != entries.len() {
            pushed(&mut out, "unread", text(key.unwrap_or(slot)))
        }
        let kinds = shown
            .iter()
            .map(|v| entry(v).then(|| self.kind(v)).flatten())
            .collect::<Vec<_>>();
        let lined = word(given.at("separatorStyle")) != "none";
        let cells = view.at("cells");
        let rows = shown
            .into_iter()
            .enumerate()
            .map(|(i, v)| {
                if !matches!(kinds[i], Some("list-row" | "list-section-header")) {
                    return v.clone();
                }
                let mut facts = position(&kinds, i, style.text() == Some("plain"), lined);
                if cells.is_object() && kinds[i] == Some("list-row") {
                    let line = facts.has("line") && truthy(cells.at("isLined"));
                    facts.assign("line", None);
                    if line {
                        mark(&mut facts, "line")
                    }
                    facts = merge(&facts, cells.at("numbers"))
                }
                let mut told = gives.clone();
                told.put("numbers", facts);
                merge(v, &F::object([("gives", told)]))
            })
            .collect();
        if let Some(k) = key {
            out.put("arguments", merge(given, &F::object([(k, F::List(rows))])))
        } else {
            out.put(slot, F::List(rows))
        }
        out
    }
}
