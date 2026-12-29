//! Text fields and labels.
use super::*;

/// The radius of a circle whose edge, half a point inside its top, lies `inset` points
/// from where the circle's box begins: r − √(r − ¼) = inset.
fn radius_at(inset: f64) -> f64 {
    let mut radius = inset;
    for _ in 0..50 {
        radius = inset + (radius - 0.25).max(0.).sqrt();
    }
    round(radius)
}

/// The text that the picture shows, with its place.
fn text_of<'a>(f: &'a Facts, id: &str) -> Read<Option<&'a F>> {
    let found = f.of(id)?.at("scenes").at("light").field("text");
    Ok(found.filter(|text| text.is_object()))
}
/// Where the words start: AppKit's text container keeps a padding inside the title rect, which no
/// API of the cell answers.
fn text_start(f: &Facts, id: &str) -> Read<Option<f64>> {
    let text = text_of(f, id)?;
    text.map(|text| Ok(round(text.n("x")?))).transpose()
}

/// The token of the system color a field draws its string in, as the field answers it.
fn text_color(f: &Facts, id: &str) -> Read<&'static str> {
    let name = text_of(f, id)?.and_then(|text| text.string("color"));
    match name.unwrap_or_default() {
        "" | "textColor" => Ok("$text"),
        "controlTextColor" => Ok("$controlText"),
        "labelColor" => Ok("$label"),
        "placeholderTextColor" => Ok("$placeholderText"),
        name => Err(format!(
            "{id} draws its text in {name}, which the table does not name"
        )),
    }
}

/// A field without the usual bezel: with a line inside its frame, or with nothing around its words.
/// The line of text, a whole number of points high, stands where its base line was measured.
fn plainer(f: &Facts, kind: &str, name: &str, style: F) -> Read<Vec<F>> {
    let variant: &str = &format!("variant:{name}");
    let own = sized(|size| {
        let id = &format!("{kind}.{name}-{size}");
        let (font, title, frame) = (cell(f, id)?.at("font"), title(f, id)?, f.frame(id)?);
        let ascender = font.n("ascender")?;
        let line = nearest(ascender) + nearest(-font.n("descender")?);
        let missing = || format!("{id} shows no text");
        let baseline = text_of(f, id)?.ok_or_else(missing)?.n("baseline")?;
        let over = nearest(baseline - ascender);
        let below = frame.height - over - line;
        Ok(obj! {
            height: frame.height, paddingStart: text_start(f, id)?, paddingEnd: frame.width - title.x - title.width,
            paddingTop: (over - below).max(0.), paddingBottom: (below - over).max(0.),
        })
    })?;
    let mut rules = vec![rule(
        [variant],
        obj! { borderRadius: 0, _: style, _: &own.regular },
    )];
    rules.extend(own.under(&[variant]));
    Ok(rules)
}
fn bare() -> F {
    obj! { background: "#00000000", boxShadow: "none" }
}

/// A bezeled field. Its 1-point border lies outside the frame, as a spread shadow does.
fn field(f: &Facts, kind: &str, token: &str) -> Read<F> {
    let own = sized(|size| {
        let id = &id(kind, size, &[]);
        let end = title(f, id)?.x;
        let start = text_start(f, id)?.unwrap_or(end);
        Ok(obj! {
            height: f.frame(id)?.height, paddingStart: start, paddingEnd: end, fontSize: font_size(f, id)?,
        })
    })?;
    let regular = &id(kind, "regular", &[]);
    // The border starts one point outside the frame; the field's own corner is one less.
    let corner = radius_at(number(f, regular, "edgeStart", "light")? + 1.) - 1.;
    let border = f.color(token, regular, "border")?;
    let disabled = f.has(&id(kind, "regular", &["disabled"]));
    let disabled = disabled.then(|| rule(["disabled"], obj! { color: "$disabledControlText" }));
    // A placeholder shows where there is no text.
    let placeholder = obj! {
        name: "placeholder",
        style: obj! { whiteSpace: "nowrap", color: "$placeholderText" },
        when: [rule(["slot:text"], obj! { display: "none" })],
        slot: "placeholder",
    };
    Ok(obj! {
        source: "field",
        // The rounded bezel is the one a field has without a word for it, and a field that shows its
        // placeholder is the same field.
        plain: arr![Each(plain(&own.entries)), "rounded", "placeholder"],
        open: [obj! { if: ["focused"], what: "The focus ring and the text cursor" }],
        root: obj! {
            name: "field",
            source: "measured",
            style: obj! {
                alignItems: "center", width: "fill", color: text_color(f, regular)?, background: "$textBackground",
                borderRadius: corner, boxShadow: format!("0px 0px 0px 1px {border}"), _: own.regular,
            },
            when: arr![Each(own.entries), disabled],
            parts: [selectable(words("text", "text")), placeholder, words("content", "content")],
        },
    })
}
pub(super) fn token_field(f: &Facts) -> Read<F> {
    field(f, "text-field", "fieldBorder")
}
/// Changes the root of a look.
fn with_root(mut look: F, change: impl FnOnce(&mut F) -> Read<()>) -> Read<F> {
    let mut root = look.at("root").clone();
    change(&mut root)?;
    look.put("root", root);
    Ok(look)
}

