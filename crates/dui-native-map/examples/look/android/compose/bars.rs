//! The bars at the top and the bottom of a page in the `compose` look: the top bar with one
//! row, with two and with a search bar, the bar at the bottom and its flexible form.
use super::*;

const ROW: &str = "navigation-bar-compose";
const SCROLLED: &str = "is:scrolled=1";
const CENTERED: &str = "is:centered=1";
/// The bars with two rows, by the variant of the model.
const TWO_ROWS: [&str; 5] = [
    "medium",
    "large",
    "medium-flexible",
    "large-flexible",
    "two-rows",
];

fn no_room() -> Js {
    js!({ padding: 0, paddingTop: 0, paddingBottom: 0, gap: 0 })
}

/// The title and the subtitle of a case, as parts, and where they stand.
struct Titles {
    parts: Js,
    title: Js,
    last: Js,
}
fn titles(look: Look, id: &str) -> Result<Titles, Js> {
    let labels = look.labels(id);
    let (title, subtitle) = (taken(labels, 0)?, taken(labels, 1)?);
    let words = |name: &str, one: Js| -> Outcome {
        let Typed { kind, style, .. } = look.styled(one.need("text"))?;
        Ok(js!({
            name: name,
            type: kind,
            style: { whiteSpace: "nowrap", ..style, color: look.color(id, name)? },
            slot: name,
        }))
    };
    let parts = js!([words("title", title)?]);
    if truth(subtitle) {
        append(parts, words("subtitle", subtitle)?)
    }
    let last = if absent(subtitle) { title } else { subtitle };
    Ok(Titles {
        parts,
        title: title.need("frame"),
        last: last.need("frame"),
    })
}

/// The bar with one row. The title keeps clear of the edge when no icon stands before it, and a
/// title in the middle is in the middle of the bar, unless an icon or an action is in its way.
fn one_row(root: Js, look: Look) -> Result<(), Js> {
    let leading = look.frame(ROW, "leading")?;
    let bare = titles(look, &format!("{ROW}-bare"))?.title;
    let Titles { parts, title, .. } = titles(look, &format!("{ROW}-subtitle"))?;
    let edge = number(leading, "x");
    let inset = number(title, "x") - edge - number(leading, "width");
    let share = || js!({ grow: 1, shrink: 0, flexBasis: 0 });
    restyled(
        root,
        js!({
            minHeight: look.whole(ROW).need("height"),
            paddingX: leading.need("x"),
            background: look.color(ROW, "container")?,
        }),
    );
    let scrolled = look.color(ROW, "scrolled")?;
    put(
        root,
        "when",
        js!([on!([SCROLLED], { background: scrolled })]),
    );
    let words = js!({
        name: "titles",
        only: ["slot:title"],
        style: {
            direction: "column",
            grow: 1,
            shrink: 1,
            minWidth: 0,
            paddingStart: number(bare, "x") - edge,
            paddingEnd: inset,
        },
        when: [
            on!(["slot:leading"], { paddingStart: inset }),
            on!(["variant:centered"], { grow: 0, alignItems: "center", paddingStart: inset }),
        ],
        parts: parts,
    });
    // A side without an icon has the same share, so that the title is in the middle.
    let free = |slot: &str| {
        js!({
            name: format!("no-{slot}"),
            only: ["variant:centered", format!("!slot:{slot}")],
            style: share(),
        })
    };
    let parts = js!([
        free("leading"),
        {
            name: "leading",
            style: { alignItems: "center", color: look.color(ROW, "navigation")? },
            when: [on!(["variant:centered"], { ..share() })],
            slot: "leading",
        },
        words,
        clone_value(named(root, "content")?),
        clone_value(named(root, "space")?),
        {
            name: "actions",
            style: { alignItems: "center", color: look.color(ROW, "actions")? },
            when: [on!(["variant:centered"], { ..share(), justifyContent: "end" })],
            slot: "actions",
        },
        free("actions"),
        clone_value(named(root, "bottom")?),
    ]);
    put(root, "parts", parts);
    Ok(())
}

