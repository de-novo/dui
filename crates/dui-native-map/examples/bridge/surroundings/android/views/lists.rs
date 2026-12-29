//! List scrolling, cursor bounds and file-backed font selection.
use super::*;
fn font_file() -> Outcome {
    let wanted = |k: &str| {
        entries(context("facts"))
            .find(|f| equal(f.field("path"), rule(k)) && !f.yes("on"))
            .unwrap_or(NONE)
            .field("value")
    };
    let weight = wanted("weight");
    let mut labels = Vec::new();
    let fields = array();
    for fact in entries(context("read")) {
        let path = fact.field("path");
        let target = if fact.field("on") == NONE {
            text("file-1")
        } else {
            fact.field("on")
        };
        let position = labels
            .iter()
            .position(|&v| equal(v, target))
            .unwrap_or_else(|| {
                labels.push(target);
                labels.len() - 1
            });
        let on = text(&position.to_string());
        let raw = fallback(fact.field("value").field("value"), || fact.field("value"));
        let name = string_value(path);
        let value = if raw != NONE && name.ends_with(".fontWeight") {
            single(port("number"), raw)?
        } else if name.ends_with(".font") {
            if truth(raw) { js_string(raw) } else { NONE }
        } else if raw != NONE && name.ends_with(".ttcIndex") {
            js_string(raw)
        } else {
            raw
        };
        append(
            fields,
            object([("path", path), ("on", on), ("value", value)]),
        )
    }
    let weight = if absent(weight) {
        NONE
    } else {
        single(port("number"), weight)?
    };
    write(
        "fontFile",
        object([
            ("fields", fields),
            ("gives", rule("gives")),
            ("weight", weight),
            ("style", flags(wanted("style"))),
        ]),
    )
}
fn fast() -> Outcome {
    let gives = rule("gives");
    if !yes(given("fastScrollEnabled")?) {
        return write(
            "fastScroll",
            object([("gives", gives), ("long", boolean(false))]),
        );
    }
    let items = number(
        around("items", "how many items the list has")?,
        rule("items"),
    )?;
    let shown = number(around("shown", "how many of them it shows")?, rule("shown"))?;
    let long = select(
        text("longList"),
        object([("items", items), ("shown", shown), ("pages", rule("pages"))]),
    )?;
    let always = truth(long) && yes(near("fastScrollAlwaysVisible")?);
    let scrolling =
        truth(long) && !always && yes(around("scrolls", "whether the list is being scrolled")?);
    write(
        "fastScroll",
        object([
            ("gives", gives),
            ("long", long),
            ("always", boolean(always)),
            ("scrolling", boolean(scrolling)),
        ]),
    )
}
fn links() -> Outcome {
    let flags = flags(given("autoLink")?);
    if !truth(select(text("links"), object([("flags", flags)]))?) {
        return Ok(fresh());
    }
    let links = around("links", "the links in the text")?;
    if !is_array(links) {
        return Ok(object([(
            "error",
            add(js_string(rule("links")), text(" is not a list of links")),
        )]));
    }
    let kinds = array();
    for link in entries(links) {
        append(kinds, link.field("kind"))
    }
    write(
        "foundLinks",
        object([("flags", flags), ("kinds", kinds), ("gives", rule("gives"))]),
    )
}
fn cursor() -> Outcome {
    let cursor = given("textCursorDrawable")?;
    if null(cursor) {
        return Ok(fresh());
    }
    let solid = is_array(cursor.field("solid"));
    let input = object([
        ("drawable", cursor.field("drawable")),
        ("solid", boolean(solid)),
    ]);
    if solid {
        put(input, "channels", cursor.field("solid"))
    }
    let width = cursor.field("size").field("width");
    if truth(width) {
        let n = single(port("number"), width.field("value"))?;
        put(input, "width", if finite(n) { n } else { js_string(n) });
        put(input, "unit", width.field("unit"))
    }
    write("cursorBox", input)
}
fn language() -> Outcome {
    if !yes(given("useLocalePreferredLineHeightForMinimum")?) {
        return Ok(fresh());
    }
    let extents = |name: &str, what: &str| -> Outcome {
        let metrics = around(name, what)?;
        Ok(list(&[
            number(
                metrics.field("ascent"),
                text(&format!("the ascent in {what}")),
            )?,
            number(
                metrics.field("descent"),
                text(&format!("the descent in {what}")),
            )?,
        ]))
    };
    let own = "the metrics of the view's font";
    let size = number(
        around("own", own)?.field("size"),
        text("the size of the view's font"),
    )?;
    write(
        "languageLine",
        object([
            ("size", size),
            ("own", extents("own", own)?),
            (
                "locale",
                extents("locale", "the metrics of the font for the user's language")?,
            ),
        ]),
    )
}
pub(super) fn apply(k: &str) -> Outcome {
    let height = |key: &str, what: &str| -> Outcome {
        number(around(key, what)?.field("height"), text("height"))
    };
    Ok(match k {
        "fadingBars" => {
            if no(given("fadeScrollbars")?) {
                return Ok(fresh());
            }
            let scrolling = around("scrolls", "whether the view is being scrolled")?;
            write(
                k,
                object([
                    ("gives", rule("gives")),
                    ("scrolling", scrolling),
                    (
                        "hasBars",
                        boolean(!yes(scrolling) && truth(near("scrollbars")?)),
                    ),
                ]),
            )?
        }
        "fastScroll" => fast()?,
        "fastScrollText" => {
            let list = height("list", "the size of the list")?;
            let h = height("text", "the size of the text of the handle")?;
            let middle = number(around("thumb", "the middle of the handle")?, rule("thumb"))?;
            write(
                k,
                object([
                    ("gives", rule("gives")),
                    ("list", list),
                    ("height", h),
                    ("middle", middle),
                    ("position", js_string(given("fastScrollOverlayPosition")?)),
                ]),
            )?
        }
        "fastScrollTrack" => {
            if !truth(select(
                text("track"),
                object([("place", given("thumbPosition")?)]),
            )?) {
                return Ok(fresh());
            }
            write(
                k,
                object([
                    ("gives", rule("gives")),
                    ("height", height("thumb", "the size of the handle")?),
                ]),
            )?
        }
        "plainRows" => {
            if !no(last().field("value")) {
                return Ok(fresh());
            }
            let line = entries(context("facts"))
                .rfind(|f| equal(f.field("path"), rule("gives")))
                .unwrap_or(NONE);
            writes(
                k,
                object([
                    ("gives", rule("gives")),
                    ("on", rule("on")),
                    ("drawable", line.field("value").field("drawable")),
                ]),
                line,
            )?
        }
        "foundLinks" => links()?,
        "fontFile" => font_file()?,
        "cursorBox" => cursor()?,
        "languageLine" => language()?,
        _ => windows::apply(k)?,
    })
}
