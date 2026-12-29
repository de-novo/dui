use super::*;

// The final color and typography passes insert inactive variants and line
// heights after building the control. Match the original entries in their order.
fn compare(actual: &F, recorded: &F) {
    match actual {
        F::Record(fields) => {
            for (key, v) in fields {
                if key == "when" {
                    let mut expected = recorded.at(key).items().iter().peekable();
                    for entry in v.items() {
                        while expected.peek().is_some_and(|next| {
                            next.at("if") != entry.at("if")
                                || entry
                                    .at("style")
                                    .pairs()
                                    .iter()
                                    .any(|(k, _)| next.at("style").field(k).is_none())
                        }) {
                            let extra = expected.next().expect("extra rule");
                            assert!(extra.at("if").items().contains(&text("inactive")));
                        }
                        compare(entry, expected.next().expect("expected variant"));
                    }
                    assert!(
                        expected.all(|entry| entry.at("if").items().contains(&text("inactive")))
                    );
                } else {
                    compare(v, recorded.at(key));
                }
            }
            for (key, _) in recorded.pairs() {
                assert!(
                    actual.field(key).is_some()
                        || key == "lineHeight"
                        || key == "when"
                            && recorded
                                .at(key)
                                .items()
                                .iter()
                                .all(|entry| entry.at("if").items().contains(&text("inactive"))),
                    "{key}: {actual:?}"
                );
            }
        }
        F::List(items) => {
            assert_eq!(items.len(), recorded.items().len());
            for (item, expected) in items.iter().zip(recorded.items()) {
                compare(item, expected);
            }
        }
        F::Null | F::Text(_) | F::Number(_) | F::Bool(_) => assert_eq!(actual, recorded),
    }
}

// The table also records how each kind of control rounds its title. That pass
// runs on the built control, so apply its rule before comparing.
fn with_width_rule(kind: &str, mut look: F) -> F {
    if let Some((width, center)) = crate::inactive::width_rule(kind) {
        let mut root = look.at("root").clone();
        let mut style = root.at("style").clone();
        style.put("textWidthRounding", text(width));
        if center {
            style.put("textAlign", text("center"));
        }
        root.put("style", style);
        look.put("root", root);
    }
    look
}

fn records() -> (Recorded, F) {
    let load = |name: &str| -> F {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../rules/controls")
            .join(name);
        serde_json::from_slice(&std::fs::read(path).expect("read AppKit records"))
            .expect("decode AppKit records")
    };
    let f = Recorded {
        cases: load("measured/appkit.v1.json").at("cases").clone(),
        tokens: RefCell::default(),
    };
    (f, load("appkit.v1.json"))
}

#[test]
fn list_sections_badges_and_row_separators_match_recorded_controls() {
    let (mut f, table) = records();
    for kind in ["list", "list-section", "list-row"] {
        let look = appkit::build(&f, kind).expect("measured list");
        compare(&look, table.at("controls").at(kind));
    }
    let tokens = f.tokens.borrow();
    for name in ["sidebarListInkOver", "sidebarListInkOverInactive"] {
        assert_eq!(tokens.get(name), Some(table.at("colors").at(name)));
    }
    drop(tokens);
    f.cases.assign("list.sidebar-headers", None);
    assert_eq!(
        appkit::build(&f, "list-section").expect_err("missing headers"),
        "no measured case list.sidebar-headers"
    );
}

#[test]
fn table_headers_rows_filling_columns_and_outline_glyphs_match_the_host() {
    let (mut f, table) = records();
    for kind in ["table", "table-row", "table-column"] {
        let look = appkit::build(&f, kind).expect("recorded table");
        compare(&look, table.at("controls").at(kind));
    }
    for name in [
        "table-row-right",
        "table-row-down",
        "table-column-ascending",
        "table-column-descending",
    ] {
        assert_eq!(
            f.tokens.borrow().get(name),
            Some(table.at("glyphs").at(name)),
            "{name}"
        );
    }
    f.cases.assign("table.full-width-columns", None);
    assert_eq!(
        appkit::build(&f, "table").expect_err("missing table edge"),
        "no measured case table.full-width-columns"
    );
    f.cases.assign("table-ascending", None);
    assert_eq!(
        appkit::build(&f, "table-column").expect_err("missing sort reference"),
        "no measured case table-ascending"
    );
}

#[test]
fn measured_split_panes_and_sidebar_surfaces_share_the_same_rim() {
    let (mut f, table) = records();
    let controls = table.at("controls");
    for kind in ["split-view", "tab-sidebar", "tab-sidebar-item"] {
        let look = appkit::build(&f, kind).expect("recorded sidebar");
        compare(&look, controls.at(kind));
    }
    let font = appkit::build(&f, "font-sheet").expect("font picker sheet");
    let panel = &controls.at("font-picker").at("root").at("parts").items()[3];
    for (key, v) in font.at("style").pairs() {
        assert_eq!(v, panel.at("style").at(key), "{key}");
    }
    assert_eq!(
        appkit::build(&f, "beside-sidebar").expect("page offset"),
        number(148.)
    );
    assert_eq!(
        f.tokens.borrow().get("sidebarGlassLight"),
        Some(table.at("colors").at("sidebarGlassLight"))
    );
    assert!(!f.tokens.borrow().contains_key("sidebarGlassLightInactive"));
    f.cases.assign("split-view-sidebar", None);
    assert_eq!(
        appkit::build(&f, "tab-sidebar").expect_err("missing glass"),
        "no measured case split-view-sidebar"
    );
}

