//! The page of a search and the carousel.
use super::*;
use windows::Window;

const QUIET: &str = "$onSurfaceVariant";
const INK: &str = "$onSurface";

pub(super) fn search_view(from: Js, facts: Facts) -> Outcome {
    let compose = from.need("compose");
    let id = "search-view.full-screen-text";
    let window = Window::new(facts, id)?;
    let bar = window.named("open_search_view_toolbar")?;
    let line = window.named("open_search_view_divider")?;
    let back = window.view("AppCompatImageButton", 0)?;
    let clear = window.view("AppCompatImageButton", 1)?;
    let words = || js!({ grow: 1, minWidth: 0 });
    let picture = |name: &str, frame: Js, glyph: &str, color: &str, only: &str| {
        js!({
            name: name,
            only: [only],
            style: {
                ..centred(),
                width: frame.need("width"),
                height: frame.need("height"),
                color: color,
            },
            parts: [{ name: "i", style: { square: 24 }, glyph: glyph }],
        })
    };
    let empty = Window::new(facts, "search-view.full-screen");
    let own = js!({
        name: "view",
        style: {
            direction: "column",
            width: "fill",
            height: "fill",
            background: facts.paint(id, "ground", "$surfaceContainerHigh")?,
            color: INK,
        },
        parts: [
            {
                name: "bar",
                style: { alignItems: "center", height: bar.need("height") },
                parts: [
                    {
                        name: "leading-icon",
                        only: ["slot:leading-icon"],
                        style: { ..centred(), width: back.need("width"), height: back.need("height") },
                        slot: "leading-icon",
                    },
                    picture("back", back, "materialBack", INK, "!slot:leading-icon"),
                    {
                        name: "text",
                        style: { ..words(), ..window.font("tea", INK, false)? },
                        slot: "text",
                    },
                    {
                        name: "placeholder",
                        only: ["!slot:text"],
                        style: { ..words(), ..empty?.font("Search", QUIET, false)? },
                        slot: "placeholder",
                    },
                    picture("clear", clear, "materialClose", QUIET, "slot:text"),
                ],
            },
            {
                name: "line",
                style: { width: "fill", height: line.need("height"), background: "$outline" },
            },
            {
                name: "content",
                style: { direction: "column", grow: 1, ..window.font("Tea shops", QUIET, false)? },
                slot: "content",
            },
        ],
    });
    let out = js!({ source: "measured", root: own });
    let open = compose.need("search-view").need("open");
    if truth(open) {
        put(out, "open", open)
    }
    Ok(out)
}

/// The items of a carousel that shows its start, in the widths that each strategy gives them.
pub(super) fn carousel(facts: Facts) -> Outcome {
    let runs = array();
    for run in each(facts.probe("carousel", "row")?, "filter") {
        if !equal(taken(run, 2)?, text("#00000000")) {
            append(runs, run)
        }
    }
    let (first, second, small) = (at(runs, 0), at(runs, 1), at(at(runs, 2), 1));
    let gap = as_number(at(second, 0)) - as_number(at(first, 0)) - as_number(at(first, 1));
    let width = |one: Js| js!({ display: "flex", width: one });
    let rest = || js!({ display: "flex", grow: 1, shrink: 1, flexBasis: 0, minWidth: 0 });
    let plain = "!variant:hero|centered-hero|uncontained|full-screen";
    let item = js!({
        name: "item",
        repeat: "slot:content",
        slot: "item",
        style: { borderRadius: 28, overflow: "hidden", shrink: 0, background: "$surface" },
        when: [
            on!(["!variant:uncontained"], { display: "none" }),
            rule(js!([plain, "is:item=0"]), width(at(first, 1))),
            rule(js!([plain, "is:item=1"]), rest()),
            rule(js!([plain, "is:item=2"]), width(small)),
            rule(js!(["variant:hero|centered-hero|full-screen", "is:item=0"]), rest()),
            rule(js!(["variant:hero|centered-hero", "is:item=1"]), width(small)),
            rule(js!(["variant:centered-hero", "is:item=2"]), width(small)),
        ],
    });
    Ok(js!({
        source: "measured",
        open: [{ what: "The sizes of the items follow the scroll position" }],
        root: {
            name: "row",
            style: { gap: gap, paddingX: at(first, 0), width: "fill", minHeight: 0, overflow: "hidden" },
            parts: [item],
        },
    }))
}
