//! The items of a toolbar on glass; `window_bar` has the bar they stand in. AppKit answers where the
//! texts and buttons stand; the pictures give every fill and ink.
use super::bar_styles::*;
use super::*;

/// An item that AppKit draws without glass.
const BORDERLESS: &str = "has:borderless";
const GLASS: &str = "The glass of the items: the content behind the bar that shows through it, and a shadow that keeps its strength around a small item";
const IN_BAR: &str = "variant:toolbar";

/// The glass under an item: its fill, its shadow and the light along its edge.
pub(super) struct Glass {
    pub shadow: F,
    pub fill: String,
    pub light: F,
}
fn glass_of(f: &Facts, name: &str, token: &str) -> Read<Glass> {
    let id = bar(name);
    Ok(Glass {
        // The shadow as the picture has it over and under a wide item, 8 to 44 points from the top.
        shadow: cast_shadow(f, &bar("swiftui-wide"), 8., 44.)?,
        fill: f.color(&format!("{token}Fill"), &id, "iconFill")?,
        light: glass_edge(f, token, &id, "iconFill", "iconRim")?,
    })
}
pub(super) fn glass(f: &Facts) -> Read<Glass> {
    glass_of(f, "texts", "glass")
}
/// The light as a part behind what stands on the glass, where a badge can reach the edge.
fn edge(light: &F, only: F, when: Vec<F>) -> F {
    let style = obj! { position: "absolute", inset: 0, borderRadius: "inherit", _: light };
    obj! { name: "edge", source: "measured", only: only, style: style, when: when }
}
/// A badge at the item's top trailing corner.
fn badge(f: &Facts) -> Read<F> {
    let id = &bar("badges");
    let new = labelled(f, id, "New")?;
    let style = obj! {
        position: "absolute", top: 0, right: 0, height: 12, minWidth: 12, paddingX: 2, borderRadius: 6,
        alignItems: "center", justifyContent: "center", whiteSpace: "nowrap", _: new.font()?,
        background: f.color("barBadge", id, "badge")?, color: f.color_of("barBadgeText", id, "badgeInk")?,
    };
    Ok(obj! { name: "badge", source: "measured", style: style, slot: "badge" })
}

/// The glass of an item in another style of the bar, which leaves less room around a text.
fn item_size(f: &Facts, name: &str) -> Read<F> {
    let Items { icon, words, text } = items_of(f, name)?;
    Ok(obj! {
        height: icon.height, minWidth: icon.width, paddingX: (words.width - text.width) / 2., borderRadius: icon.height / 2.,
    })
}
/// In a settings window the glass is higher than the item, over and under it.
fn settings_glass(f: &Facts) -> Read<F> {
    let words = items_of(f, "preference")?.words;
    let own = place(&f.probe_in(&bar("preference"), "glassBox", "dark")?)?;
    Ok(obj! {
        height: own.height, borderRadius: own.height / 2., marginTop: round(own.y - words.y),
        marginBottom: round(words.y + words.height - own.y - own.height),
    })
}

/// A page of a settings window has its name under its icon, on the same plate.
struct Page {
    root: F,
    glass: F,
    caption: F,
}
fn settings_page(f: &Facts) -> Read<Page> {
    let id = bar("preference-settings");
    let seen = f.probe_in(&id, "plate", "dark-inactive")?;
    let (plate, name) = (place(&seen)?, f.probe(&id, "caption")?);
    let chosen = f.probe(&id, "chosenCaption")?.n("width")?;
    let width = plate.width.ceil();
    let top = icon_of(f, "preference")?.y;
    Ok(Page {
        root: obj! {
            minWidth: width, marginTop: round(plate.y - top), marginBottom: round(top - plate.y - plate.height), marginX: -2,
        },
        glass: obj! {
            height: plate.height, borderRadius: nearest(radius(&seen)?), alignSelf: "stretch", alignItems: "start",
            paddingTop: 8, minWidth: 0, marginTop: 0, marginBottom: 0,
        },
        caption: obj! {
            marginTop: round(name.n("y")? - name.n("top")? - plate.y - plate.height),
            paddingX: ((width - chosen) / 2.).floor() - 1.,
        },
    })
}

