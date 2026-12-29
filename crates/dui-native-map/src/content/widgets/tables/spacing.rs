//! List spacing belongs to the boundary between sections. An explicit
//! margin can override either half even when a title suppresses the top.
use super::{F, args, field, items, pair, present, text, truthy, with_args, without, word};

fn between(sections: &[F], at: usize, usual: &F) -> Option<(f64, f64)> {
    let spacing = [at, at - 1]
        .into_iter()
        .map(|i| args(&sections[i]).at("listSectionSpacing"))
        .find(|v| present(v))
        .unwrap_or(usual);
    if word(spacing) == "compact" {
        Some((6., 6.))
    } else {
        spacing.number().map(|n| (n, 0.))
    }
}

fn sides(margins: &F, padding: &mut F) {
    let given = args(margins);
    let Some(length) = given.at("length").number() else {
        return;
    };
    let all = text("all");
    for edge in items(field(given, "edges").unwrap_or(&all)) {
        let names: &[&str] = match word(edge) {
            "top" => &["paddingTop"],
            "bottom" => &["paddingBottom"],
            "leading" => &["paddingStart"],
            "trailing" => &["paddingEnd"],
            "horizontal" => &["paddingStart", "paddingEnd"],
            "vertical" => &["paddingTop", "paddingBottom"],
            "all" => &["paddingTop", "paddingBottom", "paddingStart", "paddingEnd"],
            _ => &[],
        };
        for name in names {
            padding.put(name, F::numeric(length))
        }
    }
}

pub(super) fn spaced(sections: &[F], usual: &F) -> Vec<F> {
    sections
        .iter()
        .enumerate()
        .map(|(i, section)| {
            let mut padding = F::object([("paddingTop", F::Null), ("paddingBottom", F::Null)]);
            if i > 0
                && !truthy(section.at("slots").at("title"))
                && let Some((_, top)) = between(sections, i, usual)
            {
                padding.put("paddingTop", F::numeric(top))
            }
            if i + 1 < sections.len()
                && let Some((bottom, _)) = between(sections, i + 1, usual)
            {
                padding.put("paddingBottom", F::numeric(bottom))
            }
            sides(args(section).at("listSectionMargins"), &mut padding);
            let mut out = with_args(
                section,
                without(args(section), &["listSectionSpacing", "listSectionMargins"]),
            );
            for (k, v) in padding.pairs() {
                if present(v) {
                    super::pushed(&mut out, "declares", pair(k, v.clone()))
                }
            }
            out
        })
        .collect()
}