/// A text or password field. In dark, AppKit draws its outline brighter at the corners than
/// along the sides, most at the extra-large size; the model has no outline whose color changes
/// along it.
fn text_field_of(f: &Facts, kind: &str) -> Read<F> {
    let mut look = field(f, kind, "fieldBorder")?;
    extend(
        &mut look,
        "open",
        [
            obj! { if: ["variant:borderless"], what: "Whether the field fills its ground, which the control does not state" },
            obj! {
                if: ["scheme:dark", "!variant:borderless|bordered"],
                what: "The outline brightens at the corners; an outline whose color changes along its length is not modeled",
            },
        ],
    );
    Ok(look)
}
pub(super) fn text_field(f: &Facts) -> Read<F> {
    let kind = "text-field";
    let line = f.color("fieldLine", "text-field.bordered-regular", "line")?;
    let line = obj! { boxShadow: format!("inset 0px 0px 0px 1px {line}") };
    with_root(text_field_of(f, kind)?, |root| {
        extend(root, "when", plainer(f, kind, "borderless", bare())?);
        extend(root, "when", plainer(f, kind, "bordered", line)?);
        Ok(())
    })
}

/// A password field. AppKit draws bullets of its own for its text; the bullet of the system font
/// has the same shape, so the text is written in the size whose bullet is as large, at the
/// distance and height the host measured.
pub(super) fn password_field(f: &Facts) -> Read<F> {
    let kind = "password-field";
    let own = sized(|size| {
        let id = &id(kind, size, &[]);
        let marks = place(f.probe(id, "bullets")?.at("reach"))?;
        let bullet = f.probe(id, "fontBullet")?;
        let typed = f.of(id)?.at("texts").s("string")?;
        let count = typed.encode_utf16().count() as f64;
        let height = f.frame(id)?.height;
        let middle = bullet.n("centre")? - bullet.n("middle")?;
        Ok(obj! {
            fontSize: bullet.n("fontSize")?,
            letterSpacing: round((marks.width - bullet.n("width")?) / (count - 1.) - bullet.n("advance")?),
            marginStart: round(marks.x - title(f, id)?.x - bullet.n("left")?),
            top: round(marks.y + marks.height / 2. - height / 2. - middle),
        })
    })?;
    let regular = &id(kind, "regular", &[]);
    let (ink, height) = (
        f.color_of("bullets", regular, "bullets")?,
        f.frame(regular)?.height,
    );
    with_root(text_field_of(f, kind)?, |root| {
        root.put("style", obj! { _: root.at("style"), color: ink });
        let write = |part: &F| {
            if part.string("name") != Some("text") {
                return part.clone();
            }
            let style = obj! {
                _: part.at("style"), position: "relative", textMask: "disc", lineHeight: height, _: &own.regular,
            };
            let when = arr![Each(part.at("when")), Each(own.entries.clone())];
            obj! { _: part, source: "measured", style: style, when: when }
        };
        let parts: Vec<_> = root.at("parts").items().iter().map(write).collect();
        root.put("parts", F::List(parts));
        Ok(())
    })
}

