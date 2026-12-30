//! List scrolling, cursor bounds and file-backed font selection.
use super::*;
fn font_file(c: Context) -> Outcome {
    let wanted = |k: &str| {
        entries(c.field("facts"))
            .find(|f| equal(f.field("path"), c.rule(k)) && !f.yes("on"))
            .unwrap_or(NONE)
            .field("value")
    };
    let weight = wanted("weight");
    let mut labels = Vec::new();
    let fields = array();
    for fact in entries(c.field("read")) {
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
            numeric(as_number(raw))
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
        numeric(as_number(weight))
    };
    write(
        c,
        "fontFile",
        object([
            ("fields", fields),
            ("gives", c.rule("gives")),
            ("weight", weight),
            ("style", flags(wanted("style"))),
        ]),
    )
}
fn fast(c: Context) -> Outcome {
    let gives = c.rule("gives");
    if !yes(c.given("fastScrollEnabled")?) {
        return write(
            c,
            "fastScroll",
            object([("gives", gives), ("long", boolean(false))]),
        );
    }
    let items = number(
        c.around("items", "how many items the list has")?,
        c.rule("items"),
    )?;
    let shown = number(
        c.around("shown", "how many of them it shows")?,
        c.rule("shown"),
    )?;
    let long = select(
        text("longList"),
        object([
            ("items", items),
            ("shown", shown),
            ("pages", c.rule("pages")),
        ]),
    )?;
    let always = truth(long) && yes(c.near("fastScrollAlwaysVisible")?);
    let scrolling =
        truth(long) && !always && yes(c.around("scrolls", "whether the list is being scrolled")?);
    write(
        c,
        "fastScroll",
        object([
            ("gives", gives),
            ("long", long),
            ("always", boolean(always)),
            ("scrolling", boolean(scrolling)),
        ]),
    )
}
fn links(c: Context) -> Outcome {
    let flags = flags(c.given("autoLink")?);
    if !truth(select(text("links"), object([("flags", flags)]))?) {
        return Ok(fresh());
    }
    let links = c.around("links", "the links in the text")?;
    if !is_array(links) {
        return Ok(object([(
            "error",
            add(js_string(c.rule("links")), text(" is not a list of links")),
        )]));
    }
    let kinds = array();
    for link in entries(links) {
        append(kinds, link.field("kind"))
    }
    write(
        c,
        "foundLinks",
        object([
            ("flags", flags),
            ("kinds", kinds),
            ("gives", c.rule("gives")),
        ]),
    )
}
fn cursor(c: Context) -> Outcome {
    let cursor = c.given("textCursorDrawable")?;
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
        let n = numeric(as_number(width.field("value")));
        put(input, "width", if finite(n) { n } else { js_string(n) });
        put(input, "unit", width.field("unit"))
    }
    write(c, "cursorBox", input)
}
fn language(c: Context) -> Outcome {
    if !yes(c.given("useLocalePreferredLineHeightForMinimum")?) {
        return Ok(fresh());
    }
    let extents = |name: &str, what: &str| -> Outcome {
        let metrics = c.around(name, what)?;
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
        c.around("own", own)?.field("size"),
        text("the size of the view's font"),
    )?;
    write(
        c,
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
pub(super) fn apply(c: Context, k: &str) -> Outcome {
    let height = |key: &str, what: &str| -> Outcome {
        number(c.around(key, what)?.field("height"), text("height"))
    };
    Ok(match k {
        "fadingBars" => {
            if no(c.given("fadeScrollbars")?) {
                return Ok(fresh());
            }
            let scrolling = c.around("scrolls", "whether the view is being scrolled")?;
            write(
                c,
                k,
                object([
                    ("gives", c.rule("gives")),
                    ("scrolling", scrolling),
                    (
                        "hasBars",
                        boolean(!yes(scrolling) && truth(c.near("scrollbars")?)),
                    ),
                ]),
            )?
        }
        "fastScroll" => fast(c)?,
        "fastScrollText" => {
            let list = height("list", "the size of the list")?;
            let h = height("text", "the size of the text of the handle")?;
            let middle = number(
                c.around("thumb", "the middle of the handle")?,
                c.rule("thumb"),
            )?;
            write(
                c,
                k,
                object([
                    ("gives", c.rule("gives")),
                    ("list", list),
                    ("height", h),
                    ("middle", middle),
                    ("position", js_string(c.given("fastScrollOverlayPosition")?)),
                ]),
            )?
        }
        "fastScrollTrack" => {
            if !truth(select(
                text("track"),
                object([("place", c.given("thumbPosition")?)]),
            )?) {
                return Ok(fresh());
            }
            write(
                c,
                k,
                object([
                    ("gives", c.rule("gives")),
                    ("height", height("thumb", "the size of the handle")?),
                ]),
            )?
        }
        "plainRows" => {
            if !no(c.last().field("value")) {
                return Ok(fresh());
            }
            let line = entries(c.field("facts"))
                .rfind(|f| equal(f.field("path"), c.rule("gives")))
                .unwrap_or(NONE);
            writes(
                c,
                k,
                object([
                    ("gives", c.rule("gives")),
                    ("on", c.rule("on")),
                    ("drawable", line.field("value").field("drawable")),
                ]),
                line,
            )?
        }
        "foundLinks" => links(c)?,
        "fontFile" => font_file(c)?,
        "cursorBox" => cursor(c)?,
        "languageLine" => language(c)?,
        _ => windows::apply(c, k)?,
    })
}
