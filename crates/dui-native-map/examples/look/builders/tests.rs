use super::*;
use std::{cell::RefCell, collections::BTreeMap};

struct Recorded {
    cases: F,
    tokens: RefCell<BTreeMap<String, F>>,
}

impl Measurements for Recorded {
    fn appkit_window(&self) -> Read<[String; 2]> {
        if let Some(window) = self.cases.field("windowBackgroundColor") {
            return Ok(["light", "dark"]
                .map(|key| window.at(key).text().expect("window color").to_owned()));
        }
        Ok(["#ffffff".into(), "#000000".into()])
    }
    fn unique_glyph(&self, key: &str, shape: F) -> Read<()> {
        let mut marks = self.tokens.borrow_mut();
        if marks.contains_key(key) {
            return Err(format!("two glyphs are called {key}"));
        }
        marks.insert(key.to_owned(), shape);
        Ok(())
    }
    fn mark_color(&self, token: &str, id: &str, key: &str, _: Option<&F>) -> Read<String> {
        self.color_field(token, id, key, "color")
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
    fn inactive_token(&self, _: &str, _: &str) {}
    fn panel_tint(&self, token: &str, id: &str, name: &str) -> Read<String> {
        self.color(token, id, name)
    }
    fn panel_color(
        &self,
        token: &str,
        id: &str,
        name: &str,
        _field: Option<&str>,
        _apart: bool,
    ) -> Read<String> {
        self.color(token, id, name)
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
    let icon = root("icon-label");
    let icon_width = icon.at("parts").items()[0].at("when").items()[0]
        .at("style")
        .at("width")
        .number()
        .expect("icon width");
    let gap = icon.at("when").items()[0]
        .at("style")
        .at("gap")
        .number()
        .expect("icon gap");
    assert_eq!(icon_width + gap, panels::layout::ICON_ROOM);
    assert_eq!(
        root("labeled-value").at("parts").items()[0]
            .at("style")
            .at("grow")
            .number(),
        Some(1.)
    );
    assert_eq!(
        root("button-group").at("parts").items()[0]
            .at("when")
            .items()[1]
            .at("if"),
        &words(&["variant:apart"])
    );
    let picker = root("drop-down-list");
    assert_eq!(
        picker.at("parts").items()[4].at("parts").items()[0].string("glyph"),
        Some("picker-up")
    );
    let stepper = root("stepper");
    let parts = stepper.at("parts").items()[1].at("parts").items();
    assert_eq!(
        parts[0].at("when").items()[0].at("if"),
        &words(&["!above:0"])
    );
    assert_eq!(parts[1].string("name"), Some("divider"));
    assert_eq!(parts[2].string("glyph"), Some("stepper-plus"));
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

mod appkit_controls;

fn phone_panels() -> Recorded {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../rules/controls/measured/ios-panels.v1.json");
    let measured: F = serde_json::from_slice(&std::fs::read(file).expect("read iOS panels"))
        .expect("decode panels");
    Recorded {
        cases: measured.at("cases").clone(),
        tokens: RefCell::default(),
    }
}

#[test]
fn panel_menus_keep_column_and_palette_precedence() {
    let f = phone_panels();
    let root = |kind| build(&f, kind).expect("build menu").at("root").clone();
    let row = root("menu-item");
    let states = row.at("when").items();
    assert_eq!(
        states[2].at("if"),
        &words(&["has:state-column", "has:icon-column"])
    );
    assert_eq!(states[2].at("style").at("paddingStart").number(), Some(79.));
    assert_eq!(
        states.last().expect("disabled last").at("if"),
        &words(&["disabled"])
    );
    let parts = row.at("parts").items();
    assert_eq!(
        parts
            .iter()
            .map(|p| p.string("name").expect("part"))
            .collect::<Vec<_>>(),
        ["menu-check", "menu-mixed", "icon", "words", "arrow", "line"]
    );
    let palette = root("menu-palette");
    let width = value(palette.at("style"), "width").expect("palette width");
    for variant in palette.at("when").items() {
        assert_eq!(variant.at("style").at("width").number(), Some(width + 20.));
    }
    assert_eq!(
        root("menu-swatch").at("parts").items()[0].at("only"),
        &words(&["checked", "!has:small|medium"])
    );
    assert_eq!(
        root("menu-separator").at("parts").items()[0]
            .at("style")
            .at("height")
            .number(),
        Some(1.)
    );
    assert_eq!(root("menu").at("style").string("color"), Some("$menuInk"));
}

#[test]
fn anchored_panel_arrows_and_background_overrides() {
    let mut f = phone_panels();
    let popover = build(&f, "popover").expect("popover");
    let root = popover.at("root");
    let parts = root.at("parts").items();
    for (arrow, side) in parts.iter().zip(["bottom", "top", "right", "left"]) {
        assert_eq!(arrow.at("glyph"), &text(&format!("bubbleArrow-{side}")));
        assert_eq!(arrow.at("only").items()[1], text("!slot:background"));
    }
    assert_eq!(
        root.at("when").items()[5].at("style").string("boxShadow"),
        Some("none")
    );
    assert!(f.tokens.borrow().contains_key("alertSurface"));
    f.cases = F::object([]);
    assert_eq!(
        build(&f, "popover").expect_err("missing first ground"),
        "no measured case alert"
    );
    assert_eq!(
        build(&f, "menu-item").expect_err("missing arrow"),
        "no measured case menu-items"
    );
}

#[test]
fn alert_panels_stack_actions_only_on_the_anchored_sheet() {
    let f = phone_panels();
    for (kind, anchored) in [("action-sheet", true), ("alert-dialog", false)] {
        let result = build(&f, kind).expect("alert");
        let parts = result.at("root").at("parts").items();
        assert_eq!(parts.len(), if anchored { 3 } else { 2 });
        let surface = &parts[1];
        assert_eq!(surface.at("when").items().len(), usize::from(anchored));
        let actions = &surface.at("parts").items()[1];
        assert_eq!(
            actions.at("when").items().len(),
            if anchored { 1 } else { 2 }
        );
        if !anchored {
            assert_eq!(
                actions.at("when").items()[1]
                    .at("style")
                    .string("direction"),
                Some("row")
            );
        }
    }
    let button = build(&f, "dialog-action").expect("alert action");
    assert_eq!(button, build(&f, "sheet-action").expect("sheet action"));
    let states = button.at("root").at("when").items();
    assert_eq!(
        states[4].at("if"),
        &words(&["variant:preferred", "disabled"])
    );
    assert_eq!(
        states[4].at("style").string("background"),
        Some("$alertPreferredFillDisabled")
    );
}

#[test]
fn panel_header_and_font_list_keep_scroll_geometry() {
    let f = phone_panels();
    for (kind, radius) in [("font-picker", 0.), ("dictionary-panel", 62.)] {
        let sheet = build(&f, kind).expect("sheet");
        let root = sheet.at("root");
        assert_eq!(
            root.at("style").at("borderBottomLeftRadius").number(),
            Some(radius)
        );
        let parts = root.at("parts").items();
        assert_eq!(
            parts[0].at("parts").items()[1].at("parts").items()[0].string("glyph"),
            Some("sheet-cross")
        );
        if kind == "font-picker" {
            let fonts = parts[3].at("parts").items();
            assert_eq!(fonts.len(), 12);
            assert_eq!(fonts[1].at("style").string("fontFamily"), Some("system-ui"));
            assert!(fonts[0].at("style").field("borderTop").is_none());
        }
    }
    let edit = build(&f, "text-selection-toolbar").expect("edit menu");
    assert_eq!(
        edit.at("root").at("parts").items()[0].at("parts").items()[0].at("only"),
        &words(&["!first"])
    );
}

#[test]
fn panel_paste_radius_overrides_and_link_actions() {
    let f = phone_panels();
    let paste = build(&f, "paste-button").expect("paste control");
    let variants = paste.at("root").at("when").items();
    assert_eq!(variants[6].at("if"), &words(&["variant:top|bottom"]));
    assert_eq!(
        variants[11].at("style").at("borderRadius").string("times"),
        Some("radius")
    );
    assert!(
        variants[12]
            .at("style")
            .at("opacity")
            .number()
            .is_some_and(|alpha| (0.0..1.0).contains(&alpha))
    );
    let share = build(&f, "share-sheet").expect("share sheet");
    let parts = share.at("root").at("parts").items();
    assert_eq!(parts[5].string("name"), Some("copy"));
    assert_eq!(parts[6].at("only"), &words(&["!variant:link"]));
    assert_eq!(parts[7].at("only"), &words(&["variant:link"]));
    assert_eq!(parts[3].at("parts").items()[0].at("parts").items().len(), 3);
}

#[test]
fn document_panels_scale_the_same_recents_page() {
    let f = phone_panels();
    let files = build(&f, "file-picker").expect("files");
    let launch = build(&f, "document-launch-screen").expect("launch screen");
    let modes = files.at("root").at("parts").items();
    assert_eq!(modes[0].at("only"), &words(&["!variant:browser"]));
    assert_eq!(modes[1].at("only"), &words(&["variant:browser"]));
    let sheet = &launch.at("root").at("parts").items()[6];
    assert_eq!(
        sheet.at("when").items()[0]
            .at("style")
            .at("height")
            .number(),
        Some(530.67)
    );
    for (parent, width) in [
        (&modes[0], 274.),
        (&modes[1], 274.),
        (sheet, round(274. * (386. / 402.))),
    ] {
        let bar = parent.at("parts").items().last().expect("ways");
        assert_eq!(bar.at("style").at("width").number(), Some(width));
        assert_eq!(bar.at("parts").items().len(), 4);
    }
    assert!(f.tokens.borrow().contains_key("launchSheet"));
}

#[test]
fn panel_sheet_keeps_pixel_rims_and_corner_override_order() {
    let f = phone_panels();
    let result = build(&f, "bottom-sheet").expect("bottom sheet");
    let parts = result.at("root").at("parts").items();
    let rings = parts[1].at("parts").items();
    for (layer, inset) in rings.iter().zip([0.3333, 0.6666, 1., 1.]) {
        assert_eq!(layer.at("style").at("left").number(), Some(inset));
    }
    let changes = parts[2].at("when").items();
    assert_eq!(
        changes.last().expect("custom corners last").at("if"),
        &words(&["has:corner"])
    );
    let pull = &parts[3].at("parts").items()[0];
    assert_eq!(pull.at("style").string("blendMode"), Some("plus-darker"));
    assert_eq!(
        pull.at("when").items()[0].at("style").string("blendMode"),
        Some("plus-lighter")
    );
}

#[test]
fn panel_color_grid_keeps_twelve_hard_stops_and_optional_opacity() {
    let f = phone_panels();
    let result = build(&f, "color-picker").expect("color panel");
    let parts = result.at("root").at("parts").items();
    let rows = parts[2].at("parts").items()[0].at("parts").items();
    assert_eq!(rows.len(), 10);
    for (i, row) in rows.iter().enumerate() {
        let style = row.at("style");
        assert_eq!(
            style.at("height").number(),
            Some(if i % 2 == 0 { 31. } else { 30.67 })
        );
        let stops = style.at("fillLayers").at("layers").items()[0]
            .at("paint")
            .at("stops")
            .items();
        assert_eq!(stops.len(), 12);
        for pair in stops.windows(2) {
            assert_eq!(pair[0].at("end"), pair[1].at("start"));
        }
    }
    assert_eq!(parts[3].at("only"), &words(&["!has:opaque"]));
    assert_eq!(parts[5].at("parts").items().len(), 7);
}

#[test]
fn panel_table_preserves_shared_measurement_order_and_format_layers() {
    let f = phone_panels();
    let table = panel_table(&f).expect("complete phone panel table");
    let kinds = table
        .pairs()
        .iter()
        .map(|(key, _)| key.as_str())
        .collect::<Vec<_>>();
    assert_eq!(kinds.len(), 23);
    assert_eq!(
        &kinds[..4],
        [
            "action-sheet",
            "alert-dialog",
            "dialog-action",
            "sheet-action"
        ]
    );
    assert_eq!(
        &kinds[19..],
        [
            "text-format-panel",
            "text-format-row",
            "text-format-item",
            "text-format-style"
        ]
    );
    let items = table.at("text-format-item").at("root").at("parts").items();
    assert_eq!(items.len(), 13);
    assert_eq!(items[1].at("parts").items().len(), 4);
    assert_eq!(items[2].at("parts").items().len(), 3);
    let underline = &items[1].at("parts").items()[2].at("parts").items()[0];
    assert_eq!(
        underline.at("parts").items()[1].string("glyph"),
        Some("format-underline1")
    );
    let well = &items[0].at("parts").items()[0];
    let stops = well.at("parts").items()[0]
        .at("style")
        .at("fillLayers")
        .at("layers")
        .items()[0]
        .at("paint")
        .at("stops")
        .items();
    assert_eq!(stops.len(), 25);
    assert_eq!(stops[0].at("color"), stops[24].at("color"));
    assert!(f.tokens.borrow().contains_key("formatPale"));
}

#[test]
fn tablet_columns_reuse_the_catalyst_inspector_and_exclude_bottom_tabs() {
    let load = |name: &str| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../rules/controls/measured/{name}.v1.json"));
        let data: F = serde_json::from_slice(&std::fs::read(path).expect("read measurements"))
            .expect("decode measurements");
        Recorded {
            cases: data.at("cases").clone(),
            tokens: RefCell::default(),
        }
    };
    let mac = load("uikit");
    let pad = load("ipad-panels");
    let split = build(&mac, "split-view").expect("split view");
    let glass = panels::pad::shared(&mac).expect("shared bar glass");
    let wide = panels::pad::columns::wide(&pad, &glass, &split).expect("wide columns");
    let parts = wide.at("root").at("parts").items();
    assert_eq!(parts[5].string("source"), Some("catalyst"));
    assert_eq!(
        parts[5].at("style"),
        split.at("root").at("parts").items()[2].at("style")
    );
    assert_eq!(
        parts[7].at("when").items()[2].at("style").string("left"),
        Some("auto")
    );
    let part = F::object([("only", words(&["selected"]))]);
    let base = F::object([("root", F::object([("parts", list([part]))]))]);
    let tabs = panels::pad::tabs::top(&pad, base.clone(), base).expect("top tabs");
    let item = tabs.at("tab-bar-item").at("root");
    assert_eq!(
        item.at("parts").items()[2].at("only"),
        &words(&["selected", "!has:top-tabs"])
    );
    assert_eq!(
        item.at("when").items()[1].at("style").at("width").number(),
        Some(50.)
    );
}

#[test]
fn phone_bars_keep_page_outside_ground_and_order_selected_styles() {
    let f = phone_panels();
    let label = F::object([
        ("name", text("label")),
        ("style", F::object([("top", number(22.))])),
        ("when", list([])),
    ]);
    let part = F::object([
        ("name", text("item")),
        ("style", F::object([("padding", number(4.))])),
    ]);
    let tabs = F::object([("name", text("tabs")), ("parts", list([part]))]);
    let page = slot("content", F::object([]));
    let root = F::object([
        ("style", F::object([("height", number(44.))])),
        ("parts", list([label, tabs, page.clone()])),
        ("when", list([])),
    ]);
    let base = F::object([("root", root), ("open", list([]))]);
    let controls = F::object(
        [
            "navigation-bar",
            "toolbar-button",
            "back-button",
            "tab-bar",
            "tab-bar-item",
        ]
        .map(|key| (key, base.clone())),
    );
    let bars = panels::phone::bars(&f, &controls).expect("phone bars");
    let nav = panels::phone::ground(&f, bars.at("navigation-bar").clone()).expect("ground");
    let rows = nav.at("root").at("parts").items();
    assert_eq!(rows[1], page);
    assert_eq!(
        rows[0].at("parts").items()[2].string("name"),
        Some("own-line")
    );
    let styled = panels::phone::styled(
        &f,
        bars.at("tab-bar").clone(),
        bars.at("tab-bar-item").clone(),
    )
    .expect("item styles");
    let rules = styled.at("tab-bar-item").at("root").at("parts").items()[0]
        .at("when")
        .items();
    assert_eq!(rules.len(), 4);
    assert_eq!(
        rules[3].at("if"),
        &words(&["has:compact-items", "selected"])
    );
    assert_eq!(
        styled.at("tab-bar").at("hands"),
        &words(&["number:inline-items", "number:compact-items"])
    );
}

#[test]
fn button_variants_keep_regular_geometry_and_inactive_overrides_first() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../rules/controls/measured/appkit.v1.json");
    let data: F = serde_json::from_slice(&std::fs::read(file).expect("AppKit measurements"))
        .expect("decode cases");
    let f = Recorded {
        cases: data.at("cases").clone(),
        tokens: RefCell::default(),
    };
    let variant = |kind| appkit::build(&f, kind).expect("build AppKit variant");
    let tinted = variant("button-tinted");
    assert_eq!(tinted.items().len(), 6);
    assert_eq!(
        tinted.items()[3].at("if"),
        &words(&["variant:tinted", "pressed", "inactive"])
    );
    assert_eq!(
        tinted.items()[5].at("style").string("color"),
        Some("$disabledControlText")
    );
    for (kind, flag) in [
        ("button-capsule", "has:capsule"),
        ("button-arrowless", "has:no-arrow"),
        ("toggle-heights", "variant:swiftui"),
    ] {
        let rules = variant(kind);
        assert_eq!(rules.items()[0].at("if"), &words(&[flag]));
        assert!(
            rules
                .items()
                .iter()
                .skip(1)
                .all(|r| r.at("if").items().len() == 2)
        );
    }
    let checkbox = variant("checkbox-room");
    assert!(checkbox.at("row").items()[0].at("style").has("gap"));
    assert!(checkbox.at("box").items()[0].at("style").has("marginTop"));
    assert!(variant("switch-gap").number().is_some());
}

#[test]
fn missing_row_evidence_reports_the_first_property_read() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../rules/controls/measured/uikit.v1.json");
    let table: serde_json::Value =
        serde_json::from_slice(&std::fs::read(file).expect("read cases")).expect("decode cases");
    for (kind, path, value, key) in [
        (
            "labeled-value",
            "/labeled-value/scenes/light/measured/segments",
            serde_json::json!([[1, 2]]),
            "0",
        ),
        (
            "drop-down-list",
            "/list.inset-grouped.form/parts/labels",
            serde_json::json!([]),
            "frame",
        ),
        (
            "drop-down-list",
            "/list.inset-grouped.form/parts/pictures",
            serde_json::json!([]),
            "width",
        ),
        (
            "drop-down-list",
            "/list.inset-grouped.form/parts/places/rows",
            serde_json::json!([]),
            "height",
        ),
    ] {
        let mut cases = table["cases"].clone();
        *cases.pointer_mut(path).expect("existing evidence") = value;
        let f = Recorded {
            cases: serde_json::from_value(cases).expect("measurements"),
            tokens: RefCell::default(),
        };
        assert_eq!(
            build(&f, kind),
            Err(format!(
                "Cannot read properties of undefined (reading '{key}')"
            ))
        );
    }
}
mod appkit_forms;
mod appkit_panels;
mod appkit_ranges;
mod appkit_records;
