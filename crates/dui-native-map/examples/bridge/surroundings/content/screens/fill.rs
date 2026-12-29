//! Apply class and inherited facts in their declared order before assigning
//! labels and themes. Unknown calendar inputs stay visible to the caller.
use super::*;
pub(super) fn filled(node: Js, read: Js, primary: Js, rest: Js) -> Result<(Js, Js), Js> {
    let mut filled = slots::join(
        &[read, primary, rest],
        single(port("defaultContent"), node)?,
        read.field("hidden"),
    )?;
    let platform = node.field("platform");
    let exact = pair(port("contentRules"), platform, node.field("type"))?.field("exact");
    let dialog = exact.field("$dialog");
    let bar = exact.field("$bar");
    let offers = exact.field("$offers");
    let args = fallback(node.field("arguments"), fresh);
    let control = read.field("control");
    if truth(dialog) {
        filled = triple(port("dialogSlots"), filled, dialog, platform)?
    }
    if truth(offers) {
        assign(
            primary.field("numbers"),
            triple(
                port("offeredRoom"),
                fallback(filled.field("content"), array),
                offers,
                args,
            )?,
        )
    }
    if truth(bar)
        && (!(equal(bar, text("page")) || equal(bar, text("screen")))
            || control.is("kind", "navigation-bar"))
    {
        let arranged = triple(port("barSlots"), filled, bar, args)?;
        filled = arranged.field("slots");
        set(
            primary,
            text("variant"),
            fallback(arranged.field("variant"), || primary.field("variant")),
        );
        assign(primary.field("numbers"), arranged.field("numbers"));
        extend_array(
            rest.field("unresolved"),
            fallback(arranged.field("unread"), array),
        )
    }
    let gives = node.field("gives");
    let variant = control.field("variant");
    let local = fallback(variant, || {
        fallback(primary.field("variant"), || rest.field("variant"))
    });
    let here = triple(
        port("statesAt"),
        node.field("environment"),
        platform,
        object([("kind", control.field("kind")), ("variant", local)]),
    )?;
    let states = array();
    extend_array(states, fallback(gives.field("states"), array));
    extend_array(states, here);
    let facts = callback(
        port("withFacts"),
        &[
            control,
            object([("states", states), ("numbers", gives.field("numbers"))]),
            primary,
            rest,
            object([
                ("states", array()),
                ("variant", fallback(variant, || gives.field("variant"))),
            ]),
        ],
    )?;
    let dated = slots::calendar(facts, node, filled, primary, rest)?;
    if !truth(dated) {
        extend_array(
            rest.field("unresolved"),
            keys(spread(primary.field("calendar"), rest.field("calendar"))),
        )
    }
    let resolved = fallback(dated, || facts);
    let banded = triple(
        port("withWheelBands"),
        resolved,
        filled,
        primary.field("bands"),
    )?;
    if !truth(banded) {
        append(primary.field("unresolved"), text("selectionOverlayBuilder"))
    }
    let result = if absent(banded) {
        resolved
    } else {
        filled = banded.field("slots");
        banded.field("control")
    };
    filled = pair(
        port("withLastLetter"),
        filled,
        fallback(primary.field("lastShows"), || rest.field("lastShows")),
    )?;
    let labels = filled.field("text");
    if truth(labels) {
        let empty = mapped(labels, |_, v| Ok(boolean(equal(v, text("")))))?;
        if truth(pair(
            port("plan"),
            text("emptyText"),
            object([("kind", control.field("kind")), ("empty", empty)]),
        )?) {
            pair(port("remove"), filled, text("text"))?;
        }
    }
    if filled.yes("content") {
        let select = fallback(primary.field("select"), || rest.field("select"));
        set(
            filled,
            text("content"),
            triple(
                port("withSelected"),
                filled.field("content"),
                select,
                single(port("bindingKind"), platform)?,
            )?,
        )
    }
    let words = single(port("changeRules"), platform)?.field("words");
    filled = callback(
        port("withWords"),
        &[filled, result, node.field("speaker"), words],
    )?;
    let styled = pair(port("withThemeColors"), result, node.field("theme"))?;
    let order = pair(port("plan"), text("slotOrder"), keys(filled))?;
    Ok((
        styled,
        mapped(order, |_, slot| Ok(list(&[slot, get(filled, slot)])))?,
    ))
}
