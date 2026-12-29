//! GTK values, selectors, method calls and resets through the style converter.
use super::*;

/// A fact from `[path, value, more]`.
fn fact(row: &V) -> V {
    let path = &row[0];
    let mut out = json!({"platform":"GTK","path":path,"value":row[1]});
    if let Some(more) = row.get(2) {
        out = with(&out, more.clone());
    }
    out["from"] = json!({"syntax":"inline","text":path,
        "location":{"file":"view.ui","line":1,"column":1,"start":0,"end":1}});
    out
}
fn facts(rows: &V) -> V {
    list(rows).iter().map(fact).collect()
}
fn convert_near(rows: V, around: V) -> V {
    call(
        "offline-styles.convertElement",
        json!([facts(&rows), undefined(), {"around":facts(&around)}]),
    )
}
fn convert(rows: V) -> V {
    convert_near(rows, json!([]))
}
/// The last value of every property. Nothing may be unresolved.
fn styles(result: &V) -> V {
    assert!(
        absent(result, "unresolvedStyle") || result["unresolvedStyle"] == json!([]),
        "{result}"
    );
    let mut out = json!({});
    for item in list(&result["style"]) {
        let name = item["property"].as_str().expect("property");
        out[name] = item["value"]
            .get("value")
            .cloned()
            .unwrap_or_else(undefined);
    }
    out
}
fn unresolved(result: &V) -> bool {
    !list(&result["unresolvedStyle"]).is_empty()
}
fn places(result: &V) -> Vec<&V> {
    list(&result["parts"])
        .iter()
        .map(|part| &part["on"])
        .collect()
}

#[test]
fn numeric_gtk_values_and_c_constants_reach_the_same_declarations_as_the_sdk_nicks() {
    let cases = [
        (
            "Box.baseline-position",
            0,
            "GTK_BASELINE_POSITION_TOP",
            "top",
        ),
        (
            "ScrolledWindow.window-placement",
            1,
            "GTK_CORNER_BOTTOM_LEFT",
            "bottom-left",
        ),
        ("Popover.position", 3, "GTK_POS_BOTTOM", "bottom"),
        ("MenuButton.direction", 0, "GTK_ARROW_UP", "up"),
        (
            "Picture.content-fit",
            3,
            "GTK_CONTENT_FIT_SCALE_DOWN",
            "scale-down",
        ),
        ("Label.ellipsize", 3, "PANGO_ELLIPSIZE_END", "end"),
        ("Label.wrap-mode", 0, "PANGO_WRAP_WORD", "word"),
        ("TextView.wrap-mode", 0, "GTK_WRAP_NONE", "none"),
        (
            "CellRendererText.alignment",
            1,
            "PANGO_ALIGN_CENTER",
            "center",
        ),
        ("TextTag.style", 2, "PANGO_STYLE_ITALIC", "italic"),
        (
            "Settings.gtk-font-rendering",
            0,
            "GTK_FONT_RENDERING_AUTOMATIC",
            "automatic",
        ),
    ];
    let rows = run(cases
        .iter()
        .flat_map(|(path, number, constant, nick)| {
            [json!(nick), json!(number), json!(constant)]
                .map(|value| convert(json!([[path, value]])))
        })
        .collect());
    let (results, rest) = rows.as_chunks::<3>();
    assert_eq!((results.len(), rest.len()), (11, 0));
    for ([nick, number, constant], (path, ..)) in results.iter().zip(&cases) {
        assert_ne!(styles(value(nick)), json!({}), "{path}");
        assert_eq!(value(number), value(nick), "{path}");
        assert_eq!(value(constant), value(nick), "{path}");
    }
}

#[test]
fn nested_box_arguments_keep_indices_unitless_and_orientation_decides_the_missing_baseline() {
    let boxed = |orientation: V, index: i32| {
        convert(
            json!([["Widget.layout-manager",{"api":"Gtk.BoxLayout","args":{
                "orientation":orientation,"baseline-position":0,"baseline-child":index,"spacing":7
            }}]]),
        )
    };
    let rows = run(vec![
        boxed(json!(1), -1),
        boxed(json!(0), -1),
        boxed(json!("GTK_ORIENTATION_VERTICAL"), 0),
        convert(json!([["Label.natural-wrap-mode", 0]])),
        convert_near(
            json!([["Label.natural-wrap-mode",2],["Widget.halign",1,{"parent":"vertical"}]]),
            json!([["Pango.Layout.word-wrapped-width", 87]]),
        ),
        convert(json!([["Label.natural-wrap-mode", 3]])),
    ]);
    assert_eq!(
        styles(value(&rows[0])),
        json!({"display":"flex","direction":"column","baselineGroupPosition":"top",
            "baselineChild":"none","gap":7})
    );
    assert_eq!(styles(value(&rows[1]))["baselineChild"], "auto");
    assert_eq!(styles(value(&rows[2]))["baselineChild"], 0);
    assert_eq!(styles(value(&rows[3])), json!({}));
    assert_eq!(styles(value(&rows[4]))["maxWidth"], 87);
    assert!(unresolved(value(&rows[5])));
}

