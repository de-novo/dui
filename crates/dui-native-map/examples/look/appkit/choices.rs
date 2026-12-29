//! Checkboxes, radio buttons and switches.
use super::*;

/// A checkbox or radio button: a box or circle with a mark in it, then its title.
fn choice(f: &Facts, kind: &str, token: &str, open: F, marks: Vec<F>) -> Read<F> {
    let checkbox = kind == "checkbox";
    let own = sized(|size| {
        let id = &id(kind, size, &[]);
        let image = image(f, id)?;
        let corner = number(f, id, "corner", "light")?;
        Ok(obj! { square: image.width, borderRadius: corner, marginTop: image.y })
    })?;
    let row = sized(|size| {
        let id = &id(kind, size, &[]);
        let gap = title(f, id)?.x - image(f, id)?.width;
        Ok(obj! { height: f.frame(id)?.height, gap: gap, fontSize: font_size(f, id)? })
    })?;
    // A larger control is higher than its title, which stands in the middle.
    let title = sized(|size| Ok(obj! { marginTop: title(f, &id(kind, size, &[]))?.y }))?;
    let fill = |name: &str, states: &[&str]| {
        let color = f.color(
            &format!("{token}{name}"),
            &id(kind, "regular", states),
            "fill",
        )?;
        Ok::<_, String>(obj! { background: color })
    };
    // Only a checkbox has a mixed state.
    let mixed = f.has(&id(kind, "regular", &["mixed"]));
    let mixed = mixed
        .then(|| fill("On", &["mixed"]).map(|style| rule(["mixed"], style)))
        .transpose()?;
    let hosted = if checkbox {
        builders::appkit::build(f, "checkbox-room")?
    } else {
        obj! { row: arr![], box: arr![] }
    };
    let row_when = arr![
        Each(row.entries.clone()),
        Each(hosted.at("row")),
        rule(["disabled"], obj! { color: "$disabledControlText" }),
    ];
    let box_when = arr![
        Each(own.entries.clone()),
        Each(hosted.at("box")),
        rule(["checked"], fill("On", &["checked"])?),
        mixed,
        rule(["pressed"], fill("Pressed", &["pressed"])?),
        rule(["disabled"], fill("Disabled", &["disabled"])?),
        rule(
            ["checked", "disabled"],
            fill("OnDisabled", &["checked", "disabled"])?
        ),
    ];
    let mark_box = obj! {
        name: "box",
        source: "measured",
        style: obj! {
            position: "relative", alignItems: "center", justifyContent: "center", _: fill("Fill", &[])?, _: own.regular,
        },
        when: box_when,
        parts: marks,
    };
    let title = obj! {
        name: "title",
        style: title.regular,
        when: title.entries,
        parts: [words("content", "content"), words("label", "label")],
    };
    Ok(obj! {
        source: if checkbox { "checkbox" } else { "radio" },
        plain: plain(own.entries.iter().chain(&row.entries)),
        open: open,
        root: obj! {
            name: "root",
            style: obj! { alignItems: "start", color: "$controlText", _: row.regular },
            when: row_when,
            parts: [mark_box, title],
        },
    })
}

pub(super) fn checkbox(f: &Facts) -> Read<F> {
    let checked = |size: &str| id("checkbox", size, &["checked"]);
    let dash = sized(|size| {
        let m = f.probe(&id("checkbox", size, &["mixed"]), "mark")?;
        let (width, height) = (m.n("width")?, m.n("height")?);
        Ok(obj! { width: width, height: height, borderRadius: height / 2. })
    })?;
    let part = Part {
        name: "check",
        id: &checked,
        probe: "check",
        at_end: false,
        style: obj! { color: f.color_of("checkTick", "checkbox-regular-checked", "check")? },
        when: vec![rule(
            ["disabled"],
            obj! { color: f.color_of("checkTickDisabled", "checkbox-regular-checked-disabled", "check")? },
        )],
    };
    let ticks = marked(
        f,
        Mark {
            part,
            draw: &|m, _| mark(m, "check", ""),
            origin: Some(&|size| image(f, &checked(size))),
            conditions: &["checked", "!mixed"],
        },
    )?;
    let dash = obj! {
        name: "dash",
        source: "measured",
        only: ["mixed"],
        style: obj! { _: dash.regular, background: f.color_of("checkMark", "checkbox-regular-mixed", "mark")? },
        when: dash.entries,
    };
    let open = arr![when_drawn(["checked"], "The check")];
    choice(f, "checkbox", "check", open, [ticks, vec![dash]].concat())
}

pub(super) fn radio(f: &Facts) -> Read<F> {
    let checked = "radio-button-regular-checked";
    let width = f.probe(checked, "mark")?.n("width")?;
    let disabled = f.color_of(
        "radioMarkDisabled",
        "radio-button-regular-checked-disabled",
        "mark",
    )?;
    let dot = obj! {
        name: "dot",
        source: "measured",
        only: ["checked"],
        style: obj! {
            square: width, borderRadius: round(width / 2.), background: f.color_of("radioMark", checked, "mark")?,
        },
        when: [rule(["disabled"], obj! { background: disabled })],
    };
    choice(f, "radio-button", "radio", arr![], vec![dot])
}

