use super::*;

impl appkit::Marks for Recorded {
    fn register(&self, key: &str, shape: F) -> Read<()> {
        let mut marks = self.tokens.borrow_mut();
        if marks.contains_key(key) {
            return Err(format!("two glyphs are called {key}"));
        }
        marks.insert(key.to_owned(), shape);
        Ok(())
    }
}

#[test]
fn measured_appkit_controls_keep_geometry_layers_and_motion_order() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../rules/controls/measured/appkit.v1.json");
    let measured: F =
        serde_json::from_slice(&std::fs::read(file).expect("read AppKit measurements"))
            .expect("decode AppKit measurements");
    let f = Recorded {
        cases: measured.at("cases").clone(),
        tokens: RefCell::default(),
    };
    let root = |kind| {
        appkit::build(&f, kind)
            .expect("build AppKit control")
            .at("root")
            .clone()
    };
    assert_eq!(
        root("divider").at("parts").items()[0]
            .at("style")
            .at("top")
            .number(),
        Some(1.5)
    );
    let group = root("group-box");
    let title = group.at("parts").items()[0].at("style");
    assert_eq!(title.at("paddingStart").number(), Some(11.));
    assert_eq!(title.at("paddingEnd").number(), Some(7.));
    assert_eq!(
        root("list-row").at("when").items()[1].at("if"),
        &words(&["selected", "inactive"])
    );
    let area = root("text-area");
    assert_eq!(
        area.at("when").items()[0]
            .at("style")
            .at("marginTop")
            .number(),
        Some(-1.)
    );
    let item = root("status-item");
    assert_eq!(
        item.at("parts").items()[0].at("when").items()[0]
            .at("style")
            .at("opacity")
            .number(),
        Some(0.4)
    );
    let slider = root("circular-slider");
    assert_eq!(
        slider.at("parts").items()[0].at("parts").items()[0]
            .at("style")
            .at("left")
            .number(),
        Some(11.)
    );
    let ring = root("progress-ring");
    let spokes = ring
        .at("parts")
        .items()
        .last()
        .expect("spinner")
        .at("parts")
        .items();
    assert_eq!(spokes.len(), 8);
    let frames = spokes[0].at("moves").items()[0].at("keyframes").items();
    assert_eq!(frames.len(), 24);
    assert_eq!(frames[23].at("offset").number(), Some(0.958333));
    assert_eq!(frames[23].at("easing").string("position"), Some("jumpEnd"));
    let bar = root("progress-bar");
    let way = &bar.at("parts").items()[2];
    let pill = &way.at("parts").items()[0];
    let duration = |part: &F| {
        part.at("moves").items()[0]
            .at("timing")
            .at("durationMs")
            .number()
    };
    assert_eq!(duration(way), Some(1900.));
    assert_eq!(duration(pill), Some(950.));
    let track = root("slider");
    let layers = track.at("parts").items();
    assert_eq!(layers[4].string("name"), Some("ticks"));
    assert_eq!(
        layers[5].at("style").at("boxShadow"),
        layers[10].at("style").at("boxShadow")
    );
    assert_eq!(
        layers[10].at("style").at("bottom").string("times"),
        Some("value")
    );
    assert_eq!(
        layers[5].at("style").at("left").string("times"),
        Some("value")
    );
    let image = root("image-view");
    let parts = image.at("parts").items();
    assert_eq!(parts.len(), 19);
    assert_eq!(parts[17].string("name"), Some("bed"));
    assert_eq!(
        parts[18].at("when").items()[1]
            .at("style")
            .at("left")
            .number(),
        Some(8.)
    );
    assert_eq!(
        f.tokens.borrow()["imageBezelLine"].string("light"),
        Some("#0000000b")
    );
}

#[test]
fn appkit_browser_ruler_and_scrubber_match_the_recorded_table() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rules/controls");
    let load = |path: &str| -> F {
        serde_json::from_slice(&std::fs::read(directory.join(path)).expect("read AppKit data"))
            .expect("decode AppKit data")
    };
    let mut f = Recorded {
        cases: load("measured/appkit.v1.json").at("cases").clone(),
        tokens: RefCell::default(),
    };
    let table = load("appkit.v1.json");
    for kind in [
        "column-browser",
        "browser-column",
        "browser-row",
        "carousel",
        "carousel-item",
        "ruler",
        "ruler-marker",
    ] {
        let actual = appkit::build(&f, kind).expect("measured control");
        let mut expected = table.at("controls").at(kind).clone();
        if kind == "browser-row" {
            // Typesetting and inactive color expansion run after the builder.
            let mut root = expected.at("root").clone();
            let mut style = root.at("style").clone();
            style.assign("lineHeight", None);
            style.assign("textWidthRounding", None);
            let mut conditions = root.at("when").items().to_vec();
            assert_eq!(
                conditions.remove(2).at("if"),
                &words(&["selected", "focused", "!inactive", "inactive"])
            );
            root.put("when", F::List(conditions));
            root.put("style", style);
            expected.put("root", root);
        }
        assert_eq!(
            serde_json::to_value(actual).expect("builder"),
            serde_json::to_value(expected).expect("table"),
            "{kind}"
        );
    }

    for key in [
        "browser-step",
        "browser-cell-step",
        "scrubber-left",
        "scrubber-right",
    ] {
        assert_eq!(&f.tokens.borrow()[key], table.at("glyphs").at(key), "{key}");
    }
    assert_eq!(
        appkit::build(&f, "browser-row").expect_err("duplicate arrow"),
        "two glyphs are called browser-step"
    );

    // Perturb the measured input so a fixed table cannot pass the test.
    let replace_probe =
        |f: &mut Recorded, id: &str, scheme: &str, name: &str, input: Option<&F>| {
            let mut case = f.cases.at(id).clone();
            let mut scenes = case.at("scenes").clone();
            let mut scene = scenes.at(scheme).clone();
            let mut measured = scene.at("measured").clone();
            measured.assign(name, input);
            scene.put("measured", measured);
            scenes.put(scheme, scene);
            case.put("scenes", scenes);
            f.cases.put(id, case);
        };
    let ticks = list([F::object([("x", number(0.)), ("height", number(10.25))])]);
    replace_probe(&mut f, "ruler", "light", "ticks", Some(&ticks));
    assert_eq!(
        appkit::build(&f, "ruler").expect_err("invalid tick"),
        "no share of 11 points is 11.25"
    );
    replace_probe(&mut f, "ruler", "light", "ticks", Some(&F::object([])));
    assert_eq!(
        appkit::build(&f, "ruler").expect_err("malformed ticks"),
        "ticks.filter is not a function"
    );
    replace_probe(
        &mut f,
        "carousel.outlined-backed",
        "dark",
        "ringInside",
        None,
    );
    assert_eq!(
        appkit::build(&f, "carousel-item").expect_err("missing dark probe"),
        "carousel.outlined-backed has no ringInside in dark"
    );
    replace_probe(
        &mut f,
        "column-browser-chosen",
        "light",
        "chosenArrow",
        None,
    );
    assert_eq!(
        appkit::build(&f, "browser-row").expect_err("missing arrow"),
        "column-browser-chosen has no chosenArrow in light"
    );
    f.cases.assign("column-browser-titled", None);
    assert_eq!(
        appkit::build(&f, "column-browser").expect_err("missing titled case"),
        "no measured case column-browser-titled"
    );
}
