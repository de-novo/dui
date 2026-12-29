//! Compose drawer state uses whole screen pixels. Only the remaining
//! visible share dims the underlying page.
use super::{
    F, Tree, boxed, last, list, merge, name, pair, reported, text,
    windows::{length, wide},
    with_args, without,
};
use crate::foundation::number::six_decimals;

fn shrink() -> F {
    pair(
        "shrink",
        F::object([("kind", text("number")), ("value", F::numeric(0.))]),
    )
}

fn offset(
    item: &F,
    rules: &F,
    state: &F,
    scale: Option<f64>,
) -> Option<(F, f64, f64, Option<String>)> {
    let args = state.at("arguments");
    let field = rules.string("offset")?;
    let offset = args.at(field).number()?;
    let mut rest = without(args, &[field]);
    let class = last(name(item));
    let mut distance = 0.;
    let mut share = 1.;
    let mut error = None;
    let mut status = Some("open");
    if offset > 0. {
        error = Some(format!(
            "The sheet of {class} is past its open place, where it does not stay"
        ))
    } else if offset < 0. {
        if let Some(density) = scale.filter(|n| *n > 0.) {
            let away = -(offset + 0.5).floor() / density;
            let width = rules.at("width").number()?;
            if away >= width {
                status = Some("closed")
            } else {
                distance = away;
                share = 1. + offset / density / width
            }
        } else {
            status = None;
            error = Some(format!(
                "The sheet of {class} is placed in pixels of the screen, and the surroundings do not include its density"
            ))
        }
    }
    if let Some(key) = status {
        rest.put(rules.string("value")?, rules.at(key).clone())
    }
    Some((with_args(state, rest), distance, share, error))
}

impl Tree<'_> {
    pub(super) fn drawer(&self, item: &F, density: Option<f64>) -> Option<F> {
        let rules = self.rules.field("drawers")?;
        let rule = rules.at("views").field(last(name(item)))?;
        let mut args = merge(item.at("arguments"), &F::Null);
        let mut out = item.clone();
        let mut away = 0.;
        let mut share = 1.;
        let key = rules.string("state")?;
        if let Some((state, distance, alpha, reason)) = offset(item, rules, args.at(key), density) {
            args.put(key, state);
            away = distance;
            share = alpha;
            if let Some(reason) = reason {
                out = reported(out, reason)
            }
        }
        let page = rule.string("page");
        if let Some(k) = page
            && let Some(v) = args.field(k)
        {
            args.put(
                k,
                boxed("drawer page", vec![wide(), shrink()], list(v).to_vec()),
            )
        }
        if away != 0. {
            if let Some(k) = rule.string("sheet")
                && let Some(v) = args.field(k)
            {
                let mut style = vec![
                    pair("marginStart", length(six_decimals(-away), "px")),
                    shrink(),
                ];
                if page.is_none() {
                    style.push(pair(
                        "display",
                        F::object([("kind", text("keyword")), ("value", text("flex"))]),
                    ))
                }
                args.put(k, boxed("drawer place", style, list(v).to_vec()))
            }
            if page.is_none() {
                out.put("scrimShare", F::numeric(share))
            }
        }
        out.put("arguments", args);
        Some(out)
    }
}