/// A label: text with AppKit's two-point inset on each side.
pub(super) fn label(f: &Facts) -> Read<F> {
    let own = sized(|size| {
        let id = &id("text-label", size, &[]);
        let insets = f.of(id)?.at("geometry").at("alignmentRectInsets");
        Ok(obj! { paddingX: insets.n("left")?, fontSize: font_size(f, id)? })
    })?;
    // In a row of a table a label has the ink of the row, and that of a cell view its font too.
    let in_row = |size: &str| {
        let font = f
            .parts(&format!("table-{size}-rows"))?
            .at("font")
            .n("pointSize")?;
        Ok::<_, String>(rule(
            [format!("has:in-{size}-row")],
            obj! { fontSize: font },
        ))
    };
    let when = arr![
        rule(["!has:in-row"], obj! { color: "$label" }),
        rule(
            ["!has:in-group"],
            obj! { fontSize: own.regular.at("fontSize") }
        ),
        Each(own.entries.clone()),
        in_row("small")?,
        in_row("large")?,
    ];
    Ok(obj! {
        source: "field",
        plain: plain(&own.entries),
        root: obj! {
            name: "text",
            style: without(&own.regular, &["fontSize"]),
            when: when,
            parts: [words("text", "text"), words("content", "content")],
        },
    })
}

/// A search field: a capsule field whose text starts after the magnifier, where AppKit's
/// `searchTextRect` says, plus the padding the text container keeps.
pub(super) fn search(f: &Facts) -> Read<F> {
    let kind = "search-field";
    let start = sized(|size| {
        let id = &id(kind, size, &[]);
        let from = match text_start(f, id)? {
            Some(x) => x,
            None => f.parts(id)?.at("searchTextRect").n("x")?,
        };
        Ok(obj! { paddingStart: from, borderRadius: f.frame(id)?.height / 2. })
    })?;
    let mut look = field(f, kind, "searchBorder")?;
    look.put("source", text("search"));
    let sizes = look.at("root").at("when").items().iter().filter(|entry| {
        let first = entry.at("if").items().first().and_then(F::text);
        first.is_some_and(|condition| condition.starts_with("size:"))
    });
    let sizes = plain(start.entries.iter().chain(sizes));
    look.put("plain", arr![Each(sizes)]);
    extend(
        &mut look,
        "open",
        [
            drawn("The magnifier"),
            when_drawn(["slot:text"], "The clear button"),
        ],
    );
    let ink = |token: &str, states: &[&str]| {
        Ok::<_, String>(
            obj! { color: f.color_of(token, &id(kind, "regular", states), "magnifier")? },
        )
    };
    let part = Part {
        name: "magnifier",
        id: &|size| id(kind, size, &[]),
        probe: "magnifier",
        at_end: false,
        style: ink("magnifier", &[])?,
        when: vec![rule(["disabled"], ink("magnifierDisabled", &["disabled"])?)],
    };
    let draw = |m: &F, _: &str| mark(m, "magnifier", "");
    let magnifiers = marked(
        f,
        Mark {
            part,
            draw: &draw,
            origin: None,
            conditions: &[],
        },
    )?;
    let clear = clear_button(f)?;
    with_root(look, |root| {
        root.put(
            "style",
            obj! { _: root.at("style"), position: "relative", _: start.regular },
        );
        root.put(
            "parts",
            arr![Each(magnifiers), Each(root.at("parts")), clear],
        );
        extend(root, "when", start.entries);
        Ok(())
    })
}

/// The button that empties a search field once something is typed: a disc at its end, in the color of
/// the magnifier, and a cross that shows the field through it.
fn clear_button(f: &Facts) -> Read<F> {
    let one = |size: &str, states: &[&str]| id("search-field-text", size, states);
    let clear = |size: &str| place(&f.probe(&one(size, &[]), "clear")?);
    let disc = sized(|size| {
        let own = clear(size)?;
        let end = f.frame(&one(size, &[]))?.width - own.x - own.width;
        Ok(
            obj! { right: round(end), top: own.y, width: own.width, height: own.height, borderRadius: own.width / 2. },
        )
    })?;
    let paler = f.color_of("magnifierDisabled", &one("regular", &["disabled"]), "clear")?;
    let part = Part {
        name: "clear-cross",
        id: &|size| one(size, &[]),
        probe: "cross",
        at_end: false,
        style: obj! { color: "$textBackground" },
        when: vec![rule(
            ["variant:sidebar"],
            obj! { color: "$sidebarSearchFill" },
        )],
    };
    let draw = |m: &F, _: &str| mark(m, "cross", "");
    let crosses = marked(
        f,
        Mark {
            part,
            draw: &draw,
            origin: Some(&clear),
            conditions: &[],
        },
    )?;
    let color = f.color_of("magnifier", &one("regular", &[]), "clear")?;
    Ok(obj! {
        name: "clear",
        source: "measured",
        only: ["slot:text", "!variant:toolbar"],
        style: obj! { position: "absolute", background: color, _: disc.regular },
        when: arr![
            Each(disc.entries),
            rule(["disabled"], obj! { background: paler }),
            rule(["variant:sidebar"], obj! { background: "$sidebarSearchMark" }),
        ],
        parts: crosses,
    })
}

