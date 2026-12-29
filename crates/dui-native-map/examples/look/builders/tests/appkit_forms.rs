use super::*;

/// The finished table follows each measured color with its inactive-window
/// color. A builder returns only the active one, so add the pass's rules here
/// for the tokens whose two windows were measured apart.
fn with_inactive(f: &Recorded, part: &F, tokens: &[(&str, &str, &str)]) -> F {
    let dimmed: Vec<&str> = tokens
        .iter()
        .filter(|(_, id, name)| {
            let case = f.case(id, &[]).expect("measured icon");
            let seen = |scene: &str| {
                let sample = case.at("scenes").at(scene).at("measured").at(name);
                let color = sample.field("color").unwrap_or(sample);
                color.text().expect("measured color").to_owned()
            };
            ["light", "dark"]
                .iter()
                .any(|scheme| seen(scheme) != seen(&format!("{scheme}-inactive")))
        })
        .map(|(token, _, _)| *token)
        .collect();
    let mut when = Vec::new();
    for entry in part.at("when").items() {
        when.push(entry.clone());
        let Some(color) = entry.at("style").string("color") else {
            continue;
        };
        let twin = crate::inactive::substitute(color, |token| {
            dimmed.contains(&token).then(|| format!("{token}Inactive"))
        });
        if twin != color {
            let mut flags = entry.at("if").items().to_vec();
            flags.push(text("inactive"));
            when.push(F::object([
                ("if", F::List(flags)),
                ("style", F::object([("color", F::Text(twin))])),
            ]));
        }
    }
    let mut out = part.clone();
    out.put("when", F::List(when));
    out
}

#[test]
fn forms_and_tokens_follow_the_recorded_geometry() {
    let load = |name: &str| -> F {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../rules/controls")
            .join(name);
        serde_json::from_slice(&std::fs::read(path).expect("read AppKit file"))
            .expect("decode AppKit file")
    };
    let mut f = Recorded {
        cases: load("measured/appkit.v1.json").at("cases").clone(),
        tokens: RefCell::default(),
    };
    let table = load("appkit.v1.json");
    let controls = table.at("controls");
    let build = |kind| appkit::build(&f, kind).expect("form control");
    assert_eq!(&build("form"), controls.at("form"));
    let icon_label = build("icon-label");
    let mut parts = icon_label.at("root").at("parts").items().to_vec();
    let chosen = "table.source-list-outline-icons-chosen-focused";
    parts[0] = with_inactive(
        &f,
        &parts[0],
        &[
            ("listIcon", "list-icons", "icon0"),
            ("sidebarIcon", "list.sidebar-icons", "icon0"),
            ("sidebarRowIcon", "table.source-list-outline-icons", "icon0"),
            ("sidebarChosenRowIcon", chosen, "icon0"),
        ],
    );
    assert_eq!(
        &F::List(parts),
        controls.at("icon-label").at("root").at("parts")
    );
    let radio = build("radio-group");
    let recorded = controls.at("radio-group");
    for key in ["hands", "plain", "open"] {
        assert_eq!(radio.at(key), recorded.at(key), "{key}");
    }
    assert_eq!(
        radio.at("root").at("parts"),
        recorded.at("root").at("parts")
    );
    let switch = build("card-switch");
    let recorded = controls.at("switch").at("root");
    assert_eq!(Some(switch.at("row")), recorded.at("when").items().last());
    assert_eq!(
        Some(switch.at("track")),
        recorded.at("parts").items()[2].at("when").items().last()
    );
    let section = build("card-section");
    let recorded = &controls.at("list-section").at("root").at("parts").items()[0];
    assert_eq!(section.at("style"), recorded.at("style"));
    assert_eq!(
        section.at("parts").items()[..2],
        recorded.at("parts").items()[..2]
    );

    let base = F::object([(
        "root",
        F::object([
            ("style", F::object([])),
            ("when", list([])),
            ("parts", list([label("placeholder", F::object([]))])),
        ]),
    )]);
    let tokens = appkit::layer(&f, "token-field", base.clone()).expect("token variants");
    let recorded = controls.at("token-field").at("root");
    assert_eq!(tokens.at("root").at("parts"), recorded.at("parts"));
    assert_eq!(
        tokens.at("root").at("when").items(),
        &recorded.at("when").items()[3..]
    );
    let entry = appkit::layer(&f, "form-entry", base.clone()).expect("entry");
    let card = appkit::layer(&f, "card-field", entry).expect("card");
    let parts = card.at("root").at("parts").items();
    assert_eq!(parts[0].at("name"), &text("row-title"));
    assert_eq!(
        parts[1].at("only"),
        &words(&["!variant:form", "!has:sections"])
    );
    let inside = parts[3].at("parts").items();
    assert_eq!(inside[9].at("name"), &text("box-placeholder"));
    assert_eq!(
        inside[..9],
        controls.at("text-field").at("root").at("parts").items()[5]
            .at("parts")
            .items()[..9]
    );
    let choice = appkit::layer(&f, "radio-item", base.clone()).expect("radio choice");
    assert_eq!(choice.at("root").at("style").at("gap").number(), Some(5.));
    assert_eq!(
        choice.at("root").at("parts").items()[0].at("when").items()[0].at("if"),
        &words(&["size:mini"])
    );
    f.cases.assign("form-fields-swiftui", None);
    assert_eq!(
        appkit::build(&f, "form").expect_err("missing form"),
        "no measured case form-fields-swiftui"
    );
    f.cases.assign("token-field.squared-mini", None);
    assert_eq!(
        appkit::layer(&f, "token-field", base).expect_err("missing size"),
        "no measured case token-field.squared-mini"
    );
}