#[test]
fn show_flags_and_tab_alignment_preserve_zero_text_direction_and_missing_inputs() {
    let marks = |value: V| convert(json!([["TextTag.show-spaces", value]]));
    let tabs = json!({"positionsInPixels":false,"tabs":[
        {"alignment":0,"location":10240},{"alignment":"PANGO_TAB_RIGHT","location":20480},
        {"alignment":2,"location":30720},{"alignment":"Pango.TabAlign.DECIMAL","location":40960}
    ]});
    let mut steps = vec![
        marks(json!(0)),
        marks(json!(7)),
        marks(json!("PANGO_SHOW_SPACES | PANGO_SHOW_LINE_BREAKS")),
        marks(json!(3)),
        convert(json!([["Label.tabs",tabs,{"direction":"rtl"}]])),
        convert(json!([["Label.tabs", tabs]])),
        convert(json!([["TextTag.tabs", null]])),
    ];
    for bad in [
        json!(8),
        json!(-1),
        json!(0.25),
        json!("none|spaces"),
        json!(["spaces", "unknown"]),
    ] {
        steps.push(marks(bad));
    }
    let rows = run(steps);
    let shown = |at: usize| styles(value(&rows[at]))["invisibleCharacterMarks"].clone();
    assert_eq!(shown(0), "none");
    assert_eq!(shown(1), "spaces tabs separators line-breaks ignorables");
    assert_eq!(value(&rows[2]), value(&rows[3]));
    assert_eq!(
        styles(value(&rows[4]))["tabStops"],
        "end 10px, start 20px, center 30px, decimal 40px"
    );
    assert!(unresolved(value(&rows[5])));
    assert_eq!(styles(value(&rows[6]))["tabStops"], "none");
    assert_eq!(rows[7..].len(), 5);
    for row in &rows[7..] {
        assert!(unresolved(value(row)), "{row}");
    }
}

#[test]
fn the_chooser_accepts_flag_lists_but_the_dialog_only_accepts_a_single_level() {
    let chooser = |value: V| convert(json!([["FontChooser.level", value]]));
    let dialog = |value: i32| convert(json!([["FontDialogButton.level", value]]));
    let rows = run(vec![
        chooser(json!(["GTK_FONT_CHOOSER_LEVEL_STYLE", "size"])),
        chooser(json!(3)),
        chooser(json!(0)),
        chooser(json!(16)),
        dialog(4),
        dialog(2),
    ]);
    assert_eq!(value(&rows[0]), value(&rows[1]));
    assert_eq!(
        places(value(&rows[2])),
        ["faces", "size", "variations", "features"]
    );
    assert!(unresolved(value(&rows[3])));
    assert!(unresolved(value(&rows[4])));
    assert_eq!(places(value(&rows[5])), ["dialog/features"]);
}

#[test]
fn provider_order_breaks_specificity_ties_independently_of_class_and_fact_order() {
    // The order of the selectors matters, so write them one at a time.
    let mut steps = vec![hold("sheet", json!({}))];
    for (selector, width) in [
        ("button.suggested-action.pill", 86),
        (".pill", 40),
        ("button.pill, .pill", 61),
        ("button", 24),
        (".suggested-action", 54),
        (".other > button", 200),
        ("button:hover", 300),
        ("entry.pill", 400),
    ] {
        let rule = json!([["min-width",width,{"unit":"px"}]]);
        steps.push(set(reference("sheet"), selector, rule));
    }
    let start = steps.len();
    let near = |rows: V| convert_near(rows, json!([["CssProvider.rules", reference("sheet")]]));
    for classes in [
        json!(["pill", "suggested-action"]),
        json!(["suggested-action", "pill"]),
    ] {
        let class = json!(["Widget.css-classes", classes]);
        let name = json!(["Widget.css-name", "button"]);
        steps.push(near(json!([class, name])));
        steps.push(near(json!([name, class])));
        steps.push(near(json!([class])));
    }
    steps.push(near(json!([
        ["Widget.css-name", "button"],
        ["Widget.css-classes",["pill"],{"on":"icon"}]
    ])));
    let rows = run(steps);
    let (cases, split) = rows[start..].as_chunks::<3>();
    assert_eq!((cases.len(), split.len()), (2, 1));
    for [first, turned, alone] in cases {
        for row in [first, turned] {
            let result = value(row);
            assert_eq!(styles(result)["minWidth"], 86);
            let style = list(&result["style"]);
            let widths: Vec<_> = style.iter().map(|item| &item["value"]["value"]).collect();
            assert_eq!(widths, [24, 40, 54, 61, 86]);
            assert_eq!(style[4]["from"]["text"], "Widget.css-classes");
        }
        assert_eq!(styles(value(alone))["minWidth"], 54);
    }
    let split = value(&split[0]);
    assert_eq!(styles(split)["minWidth"], 24);
    assert_eq!(styles(&split["parts"][0])["minWidth"], 61);
    assert_eq!(split["parts"][0]["on"], "icon");
}

