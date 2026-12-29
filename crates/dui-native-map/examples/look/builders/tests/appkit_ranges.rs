use super::*;

fn recorded() -> (Recorded, F) {
    let load = |name: &str| -> F {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../rules/controls")
            .join(name);
        serde_json::from_slice(&std::fs::read(path).expect("read AppKit records"))
            .expect("decode AppKit records")
    };
    let measured = load("measured/appkit.v1.json");
    let mut cases = measured.at("cases").clone();
    cases.put(
        "windowBackgroundColor",
        measured.at("colors").at("windowBackgroundColor").clone(),
    );
    (
        Recorded {
            cases,
            tokens: RefCell::default(),
        },
        load("appkit.v1.json"),
    )
}

#[test]
fn recorded_scroller_and_stepper_keep_their_geometry() {
    let (f, table) = recorded();
    let controls = table.at("controls");
    let bar = appkit::build(&f, "scrollbar").expect("measured scrollbar");
    assert_eq!(&bar, controls.at("scrollbar"));
    assert_eq!(f.tokens.borrow().len(), 6);
    for (name, color) in f.tokens.borrow().iter() {
        assert_eq!(color, table.at("colors").at(name), "{name}");
    }
    f.tokens.borrow_mut().clear();
    let stepper = appkit::build(&f, "stepper").expect("measured stepper");
    let recorded = controls.at("stepper");
    for key in ["defaults", "plain", "open"] {
        assert_eq!(stepper.at(key), recorded.at(key), "{key}")
    }
    for key in ["style", "when"] {
        assert_eq!(
            stepper.at("root").at(key),
            recorded.at("root").at(key),
            "{key}"
        )
    }
    let parts = stepper.at("root").at("parts").items();
    let expected = recorded.at("root").at("parts").items();
    assert_eq!(parts.len(), 17);
    for (part, measured) in parts.iter().zip(expected) {
        // The final table also includes the inactive-window color pass.
        let mut original = measured.clone();
        original.put(
            "when",
            F::List(
                measured
                    .at("when")
                    .items()
                    .iter()
                    .filter(|entry| !entry.at("if").items().contains(&text("inactive")))
                    .cloned()
                    .collect(),
            ),
        );
        assert_eq!(part, &original);
    }
    assert_eq!(f.tokens.borrow().len(), 10);
    for (name, glyph) in f.tokens.borrow().iter() {
        assert_eq!(glyph, table.at("glyphs").at(name), "{name}");
    }
}

#[test]
fn rejects_inconsistent_scroller_measurements() {
    let (mut f, _) = recorded();
    let id = "scrollbar.legacy-regular";
    let original = f.cases.at(id).clone();
    let mut invalid = original.clone();
    invalid.put(
        "numbers",
        F::object([("extent", number(0.)), ("value", number(0.))]),
    );
    f.cases.put(id, invalid);
    let failure =
        |facts: &Recorded| appkit::build(facts, "scrollbar").expect_err("inconsistent scroller");
    assert_eq!(
        failure(&f),
        "the knob is not where its share and value put it"
    );
    f.cases.put(id, original);
    f.cases.put(
        "windowBackgroundColor",
        F::object([("light", text("#ffffff")), ("dark", text("#000000"))]),
    );
    assert_eq!(failure(&f), "the dark knob is another one on a dark ground");
    f.cases.put(
        "scrollbar.overlay-across-regular",
        f.cases.at("scrollbar.overlay-regular").clone(),
    );
    assert_eq!(
        failure(&f),
        "the overlay scroller that runs across is no turned one"
    );
    assert!(f.tokens.borrow().is_empty());
}