/// One item. The variants are what the item stands on: glass of its own, the glass it shares
/// with its neighbors (`joined`), the part of a group (`segment`), the plate of a chosen item
/// (`selectable`), the row of search scopes (`scope`), or nothing (`plain`).
pub(super) fn toolbar_button(f: &Facts) -> Read<F> {
    let own = glass(f)?;
    let prominent = glass_of(f, "prominent", "prominent")?;
    let (texts, scopes) = (&bar("texts"), &bar("swiftui-scopes"));
    let text = labelled(f, texts, "Save")?;
    let seen = f.probe_in(&bar("selected-texts"), "shape", "dark")?;
    let (plate, chosen) = (place(&seen)?, f.probe(scopes, "shape")?);
    let none = &obj! { background: "#00000000", boxShadow: "none" };
    let ink = f.color_of("barInk", texts, "ink")?;
    let [light, dark] = SCHEMES
        .map(|scheme| Ok::<_, String>(f.probe_in(texts, "ink", scheme)?.s("color")?.to_owned()));
    f.add_pair("barView", &[light?, dark?], "measured")?;
    let on_glass = "!variant:joined|segment|plain|scope|selectable";
    let settings = &["variant:selectable", "has:preference", "slot:caption"];
    let page = settings_page(f)?;
    let caption = f.probe(&bar("labels"), "caption")?.n("y")?;
    let caption_ink = f.color_of("barCaption", &bar("labels"), "caption")?;
    let icon_room = |name: &str| Ok(obj! { marginX: rooms_of(f, name)?.icon });
    let of_item = arr![
        rule(["slot:caption"], obj! { marginStart: 4 }),
        rule(
            ["variant:selectable"],
            obj! { marginX: -4, marginTop: plate.y - 8. }
        ),
        rule(
            ["variant:selectable", "!slot:caption"],
            obj! { marginBottom: 44. - plate.y - plate.height }
        ),
        rule(["variant:segment"], obj! { width: "fill" }),
        // The app's own view stands in the middle of the place of an icon.
        rule(
            ["slot:content", on_glass],
            obj! { minWidth: items_of(f, "unified")?.icon.width }
        ),
        Each(per_style(
            &["slot:icon", "!slot:label", on_glass],
            icon_room
        )?),
        rule([BORDERLESS], obj! { marginX: 2, marginTop: 2 }),
        rule(settings.to_vec(), page.root),
    ];
    let of_glass = arr![
        Each(per_style(&[], |name| item_size(f, name))?),
        rule(["has:preference", on_glass], settings_glass(f)?),
        rule(
            ["slot:content", on_glass],
            obj! { minWidth: 0, paddingX: 0 }
        ),
        rule(["inactive"], obj! { boxShadow: "none" }),
        // A bar without a material of its own leaves the full ink to what stands on its glass.
        rule(
            ["has:clear-titlebar", on_glass],
            obj! { color: f.color("clearInk", &bar("clear"), "iconInk")? }
        ),
        rule(
            ["disabled"],
            obj! { color: f.color_of("barInkDisabled", &bar("disabled"), "ink")? }
        ),
        rule(
            ["variant:prominent"],
            obj! { background: &prominent.fill, color: f.color("prominentInk", &bar("prominent"), "iconInk")? },
        ),
        rule(["variant:joined"], none.clone()),
        rule(
            ["variant:plain"],
            obj! { _: none, minWidth: 0, paddingX: 0 }
        ),
        rule(
            ["variant:segment"],
            obj! { _: none, height: 28, minWidth: 31, paddingX: 7.5, borderRadius: 14, alignSelf: "stretch" },
        ),
        rule(["variant:segment", "slot:label"], obj! { paddingX: 10 }),
        rule(
            ["variant:segment", "selected"],
            obj! {
                background: f.color("segmentChosen", &bar("select-one"), "chosenFill")?,
                color: f.color("segmentInk", &bar("select-one"), "chosenInk")?,
            },
        ),
        rule(
            ["variant:selectable"],
            obj! { _: none, height: plate.height, minWidth: plate.width, borderRadius: radius(&seen)? },
        ),
        rule(settings.to_vec(), page.glass),
        rule(
            [BORDERLESS],
            obj! { _: none, height: 32, minWidth: 32, paddingX: 0, color: "$secondaryLabel" }
        ),
        rule(
            ["variant:selectable", "selected"],
            obj! { background: &own.fill }
        ),
        rule(
            ["variant:selectable", "selected", "!inactive"],
            obj! { boxShadow: &own.shadow }
        ),
        rule(
            ["variant:scope"],
            obj! {
                _: none, height: chosen.n("height")?, minWidth: 0, paddingX: 10, borderRadius: radius(&chosen)?,
                fontSize: 11, lineHeight: 14, color: f.color_of("scopeInk", scopes, "otherInk")?,
            },
        ),
        rule(
            ["variant:scope", "selected"],
            obj! { background: f.color("scopeChosen", scopes, "chosenFill")?, color: "$label" },
        ),
    ];
    let icon_disabled = f.color("barIconDisabled", &bar("disabled"), "iconInk")?;
    let on_it = [
        edge(
            &own.light,
            arr![on_glass, "!has:borderless"],
            vec![rule(["variant:prominent"], prominent.light)],
        ),
        edge(
            &own.light,
            arr!["variant:selectable", "selected"],
            Vec::new(),
        ),
        obj! { name: "icon", source: "measured", when: [rule(["disabled"], obj! { color: icon_disabled })], slot: "icon" },
        obj! {
            name: "label", style: obj! { whiteSpace: "nowrap" }, when: [rule(["slot:icon"], obj! { marginStart: 4 })], slot: "label",
        },
        // Words of the app keep their color in an inactive window.
        obj! { name: "content", source: "measured", when: [rule(["inactive"], obj! { color: "$barView" })], slot: "content" },
        badge(f)?,
    ];
    let glass = obj! {
        name: "glass",
        source: "measured",
        style: obj! {
            position: "relative", alignItems: "center", justifyContent: "center", height: 36, minWidth: 36, paddingX: 8,
            borderRadius: 18, background: &own.fill, boxShadow: &own.shadow, color: ink, fontSize: 13, lineHeight: text.frame.height,
        },
        when: of_glass,
        parts: on_it,
    };
    let chosen_ink = f.color_of(
        "settingsChosenInk",
        &bar("preference-settings"),
        "chosenCaption",
    )?;
    let caption = obj! {
        name: "caption",
        source: "measured",
        style: obj! {
            textWidthRounding: "whole", textAlign: "center", whiteSpace: "nowrap", fontSize: 11, lineHeight: 14,
            marginTop: nearest(caption) - 3. - 44., paddingX: 1, color: caption_ink,
        },
        when: [
            rule(settings.to_vec(), page.caption),
            rule(arr![Each(settings.to_vec()), "selected"], obj! { color: chosen_ink }),
        ],
        slot: "caption",
    };
    Ok(obj! {
        source: "toolbar",
        open: [
            obj! { if: [on_glass], what: GLASS },
            obj! { if: ["pressed"], what: "The glass of a pressed item, which lights up under the pointer" },
            obj! { if: ["slot:icon"], what: "AppKit pales a picture with colors of its own in a disabled item and an inactive window; only an icon in the color of the text is drawn so" },
        ],
        root: obj! {
            name: "item",
            source: "measured",
            style: obj! { direction: "column", alignItems: "center" },
            when: of_item,
            parts: [glass, caption],
        },
    })
}

