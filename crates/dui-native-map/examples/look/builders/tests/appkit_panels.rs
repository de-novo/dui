use super::*;

fn load(path: &str) -> F {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../rules/controls")
        .join(path);
    serde_json::from_slice(&std::fs::read(path).expect("AppKit data")).expect("decode AppKit")
}
fn json(value: &F) -> serde_json::Value {
    serde_json::to_value(value).expect("look JSON")
}

#[test]
fn appkit_drawer_swipes_and_suggestions_match_measurements() {
    let mut f = Recorded {
        cases: load("measured/appkit.v1.json").at("cases").clone(),
        tokens: RefCell::default(),
    };
    let table = load("appkit.v1.json");
    let controls = table.at("controls");
    for kind in [
        "swipe-actions",
        "swipe-action",
        "suggestion",
        "suggestion-list",
        "suggestion-section",
    ] {
        assert_eq!(
            json(&appkit::build(&f, kind).expect("measured control")),
            json(controls.at(kind)),
            "{kind}"
        );
    }
    let drawer = appkit::build(&f, "drawer").expect("drawer");
    let actual = drawer.at("root");
    let expected = controls.at("drawer").at("root");
    // Inactive colours are added after the builder has returned.
    assert_eq!(actual.at("style"), expected.at("style"));
    assert_eq!(actual.at("when").items(), &expected.at("when").items()[1..]);
    let parts = actual.at("parts").items();
    let reference = expected.at("parts").items();
    assert_eq!(parts[0].at("style"), reference[0].at("style"));
    assert_eq!(
        parts[1].at("when").items(),
        &reference[1].at("when").items()[1..]
    );
    assert_eq!(parts[2], reference[2]);

    let base = F::object([(
        "root",
        F::object([
            ("style", F::object([])),
            ("parts", list([text("existing")])),
        ]),
    )]);
    for kind in ["text-field", "search-field"] {
        let result = appkit::layer(&f, kind, base.clone()).expect("field popup");
        let parts = result.at("root").at("parts").items();
        assert_eq!(parts[0], text("existing"));
        let full = controls.at(kind).at("root").at("parts").items();
        assert_eq!(&parts[1..], &full[full.len() - 3..]);
        assert_eq!(result.at("hands"), controls.at(kind).at("hands"));
    }
    let row = appkit::layer(&f, "table-row", base.clone()).expect("swipe row");
    let parts = row.at("root").at("parts").items();
    assert_eq!(parts[2], text("existing"));
    for (layer, expected) in parts[..2]
        .iter()
        .zip(controls.at("table-row").at("root").at("parts").items())
    {
        assert_eq!(
            layer.at("parts").items()[0],
            expected.at("parts").items()[0]
        );
        assert_eq!(
            layer.at("parts").items()[1].at("parts"),
            &list([text("existing")])
        );
    }
    f.cases.assign("swipe-actions-low", None);
    assert_eq!(
        appkit::build(&f, "swipe-action").expect_err("missing pill"),
        "no measured case swipe-actions-low"
    );
    f.cases.assign("suggestion-list-search-small", None);
    assert_eq!(
        appkit::layer(&f, "search-field", base).expect_err("missing small search"),
        "no measured case suggestion-list-search-small"
    );
}
