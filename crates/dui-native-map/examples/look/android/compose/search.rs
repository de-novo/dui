//! The search bars of the `compose` look: the bar itself, and the view it expands into, as a
//! panel below the bar or over the whole screen. And the segmented buttons.
use super::*;

/// The space between the leading icon and the text, where the host drew the text.
fn text_gap(look: Look) -> Result<f64, Js> {
    let id = "search-field-compose-icon";
    let icon = look.frame(id, "leadingIcon")?;
    let words = look.frame(id, "text")?;
    Ok(number(words, "x") - number(icon, "x") - number(icon, "width"))
}

/// A collapsed bar: Compose draws no lens of its own, only the icons the app gives. At the top
/// of a page that has scrolled under it, it has another color.
pub(super) fn field(look: Look) -> Outcome {
    let scrolled = look.color("navigation-bar.search-compose", "scrolledBar")?;
    extended(look.entry, |_, root| {
        let style = root.need("style");
        put(style, "gap", numeric(text_gap(look)?));
        // A bar without a text is a little taller, with the placeholder in its middle.
        let height = look.whole("search-field-compose").need("height");
        let when = js!([
            ..listed(root.need("when")),
            on!(["slot:placeholder", "!slot:text"], { height: height }),
            on!(["is:scrolled=1"], { background: scrolled }),
        ]);
        put(root, "when", when);
        // `SearchBarDefaults.ShadowElevation` is zero.
        drop_member(style, "elevation");
        let parts = kept(root.need("parts"), |one| !is_named(one, "lens"));
        put(root, "parts", parts);
        Ok(())
    })
}

/// The view of an expanded bar: the bar, a divider or a gap, and the results.
pub(super) fn view(look: Look) -> Outcome {
    let id = |variant: &str| format!("search-view.{variant}-compose");
    let color = |variant: &str, name: &str| look.color(&id(variant), name);
    let at = |variant: &str, name: &str| look.frame(&id(variant), name);
    let corner = |name: &str| look.size(&id("docked"), &["corners", name]);
    let bar = Look {
        entry: look.control("search-field"),
        ..look
    };
    let bar = field(bar)?.need("root");
    let (whole, input) = (at("docked", "view")?, at("docked", "input")?);
    let space = at("full-screen", "input")?.need("y");
    let contained = at("contained", "input")?;
    let below = number(at("contained", "result")?, "y")
        - number(contained, "y")
        - number(contained, "height");
    let line = number(at("docked", "result")?, "y") - number(input, "height");
    let ground = color("docked", "container")?;
    let gap = look.size(&id("docked-gap"), &["gap"])?;
    let style = bar.need("style");
    let parts = kept(bar.need("parts"), |one| {
        !equal(one.need("slot"), text("content"))
    });
    Ok(js!({
        source: "measured",
        root: {
            name: "view",
            style: {
                direction: "column",
                color: color("docked", "text")?,
                overflow: "hidden",
                width: whole.need("width"),
            },
            when: [
                on!(["variant:docked"], {
                    minHeight: whole.need("height"),
                    borderRadius: corner("docked")?,
                    background: ground,
                }),
                on!(["variant:docked-gap"], { gap: gap }),
                on!(["variant:full-screen|contained"], {
                    width: "fill",
                    height: "fill",
                    background: ground,
                }),
                on!(["variant:contained"], { background: color("contained", "container")? }),
            ],
            parts: [
                {
                    name: "scrim",
                    only: ["variant:docked-gap"],
                    style: {
                        inset: 0,
                        position: "fixed",
                        background: color("docked-gap", "scrim")?,
                    },
                },
                {
                    name: "bar",
                    style: {
                        alignItems: "center",
                        height: input.need("height"),
                        paddingX: style.need("paddingX"),
                        gap: style.need("gap"),
                    },
                    when: [
                        on!(["variant:docked-gap"], { borderRadius: ROUND, background: ground }),
                        on!(["variant:full-screen"], { marginY: space }),
                        on!(["variant:contained"], {
                            marginX: contained.need("x"),
                            marginTop: contained.need("y"),
                            marginBottom: below,
                        }),
                    ],
                    parts: parts,
                },
                {
                    name: "divider",
                    only: ["!variant:docked-gap|contained"],
                    style: { height: line, background: color("docked", "divider")? },
                },
                {
                    name: "results",
                    type: "bodyLarge",
                    style: { direction: "column", overflow: "hidden" },
                    when: [on!(["variant:docked-gap"], {
                        borderRadius: corner("dropdown")?,
                        background: ground,
                    })],
                    slot: "content",
                },
            ],
        },
    }))
}

const SEGMENTS: &str = "segmented-control-compose";

/// What the picture says about the room of a check: the row has as many equal segments as
/// labels, and the widest label is the only content of its own segment.
fn check_room(look: Look, border: f64, padding: f64) -> f64 {
    let labels: Vec<_> = each(look.labels(SEGMENTS), "map")
        .map(|one| number(one.need("frame"), "width"))
        .collect();
    let count: f64 = labels.iter().map(|_| 1.).sum();
    let segment = (number(look.own(SEGMENTS), "width") + border * (count - 1.)) / count;
    let widest = labels.iter().fold(f64::NEG_INFINITY, |a, &b| {
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else {
            a.max(b)
        }
    });
    segment - 2. * padding - widest
}

/// A segment. The segments are as wide as the widest label with the check beside it, chosen or
/// not: without the check, its room is shared by both sides of the label. Neighbors share the
/// line between them, so a segment is counted here from its left line up to the next one, and
/// the outline of the row closes the last one.
pub(super) fn segment(look: Look) -> Outcome {
    extended(look.entry, |_, root| {
        let style = root.need("style");
        let (padding, gap) = (number(style, "paddingX"), number(style, "gap"));
        let row = look.control("segmented-control").need("root");
        let border = number(named(row, "outline")?.need("style"), "border");
        let room = check_room(look, border, padding);
        let taken = number(named(root, "check")?.need("style"), "square") + gap;
        if room != taken {
            fail(&format!(
                "a check has {} dp in the picture, not {}",
                shown(room),
                shown(taken)
            ))?;
        }
        // Compose counts the room from the outer sides of both lines; only the left one is here.
        let beside = padding - border;
        put(style, "paddingX", numeric(beside));
        let disabled = look.color(SEGMENTS, "disabledActiveContainer")?;
        let shared = beside + room / 2.;
        push(
            root,
            "when",
            &[
                on!([], { paddingEnd: beside }),
                on!(["!selected", "!slot:icon"], { paddingStart: shared, paddingEnd: shared }),
                on!(["selected", "disabled"], { background: disabled }),
            ],
        );
        Ok(())
    })
}

pub(super) fn segmented_control(look: Look) -> Outcome {
    extended(look.entry, |_, root| {
        let border = named(root, "outline")?.need("style").need("border");
        let item = named(root, "item")?;
        for one in each(item.need("when"), "map") {
            for side in ["marginStart", "marginEnd"] {
                drop_member(one.need("style"), side)
            }
        }
        put(
            item,
            "style",
            js!({
                borderLeftWidth: border,
                borderLeftStyle: "solid",
                borderLeftColor: "#00000000",
            }),
        );
        put(root.need("style"), "paddingEnd", border);
        Ok(())
    })
}