/// The search field on the glass of a sidebar, a darker shape without a line around it.
pub(super) fn in_sidebar(look: F, f: &Facts) -> Read<F> {
    let page = "split-view-search";
    let sidebar = "variant:sidebar";
    let fill = f.color("sidebarSearchFill", page, "searchFill")?;
    let magnifier = f.color_of("sidebarSearchMark", page, "searchMark")?;
    let placeholder = f.color_of("sidebarSearchHint", page, "searchWords")?;
    with_root(look, |root| {
        extend(
            root,
            "when",
            [rule(
                [sidebar],
                obj! { background: fill, boxShadow: "none" },
            )],
        );
        let dress = |part: &F| {
            let mut part = part.clone();
            let color = match part.string("name") {
                Some("magnifier") => Some(&magnifier),
                Some("placeholder") => Some(&placeholder),
                _ => None,
            };
            if let Some(color) = color {
                extend(&mut part, "when", [rule([sidebar], obj! { color: color })]);
            }
            part
        };
        let parts: Vec<_> = root.at("parts").items().iter().map(dress).collect();
        root.put("parts", F::List(parts));
        Ok(())
    })
}

/// A combo box: a field with its arrow button at the end, a filled rounded box with a
/// chevron down, where the host measured them in each size.
pub(super) fn combo(f: &Facts) -> Read<F> {
    let kind = "autocomplete-field";
    let mut look = field(f, kind, "fieldBorder")?;
    let color = |token: &str, states: &[&str], name: &str| {
        f.color_of(token, &id(kind, "regular", states), name)
    };
    look.put("source", text("combo"));
    // In dark at the two small sizes AppKit draws bright bands above and below the box,
    // outside the bezel the host measures; no probe gives their geometry.
    let bands = |size: &str| {
        obj! {
            if: arr![format!("size:{size}"), "scheme:dark"],
            what: "The bright bands AppKit draws above and below the box; the host measures no geometry for them",
        }
    };
    extend(
        &mut look,
        "open",
        [drawn("The arrow"), bands("mini"), bands("small")],
    );
    let borderless = "autocomplete-field.borderless";
    let ways = [("upArrow", "up"), ("downArrow", "down")];
    let plain_arrows = menus::arrows(
        f,
        borderless,
        &ways,
        "comboPlainArrow",
        &["variant:borderless"],
    )?;
    let own = |size: &str| id(kind, size, &[]);
    let part = |probe: &'static str, key: &str, token: &str| {
        let disabled = color(&format!("{token}Disabled"), &["disabled"], probe)?;
        Ok::<_, String>(Part {
            name: probe,
            id: &own,
            probe,
            at_end: true,
            style: obj! { [key]: color(token, &[], probe)? },
            when: vec![rule(["disabled"], obj! { [key]: disabled })],
        })
    };
    let buttons = boxes(f, part("button", "background", "comboButton")?)?;
    let part = part("arrow", "color", "comboArrow")?;
    let draw = |m: &F, _: &str| mark(m, "chevron", "down");
    let arrows = marked(
        f,
        Mark {
            part,
            draw: &draw,
            origin: None,
            conditions: &[],
        },
    )?;
    let bezeled = |part: &F| {
        let mut part = part.clone();
        let only = arr!["!variant:borderless", Each(part.at("only"))];
        part.put("only", only);
        part
    };
    let bezeled: Vec<_> = buttons.iter().chain(&arrows).map(bezeled).collect();
    with_root(look, |root| {
        root.put("style", obj! { _: root.at("style"), position: "relative" });
        extend(root, "when", plainer(f, kind, "borderless", bare())?);
        extend(root, "parts", plain_arrows);
        extend(root, "parts", bezeled);
        Ok(())
    })
}
