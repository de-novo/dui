use super::*;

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
    assert_eq!(
        build("icon-label").at("root").at("parts"),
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
