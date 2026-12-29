//! Combine outer defaults, widget declarations and actual converter writes
//! without losing source identity or handing a fact to the converter twice.
use super::*;
pub(super) struct Styles {
    pub element: Js,
    pub style: Js,
    pub problems: Js,
    pub from: Js,
    pub facts: Js,
    pub dressed: Js,
}
pub(super) fn begin(
    p: &Prepared,
    convert: Js,
    id: Js,
    location: Js,
    parent: Js,
) -> Result<Styles, Js> {
    let Prepared {
        node,
        primary,
        rest,
        read,
        prepared,
        ..
    } = *p;
    let platform = node.field("platform");
    let kind = node.field("type");
    let tag = fallback(kind, || node.field("control").field("kind"));
    let from = object([
        ("syntax", text("inline")),
        ("text", fallback(tag, || text(""))),
        ("location", location),
    ]);
    let outer = triple(
        port("factsOfOuter"),
        platform,
        kind,
        fallback(node.field("facts"), array),
    )?;
    let facts = array();
    for v in entries(outer).chain(entries(prepared.field("inside"))) {
        if !includes(primary.field("handed"), v) {
            append(facts, v)
        }
    }
    let (general, told) = if truth(read) {
        let control = read.field("control");
        let parts = pair(
            port("splitFacts"),
            write(control, "platform", platform),
            facts,
        )?;
        let sizes = fallback(parts.field("numbers"), fresh);
        if length(keys(sizes)) > 0 {
            set(
                read,
                text("control"),
                write(control, "numbers", spread(control.field("numbers"), sizes)),
            )
        }
        (parts.field("rest"), parts.field("told"))
    } else {
        (facts, array())
    };
    let declared = if length(general) > 0 {
        triple(convert, general, NONE, p.rules.field("styleOptions"))?
    } else {
        fresh()
    };
    let defaults = array();
    for rows in [
        primary.field("style"),
        fallback(node.field("declares"), array),
        rest.field("style"),
    ] {
        extend_array(defaults, rows)
    }
    if truth(fallback(primary.field("lastShows"), || {
        rest.field("lastShows")
    })) {
        append(defaults, list(&[text("textMask"), text("none")]))
    }
    let style = pair(port("declarations"), defaults, from)?;
    extend_array(style, fallback(declared.field("style"), array));
    let element = object([
        ("kind", text("element")),
        ("id", id),
        ("tag", tag),
        ("location", location),
    ]);
    if primary.yes("symbol") {
        set(element, text("symbol"), primary.field("symbol"));
        if truth(p.look) {
            set(
                element,
                text("control"),
                pair(
                    port("withThemeColors"),
                    object([("kind", text("theme-icon")), ("look", p.look)]),
                    node.field("theme"),
                )?,
            )
        }
    }
    if primary.yes("particles") {
        set(element, text("particles"), primary.field("particles"))
    }
    if primary.yes("image") {
        set(element, text("role"), text("image"));
        set(
            element,
            text("props"),
            object([(
                "src",
                object([("kind", text("literal")), ("value", primary.field("image"))]),
            )]),
        )
    }
    set(node, text("texts"), p.texts);
    set(
        node,
        text("look"),
        fallback(read.field("control").field("look"), || parent.field("look")),
    );
    set(node, text("shown"), read.field("control"));
    Ok(Styles {
        element,
        style,
        problems: fallback(declared.field("unresolvedStyle"), array),
        from,
        facts: if length(told) > 0 { facts } else { general },
        dressed: fallback(declared.field("parts"), array),
    })
}
pub(super) fn finish(
    s: &Styles,
    p: &Prepared,
    children: Js,
    convert: Js,
    names: Js,
    screen: Js,
) -> Outcome {
    let Styles {
        element,
        style,
        from,
        facts,
        dressed,
        problems,
    } = *s;
    let read = p.read;
    let control = element.field("control");
    let partial = if truth(read) {
        let original = read.field("control");
        let styled = object([
            ("platform", p.node.field("platform")),
            ("kind", original.field("kind")),
            ("variant", original.field("variant")),
            ("states", control.field("state")),
            ("numbers", control.field("numbers")),
            ("facts", facts),
            ("icons", slots::icons(control, children)),
        ]);
        triple(port("controlParts"), styled, convert, children)?
    } else {
        NONE
    };
    if partial.field("parts").yes("length") {
        set(
            element,
            text("control"),
            write(control, "parts", partial.field("parts")),
        )
    }
    let reported = if truth(partial) {
        let out = array();
        for row in entries(dressed) {
            if !row.yes("on") {
                append(out, row)
            }
        }
        extend_array(out, partial.field("open"));
        out
    } else {
        dressed
    };
    let rows = if truth(read) {
        reported
    } else {
        pair(port("withChildParts"), dressed, children)?
    };
    let shown = triple(
        port("shownParts"),
        rows,
        element.field("tag"),
        element.field("control"),
    )?;
    extend_array(style, shown.field("style"));
    extend_array(problems, shown.field("unresolvedStyle"));
    if length(style) > 0 {
        set(element, text("style"), style)
    }
    pair(port("withModelNames"), children, names)?;
    triple(port("withoutLimit"), children, style, from)?;
    if length(children) > 0 {
        set(element, text("children"), children)
    }
    let selected = fallback(p.primary.field("selected"), || p.rest.field("selected"));
    if truth(selected) {
        let reason = triple(port("selectIn"), screen, element, selected)?;
        if truth(reason) {
            append(problems, write(from, "reason", reason))
        }
    }
    if length(problems) > 0 {
        set(element, text("unresolvedStyle"), problems)
    }
    Ok(element)
}
