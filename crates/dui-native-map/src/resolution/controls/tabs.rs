//! The choice of a page and the order and visibility of its entries are
//! separate. Hiding an entry does not change the selected page.
use super::*;

pub(super) fn top(v: &F) -> Option<F> {
    let mut ordinary = vec![];
    let mut pinned = vec![];
    for (i, place) in v.at("places").items().iter().enumerate() {
        let name = word(place);
        if names(v.at("hidden")).any(|key| key == name) {
            continue;
        }
        if name == "pinned" {
            pinned.push(pos(i)?);
        } else {
            ordinary.push(pos(i)?);
        }
    }
    ordinary.extend_from_slice(&pinned);
    let mut numbers = F::object([("top-tabs", F::numeric(1.))]);
    if flag(v, "opens") {
        numbers.put("sidebar-button", F::numeric(1.));
    }
    Some(F::object([
        ("order", F::List(ordinary)),
        ("pinned", F::List(pinned)),
        ("numbers", numbers),
    ]))
}

pub(super) fn visibility(v: &F) -> Option<F> {
    let mut seen = F::object([]);
    for (id, one) in v.at("tab").pairs() {
        let args = one.at("arguments");
        if args.pairs().iter().any(|(k, _)| k != "sidebarVisibility") {
            return None;
        }
        let visible = match args.field("sidebarVisibility").map(word) {
            Some("hidden") => false,
            None | Some("visible" | "automatic") => true,
            _ => return None,
        };
        seen.put(id, F::Bool(visible));
    }
    for (id, value) in v.at("sidebarVisibility").pairs() {
        seen.put(
            id,
            F::Bool(match word(value) {
                "hidden" => false,
                "visible" | "automatic" => true,
                _ => return None,
            }),
        );
    }
    if v.pairs()
        .iter()
        .any(|(k, _)| !matches!(k.as_str(), "tab" | "sidebarVisibility"))
    {
        return None;
    }
    Some(seen)
}

pub(super) fn listed(v: &F) -> F {
    if let Some(visible) = v.field("visible") {
        return visible.clone();
    }
    let place = given(v, "place").map_or("automatic", word);
    let hidden = flag(v, "value")
        || (word(v.at("value")) == "hidden"
            && flag(v, "placed")
            && matches!(place, "sidebar" | "automatic"));
    F::Bool(!hidden)
}

pub(super) fn side(v: &F) -> F {
    let side = v.at("of").field(word(v.at("side")));
    let mut look = F::object([]);
    if let Some(value) = side.filter(|v| v.text().is_some_and(|s| !s.is_empty())) {
        look.put("variant", value.clone())
    }
    let size = word(v.at("size"));
    if !matches!(size, "" | "regular") {
        look.put("size", text(size))
    }
    F::object([
        ("isHidden", F::Bool(side == Some(&F::Null))),
        ("look", look),
    ])
}

pub(super) fn page(v: &F) -> F {
    if let Some(index) = v.field("index") {
        return index.clone();
    }
    let selected = v
        .at("stated")
        .items()
        .iter()
        .position(|state| word(state) == v.string("wanted").unwrap_or_default());
    selected
        .and_then(pos)
        .or_else(|| v.at("match").number().map(|n| F::numeric(n.max(0.))))
        .unwrap_or_else(|| F::numeric(0.))
}
pub(super) fn dots(v: &F) -> Option<F> {
    let mode = word(v.at("mode"));
    let count = v.at("count").number()?;
    if mode == "never" || count < 2. && mode != "always" {
        return None;
    }
    let mut control = F::object([("kind", text("page-indicator"))]);
    if word(v.at("background")) == "always" {
        control.put("variant", text("prominent"));
    }
    control.put(
        "numbers",
        F::object([
            ("count", v.at("count").clone()),
            ("index", v.at("index").clone()),
        ]),
    );
    Some(control)
}
