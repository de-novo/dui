use super::*;

pub(super) fn group(f: &impl Measurements) -> Read<F> {
    let mut rooms = std::collections::BTreeMap::new();
    for size in ["mini", "small", "regular", "large"] {
        let case = f.case(&format!("radio-group-{size}"), &["parts/labels"])?;
        let labels = case.at("parts").at("labels").items();
        let [caption, first, _, last, ..] = labels else {
            return Err(format!("missing radio-group-{size} labels"));
        };
        let y = value(caption.at("frame"), "y")?;
        let height = value(caption.at("frame"), "height")?;
        let gap = round(
            (value(last.at("frame"), "y")? - value(first.at("frame"), "y")?) / 2.
                - value(first.at("frame"), "height")?,
        );
        rooms.insert(size, (y, height, gap));
    }
    // The larger picker shares the large frame but retains its own font.
    let room = |size: &str| rooms[if size == "extraLarge" { "large" } else { size }];
    let choices = sized(|s| {
        Ok(F::object([
            ("paddingTop", number(room(s).0)),
            ("gap", number(room(s).2)),
        ]))
    })?;
    let label = sized(|s| Ok(F::object([("height", number(room(s).1))])))?;
    let top = sized(|s| Ok(F::object([("marginTop", number(room(s).0))])))?;
    let font = sized(|s| {
        let case = f.case(&format!("radio-button-{s}"), &["cell/font/pointSize"])?;
        Ok(F::object([(
            "fontSize",
            number(value(case.at("cell").at("font"), "pointSize")?),
        )]))
    })?;
    let plain = plain(&[&choices, &label, &top, &font]);
    let style = overlay(
        F::object([
            ("alignItems", text("start")),
            ("color", text("$label")),
            ("whiteSpace", text("nowrap")),
        ]),
        &font.regular,
    );
    let caption_style = overlay(
        overlay(
            F::object([("alignItems", text("center")), ("marginEnd", number(8.))]),
            &label.regular,
        ),
        &top.regular,
    );
    let mut caption = title("caption", "caption", caption_style, &["slot:caption"]);
    caption.put("source", text("measured"));
    let mut when = label.entries;
    when.extend(top.entries);
    caption.put("when", F::List(when));
    let flow = overlay(
        F::object([("direction", text("column")), ("alignItems", text("start"))]),
        &choices.regular,
    );
    let mut when = choices.entries;
    when.push(condition(
        &["variant:horizontal"],
        F::object([("direction", text("row")), ("gap", number(8.))]),
    ));
    let choices = F::object([
        ("name", text("choices")),
        ("source", text("measured")),
        ("style", flow),
        ("when", F::List(when)),
        ("slot", text("content")),
    ]);
    let root = F::object([
        ("name", text("group")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(font.entries)),
        ("parts", list([caption, choices])),
    ]);
    let open = list([F::object([
        ("if", words(&["size:extra-large"])),
        (
            "what",
            text("The size, which the host has not measured; it is drawn as the large one"),
        ),
    ])]);
    Ok(F::object([
        ("source", text("radioGroup")),
        ("hands", words(&["size", "disabled"])),
        ("plain", plain),
        ("open", open),
        ("root", root),
    ]))
}
pub(super) fn item(root: &mut F) -> Read<()> {
    let gap = sized(|size| {
        Ok(F::object([(
            "gap",
            number(match size {
                "mini" => 1.,
                "small" => 4.,
                _ => 5.,
            }),
        )]))
    })?;
    let mut parts = root.at("parts").items().to_vec();
    let circle = parts.first_mut().ok_or("missing radio circle")?;
    let mut when = circle.at("when").items().to_vec();
    when.push(condition(
        &["size:mini"],
        F::object([("marginTop", number(0.))]),
    ));
    circle.put("when", F::List(when));
    root.put("parts", F::List(parts));
    root.put("style", overlay(root.at("style").clone(), &gap.regular));
    let mut when = root.at("when").items().to_vec();
    when.extend(gap.entries);
    root.put("when", F::List(when));
    Ok(())
}