/// Items on one piece of glass: `joined` neighbors, or the parts of a group, of which one can
/// be chosen (`select-one`) or which a line sets apart (`momentary`). `collapsed` shows the
/// chosen part with the arrows of a menu. A group that holds items of the application draws
/// icons on one piece of glass (`items`) and texts on their own (`apart`).
pub(super) fn button_group(f: &Facts) -> Read<F> {
    let own = glass(f)?;
    let line = f.probe(&bar("momentary"), "line")?;
    let arrow = |name: &str, direction: &str| {
        let m = f.probe(&bar("collapsed"), name)?;
        let (own, glyph) = (place(&m)?, format!("group-{direction}"));
        f.draw(&glyph, mark(&m, "chevron", direction)?)?;
        let style = obj! {
            position: "absolute", left: own.x - 428., top: own.y - 8., width: own.width, height: own.height, color: "$barInk",
        };
        Ok::<_, String>(
            obj! { name: name, source: "measured", only: ["variant:collapsed"], glyph: &glyph, style: style },
        )
    };
    let joined = "variant:joined";
    let slots = "!variant:joined|items|apart|collapsed";
    let in_style = |name: &str| {
        let (height, rooms) = (items_of(f, name)?.icon.height, rooms_of(f, name)?);
        Ok(
            obj! { height: height, borderRadius: height / 2., gap: rooms.between, marginX: rooms.group },
        )
    };
    let of_group = arr![
        rule(["inactive"], obj! { boxShadow: "none" }),
        rule([joined], obj! { display: "flex", marginX: 2 }),
        Each(per_style(&[joined], in_style)?),
        rule([joined, "has:preference"], settings_glass(f)?),
        rule(["variant:items"], obj! { display: "flex", gap: 8 }),
        rule(
            ["variant:apart"],
            obj! { display: "flex", gap: 4.5, marginEnd: -1.5, background: "#00000000", boxShadow: "none", surfaceLighting: "none" },
        ),
        // AppKit's own bar places the group in from the end in dark, and past it in light.
        rule(
            ["variant:apart", "scheme:dark"],
            obj! { gap: 5, marginEnd: 1.5 }
        ),
        rule(
            ["variant:collapsed"],
            obj! { paddingStart: 0.5, paddingEnd: 12.5 }
        ),
    ];
    // A part is as wide as the widest one with the room beside it: 4 points at an end of the
    // group, elsewhere a line and a point before the part and a point after it.
    let of_part = arr![
        rule([slots], obj! { paddingStart: 2, paddingEnd: 1 }),
        rule([slots, "first"], obj! { paddingStart: 4 }),
        rule([slots, "last"], obj! { paddingEnd: 4 }),
        rule(
            [joined, "!first", "!more:content=2"],
            obj! { marginStart: -2 }
        ),
        rule(
            [joined, "!first", "more:content=2", "!more:content=3"],
            obj! { marginStart: -0.5 }
        ),
        Each(per_style(&[joined], |_| Ok(obj! { marginStart: 0 }))?),
    ];
    let line = obj! {
        position: "absolute", left: 0, top: 4, width: line.n("width")?, height: line.n("height")?,
        background: f.color("groupLine", &bar("momentary"), "lineFill")?,
    };
    let part = obj! {
        name: "part",
        style: obj! { position: "relative", direction: "column", minWidth: 0 },
        when: of_part,
        repeat: "slot:content",
        parts: [
            obj! { name: "line", source: "measured", only: ["variant:momentary", "!first"], style: line },
            obj! { name: "item", style: obj! { direction: "column" }, slot: "item" },
        ],
    };
    let columns = obj! { kind: "tracks", tracks: [obj! { fr: 1 }] };
    Ok(obj! {
        source: "group",
        plain: ["select-one"],
        hands: STYLE_NUMBERS,
        open: [note(GLASS), when_drawn(["variant:collapsed"], "The arrows")],
        root: obj! {
            name: "group",
            source: "measured",
            style: obj! {
                position: "relative", display: "grid", gridAutoFlow: "column", gridAutoColumns: columns, alignItems: "center",
                height: 36, borderRadius: 18, background: own.fill, _: own.light, boxShadow: own.shadow,
            },
            when: of_group,
            parts: [part, arrow("upArrow", "up")?, arrow("downArrow", "down")?],
        },
    })
}

