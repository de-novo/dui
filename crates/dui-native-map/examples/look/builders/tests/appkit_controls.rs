use super::*;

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