/// The first row of a taller bar, with the icons, and the second one with the title at the
/// bottom, which takes all of the height that the first one leaves.
fn two_rows(look: Look, variant: &str, heights: Js, parts: Js) -> Result<(), Js> {
    let id = &format!("navigation-bar.{variant}-compose");
    let read = |id: &str| -> Result<Option<(Js, Titles)>, Js> {
        Ok(if truth(look.case(id)) {
            Some((look.whole(id).need("height"), titles(look, id)?))
        } else {
            None
        })
    };
    let (plain, full) = (read(id)?, read(&format!("{id}-subtitle"))?);
    let leading = look.frame(id, "leading")?;
    // The icons stand in the middle of the first row.
    let row = number(leading, "y") * 2. + number(leading, "height");
    let below = |(height, titles): &(Js, Titles)| {
        as_number(*height) - number(titles.last, "y") - number(titles.last, "height")
    };
    let only = || js!([format!("variant:{variant}")]);
    append(
        parts,
        js!({
            name: "icons",
            only: only(),
            style: {
                alignItems: "center",
                height: row,
                paddingX: leading.need("x"),
                justifyContent: "spaceBetween",
            },
            parts: [
                {
                    name: "leading",
                    style: { alignItems: "center", color: look.color(id, "navigation")? },
                    slot: "leading",
                },
                { name: "space", style: { grow: 1 } },
                {
                    name: "actions",
                    style: { alignItems: "center", color: look.color(id, "actions")? },
                    slot: "actions",
                },
            ],
        }),
    );
    let Some(plain) = plain else {
        need(NONE, "title");
        return Ok(());
    };
    let when = array();
    if let Some(full) = &full {
        append(when, on!(["slot:subtitle"], { paddingBottom: below(full) }))
    }
    append(when, on!([CENTERED], { alignItems: "center" }));
    append(
        parts,
        js!({
            name: "titles",
            only: only(),
            style: {
                direction: "column",
                justifyContent: "end",
                grow: 1,
                paddingX: plain.1.title.need("x"),
                paddingBottom: below(&plain),
            },
            when: when,
            parts: full.as_ref().unwrap_or(&plain).1.parts,
        }),
    );
    append(heights, on!([..only()], { minHeight: plain.0 }));
    if let Some(full) = full {
        append(
            heights,
            on!([..only(), "slot:subtitle"], { minHeight: full.0 }),
        )
    }
    Ok(())
}

/// The bar with a search bar in it, which stands in the middle of the room between the icons.
/// Its old form has no color of its own.
fn with_search(root: Js, look: Look) -> Result<(), Js> {
    let id = "navigation-bar.search-compose";
    let both = "variant:search|top-search";
    let input = look.frame(id, "input")?;
    let leading = look.frame(&format!("{id}-icons"), "leading")?;
    push(
        root,
        "when",
        &[
            on!([both], { minHeight: 0, paddingX: 0 }),
            on!(["variant:search"], { background: look.color(id, "container")? }),
            on!(["variant:search", SCROLLED], { background: look.color(id, "scrolled")? }),
            on!(["variant:top-search"], { background: "#00000000" }),
        ],
    );
    let edge = leading.need("x");
    push(
        named(root, "leading")?,
        "when",
        &[on!([both], { marginStart: edge })],
    );
    push(
        named(root, "actions")?,
        "when",
        &[on!([both], { marginEnd: edge })],
    );
    append(
        change(named(root, "content")?, "when"),
        on!([both], {
            paddingX: input.need("x"),
            paddingY: input.need("y"),
            minWidth: 0,
            justifyContent: "center",
        }),
    );
    Ok(())
}

pub(super) fn navigation_bar(look: Look) -> Outcome {
    let one = extended(look.entry, |_, root| {
        one_row(root, look)?;
        with_search(root, look)
    })?;
    drop_member(one, "open");
    let (heights, parts) = (array(), array());
    for variant in TWO_ROWS {
        two_rows(look, variant, heights, parts)?
    }
    let reset = js!({ ..no_room(), paddingX: 0, direction: "column", alignItems: "stretch" });
    let made = variants(one, &TWO_ROWS.join("|"), reset, parts)?;
    spill(made.need("root").need("when"), heights);
    Ok(made)
}

/// The bar at the bottom of a page: its content below a small room, and a floating action
/// button that has a room of its own at the end.
pub(super) fn bottom_bar(root: Js, look: Look) -> Result<(), Js> {
    let (bar, action) = ("toolbar-compose-bar", "toolbar-compose-fab");
    let flexible = "toolbar.flexible-compose-bar";
    let whole = look.whole(bar);
    let (width, height) = (number(whole, "width"), number(whole, "height"));
    let first = look.frame(bar, "first")?;
    let fab = look.frame(action, "fab")?;
    let spread = look.frame(flexible, "first")?;
    // The content is in the middle of what the room above it leaves.
    let above = number(first, "y") * 2. + number(first, "height") - height;
    let edge = first.need("x");
    let (background, color) = (look.color(bar, "container")?, look.color(bar, "content")?);
    restyled(
        root,
        js!({
            minHeight: whole.need("height"),
            ..no_room(),
            paddingTop: above,
            paddingStart: edge,
            paddingEnd: edge,
            background: background,
            color: color,
        }),
    );
    append(
        change(root, "when"),
        on!(["variant:flexible"], {
            minHeight: look.whole(flexible).need("height"),
            paddingTop: 0,
            paddingStart: spread.need("x"),
            paddingEnd: spread.need("x"),
        }),
    );
    append(
        change(named(root, "items")?, "when"),
        on!(["variant:flexible"], { justifyContent: "spaceBetween" }),
    );
    let end = width - number(fab, "x") - number(fab, "width") - number(first, "x");
    put(
        named(root, "action")?,
        "style",
        js!({ alignSelf: "start", marginTop: number(fab, "y") - above, marginEnd: end }),
    );
    Ok(())
}

