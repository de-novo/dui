use super::*;
use std::{cell::RefCell, collections::BTreeMap};

struct Recorded {
    cases: F,
    tokens: RefCell<BTreeMap<String, F>>,
}

impl Measurements for Recorded {
    fn appkit_window(&self) -> Read<[String; 2]> {
        Ok(["#ffffff".into(), "#000000".into()])
    }
    fn glyph(&self, _: &str, _: F) -> Read<()> {
        Ok(())
    }
    fn system_tint(&self) -> Read<(F, String)> {
        Ok((F::object([("light", text("#007aff"))]), "#ffffff".into()))
    }
    fn decoration_color(&self) -> Read<String> {
        Ok("$calendarDecoration".into())
    }
    fn case(&self, id: &str, _paths: &[&str]) -> Read<F> {
        self.cases
            .field(id)
            .cloned()
            .ok_or_else(|| format!("no measured case {id}"))
    }
    fn labeled_case(&self, id: &str, paths: &[&str], _: &[&str]) -> Read<F> {
        self.case(id, paths)
    }
    fn color(&self, token: &str, _: &str, _: &str) -> Read<String> {
        Ok(format!("${token}"))
    }
    fn ink_of_mac(&self) -> Read<String> {
        Ok("#000000".to_owned())
    }
    fn system_background(&self) -> Read<String> {
        Ok("#ffffff".to_owned())
    }
    fn color_field(&self, token: &str, id: &str, name: &str, _: &str) -> Read<String> {
        self.color(token, id, name)
    }
    fn tint(&self, token: &str, id: &str, probe: &str) -> Read<String> {
        self.color(token, id, probe)
    }
    fn add(&self, token: &str, entry: F) -> Read<()> {
        self.tokens.borrow_mut().insert(token.to_owned(), entry);
        Ok(())
    }
    fn ink(&self, token: &str, _: &F) -> Read<String> {
        Ok(format!("${token}"))
    }
}

#[test]
fn measured_catalyst_geometry_colors_and_text() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../rules/controls/measured/uikit.v1.json");
    let measured: F =
        serde_json::from_slice(&std::fs::read(file).expect("read Catalyst measurements"))
            .expect("decode measurements");
    let f = Recorded {
        cases: measured.at("cases").clone(),
        tokens: RefCell::default(),
    };
    let root = |kind: &str| build(&f, kind).expect("build control").at("root").clone();
    assert_eq!(
        root("text-label").at("style").string("color"),
        Some("$label")
    );
    assert_eq!(
        root("link").at("parts").items()[1].string("slot"),
        Some("label")
    );
    assert_eq!(root("divider").at("style").at("height").number(), Some(1.));
    assert_eq!(
        f.tokens.borrow()["dividerLine"].string("light"),
        Some("#3b3b414a")
    );
    assert_eq!(
        f.tokens.borrow()["dividerLine"].string("dark"),
        Some("#53535899")
    );
    let dots = root("page-indicator");
    assert_eq!(dots.at("parts").items()[0].string("name"), Some("capsule"));
    assert_eq!(
        dots.at("parts").items()[1].at("when").items()[2].at("if"),
        &words(&["current", "has:progress"])
    );
    assert_eq!(
        f.tokens.borrow()["pageDot"].string("light"),
        Some("#ffffff73")
    );
    assert_eq!(root("page-dot").at("style").at("width").number(), Some(10.));
    let group = root("group-box");
    assert_eq!(group.at("style").at("borderRadius").number(), Some(8.1));
    assert_eq!(
        group.at("parts").items()[0]
            .at("style")
            .at("marginBottom")
            .number(),
        Some(11.)
    );
    let page = root("page");
    assert_eq!(
        page.at("parts").items()[3]
            .at("style")
            .at("bottom")
            .number(),
        Some(12.)
    );
    assert_eq!(
        page.at("when").items()[0]
            .at("style")
            .at("paddingStart")
            .number(),
        Some(286.)
    );
    assert_eq!(
        root("text-area").at("when").items()[0]
            .at("style")
            .string("letterSpacing"),
        Some("0.0181em")
    );
    assert_eq!(
        f.tokens.borrow()["selectedText"].string("dark"),
        Some("$selectionTint/0.35")
    );
    let field = root("text-field");
    assert_eq!(field.at("style").at("borderRadius").number(), Some(6.83));
    let secret = root("password-field");
    let mask = secret.at("parts").items()[3].at("parts").items()[0].at("style");
    for (key, v) in [
        ("fontSize", 38.76),
        ("letterSpacing", -6.48),
        ("marginStart", -3.07),
        ("top", -3.82),
    ] {
        assert_eq!(mask.at(key).number(), Some(v));
    }
    assert_eq!(mask.string("textMask"), Some("disc"));
    let picker = root("picker-wheel");
    let rows = &picker.at("parts").items()[1].at("parts").items()[0];
    assert_eq!(rows.at("when").items().len(), 14);
    let date = root("date-picker");
    let columns = &date.at("parts").items()[3];
    assert_eq!(root("calendar").at("parts").items().len(), 3);
    assert_eq!(root("calendar-decoration").at("parts").items().len(), 3);
    assert_eq!(columns.at("parts").items().len(), 8);
    assert_eq!(columns.at("parts").items()[4].at("parts").items().len(), 5);
    let state = root("empty-state");
    for (i, n) in [(0, 15.), (1, 8.), (5, -7.)] {
        assert_eq!(
            state.at("parts").items()[i]
                .at("style")
                .at("marginBottom")
                .number(),
            Some(n)
        );
    }
}