/// The white that a knob has in the dark, as see-through as its color over the track says.
fn white_over(f: &Facts, id: &str) -> Read<String> {
    let knob = f.seen(id, "knob", "dark")?.s("color")?;
    let track = f.seen(id, "trackStart", "dark")?.text();
    let track = track.ok_or_else(|| format!("{id} has no trackStart in dark"))?;
    let (shown, under) = (hex_at(knob, 1), hex_at(track, 1));
    let share = nearest(255. * (shown - under) / (255. - under));
    if !(0. ..=255.).contains(&share) {
        return Err(format!("{knob} is no white over {track}"));
    }
    Ok(format!("#ffffff{:02x}", share as u8))
}

/// The track is a capsule: its top edge leaves the corner where a circle of half its
/// height does, which the host's `edgeStart` probe records.
fn track(f: &Facts) -> Read<(Vec<String>, F)> {
    let id = |size: &str, states: &[&str]| id("switch", size, states);
    let track = sized(|size| {
        let frame = f.frame(&id(size, &[]))?;
        Ok(obj! { width: frame.width, height: frame.height, borderRadius: frame.height / 2. })
    })?;
    let left = "checkedLeft";
    let knob = sized(|size| {
        let one = &id(size, &[]);
        let found = place(&f.probe(one, "knob")?)?;
        Ok(obj! {
            top: found.y, left: found.x, width: found.width, height: found.height, borderRadius: round(found.height / 2.),
            [left]: round(f.frame(one)?.width - found.x - found.width),
        })
    })?;
    // In the dark the knob is a white through which the track shows, on or off, dimmed or tinted.
    let white = white_over(f, &id("regular", &["checked"]))?;
    f.add_pair("switchKnob", &["#ffffff".to_owned(), white], "measured")?;
    // In the dark AppKit draws the knob in one layer with its shadow, which then no layer names. That
    // layer is as much larger than the knob as the light shadow reaches, and the picture darkens by
    // the same tenth.
    let regular = &id("regular", &[]);
    let [cast, _] = shadows_of(f, regular)?;
    let shadow = layer_shadows("switchShadow", f, regular, &[cast.clone(), cast])?;
    let fill = |token: &str, name: &str, states: &[&str]| {
        let color = f.color(token, &id("regular", states), name)?;
        Ok::<_, String>(obj! { background: color })
    };
    let still = |entry: &F| rule(entry.at("if"), without(entry.at("style"), &[left]));
    let moved = |entry: &F| {
        let own = entry.at("style").field(left).or(knob.regular.field(left));
        rule(arr![Each(entry.at("if")), "checked"], obj! { left: own })
    };
    let when = arr![
        Each(knob.entries.iter().map(still).collect::<Vec<_>>()),
        rule(["checked"], obj! { left: knob.regular.at(left) }),
        Each(knob.entries.iter().map(moved).collect::<Vec<_>>()),
    ];
    let part = obj! {
        name: "knob",
        source: "measured",
        style: obj! {
            position: "absolute", background: "$switchKnob", boxShadow: shadow, _: without(&knob.regular, &[left]),
        },
        when: when,
    };
    let when = arr![
        Each(track.entries.clone()),
        rule(["checked"], fill("switchOn", "trackStart", &["checked"])?),
        rule(
            ["disabled"],
            fill("switchOffDisabled", "trackEnd", &["disabled"])?
        ),
        rule(
            ["checked", "disabled"],
            fill("switchOnDisabled", "trackStart", &["checked", "disabled"])?,
        ),
    ];
    let part = obj! {
        name: "track",
        source: "measured",
        style: obj! { position: "relative", _: fill("switchOff", "trackEnd", &[])?, _: track.regular },
        when: when,
        parts: [part],
    };
    Ok((plain(track.entries.iter().chain(&knob.entries)), part))
}

/// A switch, and before it the words that SwiftUI gives it: they keep their color when it is disabled.
pub(super) fn toggle(f: &Facts) -> Read<F> {
    let (sizes, mut part) = track(f)?;
    let in_card = builders::appkit::build(f, "card-switch")?;
    extend(&mut part, "when", [in_card.at("track")]);
    // The words and the gap after them are as large before a switch of any size.
    let gap = builders::appkit::build(f, "switch-gap")?;
    Ok(obj! {
        source: "switch",
        plain: sizes,
        root: obj! {
            name: "root",
            style: obj! { alignItems: "center", color: "$controlText" },
            when: [rule(["slot:label|content"], obj! { gap: gap }), in_card.at("row").clone()],
            parts: [words("content", "content"), words("label", "label"), part],
        },
    })
}