#[test]
fn find_buttons_sheet_sizes_font_panel_and_alert_drawing_match_records() {
    let (mut f, table) = records();
    for kind in ["alert-dialog", "bottom-sheet", "find-bar", "font-picker"] {
        let look = appkit::build(&f, kind).expect("measured panel");
        compare(&look, table.at("controls").at(kind));
    }
    let tokens = f.tokens.borrow();
    for name in [
        "find-cross",
        "find-previous",
        "find-next",
        "find-magnifier",
        "find-menuArrow",
        "font-magnifier",
    ] {
        assert_eq!(
            tokens.get(name),
            Some(table.at("glyphs").at(name)),
            "{name}"
        );
    }
    drop(tokens);
    for (kind, id) in [
        ("alert-dialog", "alert-dialog-stacked"),
        ("bottom-sheet", "bottom-sheet-form"),
        ("find-bar", "find-bar-replace"),
        ("font-picker", "font-picker-accessory"),
    ] {
        f.cases.assign(id, None);
        assert_eq!(
            appkit::build(&f, kind).expect_err("missing measurement"),
            format!("no measured case {id}")
        );
    }
}

#[test]
fn menu_shortcuts_palette_pitch_and_popover_arrows_match_records() {
    let (mut f, table) = records();
    for kind in [
        "menu",
        "menu-item",
        "menu-separator",
        "menu-palette",
        "menu-swatch",
        "popover",
    ] {
        let look = appkit::build(&f, kind).expect("measured menu");
        compare(&look, table.at("controls").at(kind));
    }
    for name in [
        "menu-check",
        "menu-mixed",
        "menu-arrow",
        "palette-check",
        "popover-arrow-bottom",
        "popover-arrow-top",
        "popover-arrow-right",
        "popover-arrow-left",
    ] {
        assert_eq!(
            f.tokens.borrow().get(name),
            Some(table.at("glyphs").at(name)),
            "{name}"
        );
    }
    f.tokens.borrow_mut().clear();
    let mut case = f.cases.at("popover").clone();
    let mut geometry = case.at("geometry").clone();
    let mut frame = geometry.at("frame").clone();
    frame.put("width", number(1.));
    geometry.put("frame", frame);
    case.put("geometry", geometry);
    f.cases.put("popover", case);
    assert_eq!(
        appkit::build(&f, "popover").expect_err("off-center arrow"),
        "the arrow is not in the middle"
    );
    f.cases.assign("menu-palette-wide", None);
    assert_eq!(
        appkit::build(&f, "menu-palette").expect_err("missing palette"),
        "no measured case menu-palette-wide"
    );
}

#[test]
fn level_tick_rounding_tiered_thresholds_and_rating_mark_match_records() {
    let (mut f, table) = records();
    let controls = table.at("controls");
    let rating = appkit::build(&f, "rating-bar").expect("measured star");
    compare(&rating, controls.at("rating-bar"));
    assert_eq!(
        f.tokens.borrow().get("star"),
        Some(table.at("glyphs").at("star"))
    );
    let config = appkit::build(&f, "gauge-input").expect("accessory style");
    assert_eq!(config.at("colors").at("mark"), &text("$gaugeMark"));
    assert_eq!(config.at("sizes").at("whole").at("fontSize"), &number(25.2));
    // Only the shared accessory parts and notes come from the external builder.
    let variant = "variant:accessory-linear|accessory-linear-capacity|accessory-circular|accessory-circular-capacity";
    let input = F::object([
        ("config", config),
        ("parts", list([])),
        ("open", list([])),
        ("variant", text(variant)),
    ]);
    let look = appkit::layer(&f, "gauge", input.clone()).expect("capacity gauge");
    let recorded = controls.at("gauge");
    assert_eq!(look.at("defaults"), recorded.at("defaults"));
    assert_eq!(look.at("open").items(), &recorded.at("open").items()[..3]);
    compare(look.at("root").at("when"), recorded.at("root").at("when"));
    compare(
        look.at("root").at("parts"),
        &F::List(recorded.at("root").at("parts").items()[5..].to_vec()),
    );
    for token in ["levelMinor", "levelMajor", "gaugeMark"] {
        assert_eq!(
            f.tokens.borrow().get(token),
            Some(table.at("colors").at(token)),
            "{token}"
        );
    }
    f.cases.assign("gauge.continuous-none", None);
    assert_eq!(
        appkit::layer(&f, "gauge", input).expect_err("missing gauge shape"),
        "no measured case gauge.continuous-none"
    );
}

#[test]
fn segment_dividers_combo_arrows_and_tab_orientations_match_records() {
    let (mut f, table) = records();
    for kind in [
        "segmented-control",
        "segment",
        "split-button",
        "tab-bar",
        "tab-bar-item",
        "page",
    ] {
        let look = appkit::build(&f, kind).expect("segmented control or tab view");
        let look = with_width_rule(kind, look);
        compare(&look, table.at("controls").at(kind));
    }
    let tokens = f.tokens.borrow();
    for size in ["mini", "small", "regular", "large", "extra-large"] {
        let name = format!("combo-arrow-{size}");
        assert_eq!(
            tokens.get(&name),
            Some(table.at("glyphs").at(&name)),
            "{name}"
        );
    }
    for name in ["sideTabTrack", "windowTabLight"] {
        assert_eq!(
            tokens.get(name),
            Some(table.at("colors").at(name)),
            "{name}"
        );
    }
    drop(tokens);
    f.cases.assign("page.bottom-small", None);
    assert_eq!(
        appkit::build(&f, "page").expect_err("no bottom box"),
        "no measured case page.bottom-small"
    );
    f.cases.assign("segmented-control-mini", None);
    assert_eq!(
        appkit::build(&f, "segment").expect_err("missing control"),
        "no measured case segmented-control-mini"
    );
}