#[test]
fn missing_measurements_are_not_empty_controls() {
    let f = Recorded {
        cases: F::object([]),
        tokens: RefCell::default(),
    };
    for (kind, id) in [
        ("text-field", "text-field"),
        ("password-field", "text-field"),
        ("page", "tab-sidebar"),
        ("group-box", "group-box"),
        ("text-area", "text-area"),
        ("empty-state", "empty-state"),
        ("divider", "divider"),
    ] {
        assert_eq!(build(&f, kind), Err(format!("no measured case {id}")));
    }
    assert!(f.tokens.borrow().is_empty());
}

#[test]
fn phone_indicators_preserve_measured_geometry_and_token_roles() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../rules/controls/measured/uikit-phone.v1.json");
    let measured: F =
        serde_json::from_slice(&std::fs::read(file).expect("read phone measurements"))
            .expect("decode phone measurements");
    let f = Recorded {
        cases: measured.at("cases").clone(),
        tokens: RefCell::default(),
    };
    let page = build(&f, "page-dot").expect("phone page dot");
    let disc = &page.at("root").at("parts").items()[0];
    assert_eq!(disc.at("style").at("width").number(), Some(7.67));
    let refresh = build(&f, "refresh-indicator").expect("refresh");
    let parts = refresh.at("root").at("parts").items();
    let bars = parts[0].at("parts").items();
    assert_eq!(bars.len(), 7);
    assert_eq!(
        bars[0].at("style").at("transform").at("rotate").number(),
        Some(45.)
    );
    assert_eq!(
        bars[0].at("style").string("background"),
        Some("$loadingBar/0.08")
    );
    assert_eq!(
        bars[6].at("when").items()[0]
            .at("style")
            .string("background"),
        Some("$loadingTint/0.56")
    );
    assert!(!f.tokens.borrow()["loadingBar"].has("author"));
    assert_eq!(
        f.tokens.borrow()["loadingTint"].string("author"),
        Some("accentColor")
    );
    let scroll = build(&f, "scrollbar").expect("scrollbar");
    let bar = &scroll.at("root").at("parts").items()[1];
    assert_eq!(bar.at("style").at("right").number(), Some(3.));
    assert_eq!(bar.at("style").at("height").at("dp").number(), Some(-6.));
    assert_eq!(
        f.tokens.borrow()["scrollIndicator"].string("dark"),
        Some("#ffffff80")
    );
    let cursor = build(&f, "text-cursor").expect("cursor");
    assert_eq!(
        cursor.at("root").at("parts").items()[0]
            .at("style")
            .at("borderRadius")
            .number(),
        Some(1.)
    );
    assert_eq!(
        f.tokens.borrow()["cursor"].string("author"),
        Some("accentColor")
    );
}

#[test]
fn indicators_report_first_missing_case_before_adding_tokens() {
    let f = Recorded {
        cases: F::object([]),
        tokens: RefCell::default(),
    };
    for (kind, id) in [
        ("text-cursor", "text-cursor"),
        ("scrollbar", "scrollbar.on-white"),
        ("refresh-indicator", "refresh-indicator-indeterminate"),
    ] {
        assert_eq!(
            build(&f, kind).expect_err("missing case"),
            format!("no measured case {id}")
        );
    }
    assert!(f.tokens.borrow().is_empty());
}

#[test]
fn uneven_page_dots_fail_before_registering_colors() {
    let cases = serde_json::from_str(r##"{
        "page-indicator":{"given":{"background":"#000000"},"scenes":{"light":{"measured":{
            "dot.0":{"x":1},"dot.1":{"x":10},"dot.2":{"x":19.25}
        }}}},
        "page-indicator.progress":{"scenes":{"light":{"measured":{"dot.0":{"height":4},"dot.1":{}}}}}
    }"##).expect("read uneven dots");
    let f = Recorded {
        cases,
        tokens: RefCell::default(),
    };
    assert_eq!(
        build(&f, "page-indicator").expect_err("unequal pitch"),
        "the page dots are not measured on black at one distance"
    );
    assert!(f.tokens.borrow().is_empty());
}
#[test]
fn segment_validation_precedes_color_registration() {
    let mut cases = serde_json::from_str::<F>(
        r#"{
        "segmented-control":{
            "geometry":{"frame":{"height":32}},
            "scenes":{"light":{"measured":{"selected":{"x":12,"y":2,"at":{"y":16}}}}},
            "parts":{"labels":[{"font":{"pointSize":13}},{"font":{"pointSize":14}}]}
        }
    }"#,
    )
    .expect("segment input");
    let run = |cases: F| {
        let f = Recorded {
            cases,
            tokens: RefCell::default(),
        };
        let message = build(&f, "segment").expect_err("invalid segment");
        assert!(f.tokens.borrow().is_empty());
        message
    };
    assert_eq!(
        run(cases.clone()),
        "the segment labels differ in size: 13,14"
    );
    let mut case = cases.at("segmented-control").clone();
    case.put(
        "parts",
        F::object([(
            "labels",
            list([case.at("parts").at("labels").items()[0].clone()]),
        )]),
    );
    cases.put("segmented-control", case);
    assert_eq!(
        run(cases),
        "the selected capsule starts at 12, not at the track's inset"
    );
}

#[test]
fn appkit_boxes_row_and_image_frame_keep_measured_order() {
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
