//! AppKit and UIKit fill bar slots from the caller's ordered items.
use super::{F, last, layout::present, list, merge, name, text, with_args, without};
use std::sync::LazyLock;

pub mod appearance;
mod desktop;
mod mobile;
mod screen;

static TABLE: LazyLock<serde_json::Result<F>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../../../rules/native-bars.v1.json"))
});

fn table() -> &'static F {
    TABLE.as_ref().unwrap_or(&F::Null)
}

fn args(v: &F) -> &F {
    v.at("arguments")
}

fn class(v: &F) -> &str {
    last(name(v))
}

fn flag(v: &F, k: &str) -> bool {
    v.at(k) == &F::Bool(true)
}

fn items(v: &F) -> &[F] {
    if present(v) { list(v) } else { &[] }
}

fn patch(v: &F, more: &F) -> F {
    with_args(v, merge(args(v), more))
}

fn joined(run: Vec<F>) -> F {
    let control = F::object([("kind", text("button-group")), ("variant", text("joined"))]);
    F::object([("control", control), ("content", F::List(run))])
}

fn slots(value: F) -> F {
    F::object([("slots", value)])
}

fn content(slots_in: &F, items: Vec<F>) -> F {
    slots(merge(
        &without(slots_in, &["content"]),
        &F::object([("content", F::List(items))]),
    ))
}

fn part(v: &F) -> &str {
    let name = v.text().or_else(|| v.string("type")).unwrap_or_default();
    last(name.split('(').next().unwrap_or_default())
}

pub fn search(items: &[F], usual: &[&str]) -> F {
    let mut center = vec![];
    let mut others = vec![];
    for item in items {
        let place = if matches!(part(item.at("type")), "UISearchBar" | "NSSearchField") {
            part(args(item).at("placement"))
        } else {
            ""
        };
        let read = || with_args(item, without(args(item), &["placement"]));
        if place == "toolbarPrincipal" {
            center.push(read())
        } else if matches!(place, "automatic" | "navigationBarDrawer") || usual.contains(&place) {
            others.push(read())
        } else {
            others.push(item.clone())
        }
    }
    F::object([("center", F::List(center)), ("others", F::List(others))])
}

pub use mobile::top;

pub fn arrange(filled: &F, kind: &str, given: &F) -> Option<F> {
    match kind {
        "toolbar" => Some(desktop::toolbar(filled, given)),
        "page" => Some(desktop::page(filled, given)),
        "window" => Some(desktop::window(filled, given)),
        "group" => Some(desktop::group(filled, given)),
        "screen" => Some(screen::screen(filled, given)),
        "segmentGroup" => Some(screen::segments(filled, given)),
        "controlGroup" => Some(screen::controls(filled, given)),
        "files" => Some(screen::files(filled)),
        "navigationItem" => Some(mobile::navigation(filled, given)),
        "navigationBar" => Some(mobile::bar(filled, given)),
        "tools" => Some(mobile::tools(filled)),
        "tabBar" => Some(mobile::tabs(filled, given)),
        _ => None,
    }
}