/// The search field of a toolbar, as the variant `toolbar` of the search field.
pub(super) fn with_toolbar_search(mut look: F, f: &Facts) -> Read<F> {
    let own = glass(f)?;
    let typed = &bar("search-text");
    let magnifier = f.probe(&bar("search"), "magnifier")?;
    let (clear, x) = (place(&f.probe(typed, "clear")?)?, f.probe(typed, "cross")?);
    let (field, end) = (256., 472.);
    f.draw(
        "magnifier-toolbar",
        builders::panels::mark_shape(&magnifier, "magnifier", "", 0.5)?,
    )?;
    f.draw("clear-toolbar", mark(&x, "cross", "")?)?;
    let (magnifier, x) = (place(&magnifier)?, place(&x)?);
    let seen = f.probe(&bar("swiftui-tokens"), "shape")?;
    let token = place(&seen)?;
    let ink = f.color_of("barMark", &bar("search"), "magnifier")?;
    let at = |own: Rect, left: f64, top: f64| {
        obj! { position: "absolute", left: round(left), top: round(top), width: own.width, height: own.height }
    };
    extend(
        &mut look,
        "open",
        [
            obj! { if: [IN_BAR], what: GLASS },
            when_drawn([IN_BAR], "The clear button"),
        ],
    );
    let mut root = look.at("root").clone();
    extend(
        &mut root,
        "when",
        [
            rule(
                [IN_BAR],
                obj! {
                    width: 325, shrink: 1, minWidth: 0, height: 36, paddingStart: 32.5, paddingEnd: 30, borderRadius: 18,
                    boxShadow: own.shadow, background: &own.fill, _: own.light, color: "$label",
                },
            ),
            rule([IN_BAR, "has:principal"], obj! { width: "fill" }),
            rule([IN_BAR, "inactive"], obj! { boxShadow: "none" }),
            rule(
                [IN_BAR, "has:pale-text"],
                obj! { color: f.color_of("searchItemText", typed, "ink")? },
            ),
        ],
    );
    let (mut marks, mut others) = (Vec::new(), Vec::new());
    for part in root.at("parts").items() {
        let mut part = part.clone();
        if part.has("glyph") {
            extend(&mut part, "only", [format!("!{IN_BAR}")]);
            marks.push(part);
            continue;
        }
        // AppKit writes the placeholder there in the medium weight.
        if part.string("name") == Some("placeholder") {
            extend(
                &mut part,
                "when",
                [rule([IN_BAR], obj! { fontWeight: 500 })],
            );
        }
        others.push(part);
    }
    let token = obj! {
        position: "relative", top: token.y - 8. - (36. - token.height) / 2., height: token.height, paddingStart: 5, paddingEnd: 4,
        textWidthRounding: "whole", marginX: 3, borderRadius: radius(&seen)?, alignItems: "center", lineHeight: token.height,
        whiteSpace: "nowrap", background: f.color("searchToken", &bar("swiftui-tokens"), "tokenFill")?,
    };
    let cross = obj! { _: at(x, x.x - clear.x, x.y - clear.y), color: own.fill };
    let parts = arr![
        Each(marks),
        obj! {
            name: "magnifier", source: "measured", only: [IN_BAR], glyph: "magnifier-toolbar",
            style: obj! { _: at(magnifier, magnifier.x - field, magnifier.y - 8.), color: &ink },
        },
        obj! { name: "token", source: "measured", style: token, repeat: "slot:tokens", slot: "item" },
        Each(others),
        obj! {
            name: "clear",
            source: "measured",
            only: [IN_BAR, "slot:text"],
            style: obj! {
                _: at(clear, 0., clear.y - 8.), left: "auto", right: end - clear.x - clear.width, borderRadius: clear.width / 2.,
                background: &ink,
            },
            parts: [obj! { name: "cross", source: "measured", glyph: "clear-toolbar", style: cross }],
        },
    ];
    root.put("parts", parts);
    look.put("root", root);
    Ok(look)
}
