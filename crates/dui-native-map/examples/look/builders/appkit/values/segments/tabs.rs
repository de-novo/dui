use super::*;
const WINDOW: &str = "variant:window";
const TAB: &str = "tab-bar.window";
const LAST: &str = "tab-bar.window-last";

fn window(f: &impl Measurements) -> Read<(F, F)> {
    let h = value(&geometry(f, TAB)?, "height")?;
    let side = sample(f, LAST, "shape")?.at("x").clone();
    let inset = value(&sample(f, TAB, "pill")?, "y")? - 1.;
    let line = sample(f, "tab-bar.window-three", "between")?;
    let room = F::object([
        ("width", text("fill")),
        ("height", number(h)),
        ("paddingX", side),
        ("background", text("#00000000")),
        ("borderRadius", number(0.)),
    ]);
    let style = F::object([
        ("grow", number(1.)),
        ("padding", number(inset)),
        ("gap", number(1.)),
        ("overflow", text("hidden")),
        ("borderRadius", number(h / 2.)),
        (
            "background",
            F::Text(f.color("windowTabTrack", TAB, "track")?),
        ),
    ]);
    let stroke = F::object([
        ("position", text("absolute")),
        ("left", number(-1.)),
        ("top", number(value(&line, "y")? - inset)),
        ("width", line.at("width").clone()),
        ("height", line.at("height").clone()),
        (
            "background",
            ink(f, "windowTabLine", "tab-bar.window-three", "between")?,
        ),
    ]);
    let line = F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("only", words(&["!first"])),
        ("style", stroke),
        ("when", list(hidden())),
    ]);
    let tab = F::object([
        ("name", text("tab")),
        (
            "style",
            F::object([
                ("grow", number(1.)),
                ("direction", text("column")),
                ("minWidth", number(0.)),
            ]),
        ),
        ("slot", text("item")),
        ("stretch", F::Bool(true)),
    ]);
    let place = F::object([
        ("name", text("place")),
        ("repeat", text("slot:content")),
        (
            "style",
            F::object([
                ("position", text("relative")),
                ("grow", number(1.)),
                ("flexBasis", number(0.)),
                ("minWidth", number(0.)),
            ]),
        ),
        ("parts", list([line, tab])),
    ]);
    Ok((
        room,
        F::object([
            ("name", text("track")),
            ("source", text("measured")),
            ("only", words(&[WINDOW])),
            ("style", style),
            ("parts", list([place])),
        ]),
    ))
}
fn translucent(f: &impl Measurements) -> Read<F> {
    let red = |id: &str, key: &str, scheme: &str| -> Read<f64> {
        let case = f.case(id, &[&format!("scenes/{scheme}/measured/{key}")])?;
        let m = case.at("scenes").at(scheme).at("measured").at(key);
        let hex = m
            .at("color")
            .text()
            .or_else(|| m.text())
            .ok_or_else(|| format!("{id} has no {key} in {scheme}"))?;
        Ok(f64::from(channels(hex)[0]))
    };
    let track = |scheme| red("page.left", "track", scheme);
    let base = |scheme| red("page.line", "fill", scheme);
    let light = crate::paint::hex_byte(1. - track("light")? / base("light")?);
    let dark = crate::paint::hex_byte((track("dark")? - base("dark")?) / (255. - base("dark")?));
    f.add(
        "sideTabTrack",
        F::object([
            ("light", text(&format!("#000000{light}"))),
            ("dark", text(&format!("#ffffff{dark}"))),
            ("source", text("measured")),
        ]),
    )?;
    Ok(text("$sideTabTrack"))
}
fn extend(base: &mut F, key: &str, extra: &[&str]) {
    let mut values = base.at(key).items().to_vec();
    values.extend_from_slice(words(extra).items());
    base.put(key, F::List(values));
}
pub(super) fn bar(f: &impl Measurements) -> Read<F> {
    let mut base = track(f)?;
    let mut root = base.at("root").clone();
    let mut place = root.at("parts").items()[0].clone();
    let left = condition(
        &["variant:left"],
        F::object([("direction", text("row-reverse"))]),
    );
    let (room, track) = window(f)?;
    let mut when = root.at("when").items().to_vec();
    when.extend([
        left.clone(),
        condition(
            &["variant:left|right"],
            F::object([("background", translucent(f)?)]),
        ),
        condition(&[WINDOW], room),
    ]);
    place.put("when", list([left]));
    root.put("when", F::List(when));
    root.put("parts", list([track, place]));
    base.put("source", text("tabView"));
    extend(&mut base, "hands", &["variant"]);
    extend(&mut base, "plain", &["bottom"]);
    base.put("root", root);
    Ok(base)
}
fn extra(f: &impl Measurements, size: &str) -> Read<f64> {
    let id = page::id("", size);
    let track =
        value(&geometry(f, &id)?, "width")? - 2. * value(&sample(f, &id, "trackStart")?, "x")?;
    let case = f.case(
        &format!("segmented-control-{size}"),
        &["geometry/intrinsicContentSize"],
    )?;
    Ok((track - value(case.at("geometry").at("intrinsicContentSize"), "width")?) / 6.)
}
pub(super) fn item(f: &impl Measurements) -> Read<F> {
    let mut base = segment(f)?;
    let mut root = base.at("root").clone();
    let mut when = root.at("when").items().to_vec();
    for entry in &mut when {
        let Some(pad) = entry.at("style").at("paddingX").number() else {
            continue;
        };
        let size = entry
            .at("if")
            .items()
            .iter()
            .filter_map(F::text)
            .find_map(|flag| flag.strip_prefix("size:"))
            .unwrap_or("regular");
        if size != "extra-large" {
            let adjusted = round(pad + extra(f, size)?);
            entry.put("style", F::object([("paddingX", number(adjusted))]));
        }
    }
    let pill = sample(f, TAB, "pill")?;
    let h = value(&pill, "height")?;
    let part = sample(f, "tab-bar.window-accessory", "accessory")?;
    let end = value(&geometry(f, TAB)?, "width")?
        - value(&sample(f, LAST, "shape")?, "x")?
        - (value(&pill, "y")? - 1.);
    let room = F::object([
        ("height", number(h + 2.)),
        ("borderRadius", number(h / 2. + 1.)),
        ("fontSize", number(11.)),
        ("lineHeight", text("normal")),
        ("position", text("relative")),
        ("minWidth", number(0.)),
        ("color", ink(f, "windowTabInk", TAB, "ink")?),
    ]);
    let chosen = F::object([
        ("background", ink(f, "windowTabFill", TAB, "pill")?),
        ("color", ink(f, "windowTabChosenInk", TAB, "chosenInk")?),
        ("boxShadow", glass::build(f, "sidebar-shadow")?),
    ]);
    let chosen = overlay(
        chosen,
        &glass::lighting(f, "windowTab", TAB, "pill", "pillRim")?,
    );
    when.extend([
        condition(&[WINDOW], room),
        condition(
            &[WINDOW, "slot:label"],
            F::object([("paddingX", number(0.)), ("paddingBottom", number(1.))]),
        ),
        condition(&[WINDOW, "selected"], chosen),
        condition(
            &[WINDOW, "selected", "inactive"],
            F::object([("boxShadow", text("none"))]),
        ),
    ]);
    let style = F::object([
        ("position", text("absolute")),
        ("top", number(0.)),
        ("bottom", number(0.)),
        (
            "right",
            number(round(end - value(&part, "x")? - value(&part, "width")?)),
        ),
        ("alignItems", text("center")),
    ]);
    let mut parts = root.at("parts").items().to_vec();
    parts.push(F::object([
        ("name", text("accessory")),
        ("source", text("measured")),
        ("only", words(&["slot:accessory"])),
        ("style", style),
        ("slot", text("accessory")),
    ]));
    root.put("when", F::List(when));
    root.put("parts", F::List(parts));
    base.put("source", text("tabView"));
    extend(&mut base, "plain", &["bottom", "left", "right"]);
    base.put("root", root);
    Ok(base)
}