#[test]
fn gtk_method_arguments_reach_the_same_parts_and_dependent_properties_as_direct_writes() {
    let rows = run(vec![
        convert(json!([
            ["Label.set_lines",3,{"owner":"Gtk.Label"}],
            ["Label.set_ellipsize",{"api":"Pango.EllipsizeMode.END"}],
            ["Label.set_xalign", 0.5]
        ])),
        convert(json!([
            ["CellRenderer.set_padding",{"xpad":2,"ypad":4},{"owner":"GtkCellRendererText"}],
            ["CellRenderer.set_alignment",{"xalign":0.5,"yalign":1}],
            ["CellRenderer.set_fixed_size",{"width":32,"height":16}]
        ])),
        convert(json!([["FontChooser.set_font_desc",{"weight":700},
            {"owner":"GtkFontButton","on":"box","state":"hover"}]])),
    ]);
    let label = value(&rows[0]);
    assert_eq!(styles(label)["maxLines"], 3);
    assert_eq!(styles(label)["textAlign"], "center");
    let lines = list(&label["style"])
        .iter()
        .find(|item| item["property"] == "maxLines")
        .expect("lines");
    assert_eq!(lines["from"]["text"], "Label.set_lines");
    assert_eq!(
        styles(value(&rows[1])),
        json!({"paddingStart":2,"paddingEnd":2,"paddingTop":4,"paddingBottom":4,
            "justifyContent":"center","alignItems":"end","width":32,"height":16,
            "boxSizing":"border-box"})
    );
    let part = &value(&rows[2])["parts"][0];
    assert_eq!(part["on"], "box/preview");
    assert_eq!(part["state"], "hover");
    assert_eq!(styles(part)["fontWeight"], 700);
}

#[test]
fn gtk_later_writes_clear_only_the_affected_member_part_and_state() {
    let rows = run(vec![
        convert(json!([
            ["Widget.set_size_request",{"width":80,"height":30}],
            ["Widget.width-request", -1],
            ["Widget.set_visible", false],
            ["Widget.visible", true],
            ["Widget.set_visible",false,{"state":"disabled","on":"icon"}],
            ["Widget.visible",false,{"state":"hover"}],
            ["Widget.set_visible",true,{"state":"hover"}]
        ])),
        convert(json!([
            ["Label.set_attributes",[{"type":"weight","value":700}]],
            ["Label.set_attributes", null]
        ])),
        convert(json!([
            ["Paned.position",12,{"unit":"dp"}],
            ["Paned.set_position", -1]
        ])),
    ]);
    let result = value(&rows[0]);
    assert_eq!(
        styles(result),
        json!({"minHeight":30,"boxSizing":"border-box"})
    );
    let parts = list(&result["parts"]);
    let disabled = parts
        .iter()
        .position(|part| part["state"] == "disabled")
        .expect("a disabled part");
    assert_eq!(parts[disabled]["on"], "icon");
    assert_eq!(styles(&parts[disabled])["display"], "none");
    for (at, part) in parts.iter().enumerate() {
        assert!(at == disabled || list(&part["style"]).is_empty(), "{part}");
    }
    assert_eq!(styles(value(&rows[1])), json!({}));
    assert_eq!(styles(value(&rows[2])), json!({}));
}

#[test]
fn a_malformed_gtk_call_cannot_contribute_a_partial_pair_or_a_guessed_default() {
    let cases = [
        json!(["Widget.set_size_request",{"width":44}]),
        json!(["Widget.set_size_request",{"width":44,"height":-3}]),
        json!(["CellRenderer.set_padding",{"xpad":4,"ypad":3.5}]),
        json!(["Widget.set_margin_top",12,{"owner":"GtkGridLayout"}]),
        json!(["Label.set_attributes",[{"type":"weight","value":700}],{"owner":"GtkEntry"}]),
        json!(["Widget.set_opacity", undefined()]),
        json!(["Label.set_wrap_mode", "GTK_WRAP_CHAR"]),
    ];
    let rows = run(cases.iter().map(|item| convert(json!([item]))).collect());
    for (row, item) in rows.iter().zip(&cases) {
        let result = value(row);
        assert!(unresolved(result), "{item}");
        for style in list(&result["style"]) {
            assert_eq!(style["value"]["kind"], "unresolved", "{item}");
        }
    }
}