struct Axis {
    variant: &'static str,
    along: &'static str,
    across: &'static str,
    from: &'static str,
    direction: &'static str,
    padding: &'static str,
}
const AXES: [Axis; 2] = [
    Axis {
        variant: "floating",
        along: "width",
        across: "height",
        from: "x",
        direction: "row",
        padding: "paddingX",
    },
    Axis {
        variant: "floating-vertical",
        along: "height",
        across: "width",
        from: "y",
        direction: "column",
        padding: "paddingY",
    },
];
const FLOATING: &str = "variant:floating|floating-vertical";

fn floating(look: Look, axis: &Axis) -> Outcome {
    let Axis {
        variant, direction, ..
    } = *axis;
    let id = &format!("toolbar.{variant}-compose-expanded");
    let inset = look.frame(id, "first")?.need(axis.from);
    let layout = || js!({ direction: direction, alignItems: "center" });
    let raised = look.size(
        &format!("toolbar.{variant}-compose-fab-expanded"),
        &["elevation"],
    );
    let parts = array();
    for slot in ["leading", "content", "trailing"] {
        let one = js!({ name: slot, style: layout() });
        if slot != "content" {
            put(one, "when", js!([on!(["!expanded"], { display: "none" })]))
        }
        put(one, "slot", text(slot));
        append(parts, one)
    }
    Ok(js!({
        name: variant,
        only: [format!("variant:{variant}")],
        style: {
            ..layout(),
            [axis.across]: look.whole(id).need(axis.across),
            [axis.padding]: inset,
            borderRadius: ROUND,
            background: look.color(id, "container")?,
            color: look.color(id, "content")?,
        },
        when: [
            // With an action button only that button shows while the toolbar is collapsed.
            on!(["slot:action"], { elevation: raised? }),
            on!(["slot:action", "!expanded"], { visibility: "hidden" }),
        ],
        parts: parts,
    }))
}

/// The room of the floating action button. While the toolbar is collapsed it is larger and
/// reaches over the hidden bar.
fn beside(look: Look) -> Outcome {
    let room = |state: &str| -> Outcome {
        let id = format!("toolbar.floating-compose-fab{state}");
        Ok(look.frame(&id, "fab")?.need("width"))
    };
    let (small, large) = (room("-expanded")?, room("")?);
    let over = |variant: &str, side: &str| {
        on!(["!expanded", format!("variant:{variant}")], {
            square: large,
            [side]: as_number(small) - as_number(large),
        })
    };
    Ok(js!({
        name: "beside",
        only: [FLOATING],
        style: { square: small },
        when: [over("floating", "marginStart"), over("floating-vertical", "marginTop")],
        slot: "action",
    }))
}

/// The floating toolbars: a round bar of tools, in a row or a column, and the floating action
/// button beside it, which covers the bar while the toolbar is collapsed.
pub(super) fn toolbar(look: Look) -> Outcome {
    extended(look.entry, |_, root| {
        bottom_bar(root, look)?;
        let parts = array();
        for one in each(root.need("parts"), "forEach") {
            put(
                one,
                "only",
                js!([format!("!{FLOATING}"), ..listed(one.need("only"))]),
            );
            append(parts, one)
        }
        for axis in &AXES {
            append(parts, floating(look, axis)?)
        }
        append(parts, beside(look)?);
        put(root, "parts", parts);
        for axis in &AXES {
            let Axis {
                variant,
                along,
                across,
                from,
                direction,
                ..
            } = *axis;
            let id = &format!("toolbar.{variant}-compose-fab-expanded");
            let (second, fab) = (look.frame(id, "second")?, look.frame(id, "fab")?);
            let inset = number(look.frame(id, "first")?, from);
            let gap = number(fab, from) - number(second, from) - number(second, along) - inset;
            let when = change(root, "when");
            append(
                when,
                on!([format!("variant:{variant}")], {
                    minHeight: 0,
                    width: "fit",
                    padding: 0,
                    paddingTop: 0,
                    paddingStart: 0,
                    paddingEnd: 0,
                    background: "#00000000",
                    direction: direction,
                    alignItems: "center",
                    gap: gap,
                }),
            );
            append(
                when,
                on!([format!("variant:{variant}"), "slot:action"], {
                    [across]: look.whole(id).need(across),
                }),
            );
        }
        Ok(())
    })
}
