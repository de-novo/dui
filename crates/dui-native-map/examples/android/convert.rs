//! Conversions of Android view attributes and Jetpack Compose inputs.
use super::registry::{Theme, all, convert, fact, gap, pairs, problems};
use super::*;

fn len(value: impl Into<V>, unit: &str) -> V {
    json!({"kind": "length", "value": value.into(), "unit": unit})
}

fn in_dp(value: impl Into<V>) -> V {
    len(value, "dp")
}

fn color(value: &str) -> V {
    json!({"kind": "color", "value": value})
}

fn keyword(value: &str) -> V {
    json!({"kind": "keyword", "value": value})
}

fn number(value: impl Into<V>) -> V {
    json!({"kind": "number", "value": value.into()})
}

fn winner<'a>(made: &'a V, property: &str) -> &'a V {
    &last(made, property)["value"]
}

/// Each named property has this value, and one that is null is not declared.
#[track_caller]
fn wins(made: &V, expected: V) {
    for (property, value) in expected.as_object().expect("properties") {
        check(winner(made, property), value, property);
    }
}

fn clean(made: &V) {
    let open = problems(made);
    assert!(open.is_empty(), "{open:?}");
}

/// An attribute with its value and, for a measure, its unit.
type Given<'a> = (&'a str, V, Option<&'a str>);

fn attributes_with(rows: &[Given], more: V) -> V {
    let facts: Vec<_> = rows
        .iter()
        .map(|(name, value, unit)| {
            let unit = unit.map(V::from);
            let path = format!("R.attr.{name}");
            let fact = fact("Android", &path, value.clone(), unit.as_ref());
            with(fact, more.clone())
        })
        .collect();
    convert(&facts, Theme::None, true)
}

fn attributes(rows: &[Given]) -> V {
    attributes_with(rows, json!({}))
}

fn attribute(name: &str, value: impl Into<V>) -> V {
    attributes(&[(name, value.into(), None)])
}

fn chain_in(rows: &[(&str, V)], theme: Theme) -> V {
    let facts: Vec<_> = rows
        .iter()
        .map(|(path, value)| {
            let path = format!("androidx.compose.{path}");
            fact("Compose", &path, value.clone(), None)
        })
        .collect();
    convert(&facts, theme, false)
}

fn chain(rows: &[(&str, V)]) -> V {
    chain_in(rows, Theme::Light)
}

/// Compose facts whose value has a unit.
fn measured(rows: &[Given]) -> V {
    let facts: Vec<_> = rows
        .iter()
        .map(|(path, value, unit)| {
            let unit = unit.map(V::from);
            let path = format!("androidx.compose.{path}");
            fact("Compose", &path, value.clone(), unit.as_ref())
        })
        .collect();
    convert(&facts, Theme::Light, false)
}

fn api(path: &str) -> V {
    json!({"api": format!("androidx.compose.{path}")})
}

fn api_with(path: &str, args: V) -> V {
    with(api(path), json!({"args": args}))
}

fn rounded(size: V) -> V {
    let path = "foundation.shape.RoundedCornerShapeKt.RoundedCornerShape";
    v(api_with(path, json!({"size": size})))
}

fn ink() -> V {
    v(json!([1, 2, 3, 255]))
}

const BACKGROUND: &str = "foundation.BackgroundKt.background";
const DP: Option<&str> = Some("dp");

#[test]
fn physical_android_sides_need_the_text_direction_unless_both_sides_are_equal() {
    let margins = |right: i32| {
        [
            ("layout_marginLeft", json!(8), DP),
            ("layout_marginRight", json!(right), DP),
        ]
    };
    wins(
        &attributes(&margins(4)),
        json!({"marginStart": in_dp(8), "marginEnd": in_dp(4)}),
    );
    wins(
        &attributes_with(&margins(4), json!({"direction": "rtl"})),
        json!({"marginStart": in_dp(4), "marginEnd": in_dp(8)}),
    );
    let unknown = json!({"direction": undef()});
    let open = attributes_with(&margins(4), unknown.clone());
    same!(open["style"], []);
    assert!(problems(&open).iter().all(|r| r.contains("text direction")));
    wins(
        &attributes_with(&margins(8), unknown),
        json!({"marginStart": in_dp(8), "marginEnd": in_dp(8)}),
    );
}

#[test]
fn a_shape_drawable_strokes_the_middle_of_its_outline() {
    // GradientDrawable insets the rectangle by half the stroke and rounds that inset outline.
    let made = attribute(
        "background",
        json!({
            "drawable": "shape", "solid": [255, 255, 255, 255], "corners": {"radius": dp(8)},
            "stroke": {"width": dp(1), "color": [0, 1, 254, 255]}
        }),
    );
    clean(&made);
    wins(
        &made,
        json!({"background": color("#ffffffff"), "borderTopLeftRadius": in_dp(8.5)}),
    );
    assert_eq!(
        winner(&made, "boxShadow")["value"],
        "inset 0px 0px 0px 1px #0001feff"
    );
}

#[test]
fn android_views_raise_turn_and_fit_their_text_as_the_sdk_documents() {
    // View: "The visual z position of this view" is elevation plus translationZ.
    let raised = [("elevation", json!(4), DP), ("translationZ", json!(2), DP)];
    wins(&attributes(&raised), json!({"elevation": in_dp(6)}));
    // R.attr lightY, lightZ and lightRadius: the window has the light that casts the shadow.
    let light = attributes(&raised[..1]);
    assert_eq!(winner(&light, "elevationLight")["value"], "window");
    // The default camera is 8 inches of 72 points away (Sk3DView).
    same!(
        winner(&attribute("rotationX", 30), "transform")["operations"],
        [
            {"rotate3d": {"x": 1, "y": 0, "z": 0, "degrees": 30}},
            {"perspective": {"distance": {"value": 576, "unit": "px"}}}
        ]
    );
    // TextView: autosize runs from 12sp to 112sp by default.
    wins(
        &attributes(&[
            ("autoSizeTextType", json!("uniform"), None),
            ("autoSizeMaxTextSize", json!(40), Some("sp")),
        ]),
        json!({
            "textFit": keyword("grow-shrink"), "textFitMinimumSize": len(12, "sp"),
            "textFitMaximumSize": len(40, "sp")
        }),
    );
    // An attribute of the view wins over the same one in its text appearance.
    let appearance = json!({"textColor": ink(), "textSize": sp(20)});
    wins(
        &attributes(&[
            ("textAppearance", appearance, None),
            ("textSize", json!(14), Some("sp")),
        ]),
        json!({"color": color("#010203ff"), "fontSize": len(14, "sp")}),
    );
}

#[test]
fn an_android_state_list_gives_each_state_its_first_matching_item() {
    let made = attribute(
        "textColor",
        json!({"selector": [
            {"states": ["-enabled"], "value": [1, 1, 1, 255]},
            {"states": ["pressed"], "value": [2, 2, 2, 255]},
            {"states": [], "value": [3, 3, 3, 255]}
        ]}),
    );
    let states: Vec<_> = all(&made)
        .iter()
        .map(|part| json!([part["state"], part["style"][0]["value"]["value"]]))
        .collect();
    same!(
        states,
        [
            [null, "#030303ff"],
            ["disabled", "#010101ff"],
            ["pressed", "#020202ff"]
        ]
    );
}

#[test]
fn android_xml_reads_owners_containers_flags_and_theme_attributes() {
    let xml = r##"<LinearLayout xmlns:a="http://schemas.android.com/apk/res/android" a:orientation="vertical"
  a:layoutDirection="rtl" a:gravity="center_horizontal" a:background="?android:attr/colorBackground">
  <TextView a:layout_gravity="left" a:gravity="center" a:textStyle="italic|bold" a:singleLine="true"
    a:layout_marginLeft="8dp" a:background="@null" a:textColor="?colorPrimary"/>
  <EditText a:inputType="textPassword" a:hint="x"/>
  <Switch a:checked="true" a:thumbTint="#ff0000"/>
</LinearLayout>"##;
    let values = json!({"values": {"R.attr.colorBackground": ink()}});
    let rows = call("androidLayout", json!(["l.xml", xml, values]));
    let [root, text, field, toggle] = [0, 1, 2, 3].map(|i| &rows[i]);
    wins(
        root,
        json!({
            "direction": keyword("column"), "alignItems": keyword("center"),
            "background": color("#010203ff")
        }),
    );
    wins(
        text,
        json!({
            "alignSelf": keyword("end"), "textAlign": keyword("center"),
            "fontWeight": number(700), "fontStyle": keyword("italic"), "maxLines": number(1),
            "marginEnd": in_dp(8)
        }),
    );
    same!(
        each(&text["unresolvedStyle"], "/text"),
        ["a:textColor=\"?colorPrimary\""]
    );
    wins(field, json!({"textMask": keyword("disc")}));
    let hint = "http://schemas.android.com/apk/res/android hint";
    assert_eq!(field["attributes"][hint], "x");
    assert_eq!(toggle["control"]["kind"], "switch");
    wins(toggle, json!({"controlThumbColor": color("#ff0000ff")}));
}

#[test]
fn compose_modifiers_convert_in_the_order_of_the_chain() {
    let padding = "foundation.layout.PaddingKt.padding";
    let alpha = "ui.draw.AlphaKt.alpha";
    let paint = json!({"color": ink()});
    // Padding before the background lies outside it.
    wins(
        &chain(&[
            (padding, json!({"all": dp(8)})),
            (BACKGROUND, paint.clone()),
            (padding, json!({"all": dp(4)})),
        ]),
        json!({
            "marginTop": in_dp(8), "paddingTop": in_dp(4), "background": color("#010203ff")
        }),
    );
    // `alpha` only reaches what comes after it.
    let half = json!(0.5);
    wins(
        &chain(&[
            (alpha, half.clone()),
            (alpha, half.clone()),
            (BACKGROUND, paint.clone()),
        ]),
        json!({"opacity": number(0.25)}),
    );
    let late = problems(&chain(&[(BACKGROUND, paint), (alpha, half)]));
    assert!(late[0].contains("wrapper node"));
    // An outer exact size fixes the constraints of the inner ones, and `requiredSize` ignores them.
    let fill = (
        "foundation.layout.SizeKt.fillMaxWidth",
        json!({"fraction": v(1)}),
    );
    let within = ("foundation.layout.SizeKt.widthIn", json!({"max": dp(600)}));
    let sizes = chain(&[fill.clone(), within.clone()]);
    same!(
        pairs(list(&sizes["style"])),
        [{"property": "width", "value": keyword("fill")}]
    );
    wins(
        &chain(&[within, fill]),
        json!({"maxWidth": in_dp(600), "width": keyword("fill")}),
    );
    let required = chain(&[
        ("foundation.layout.SizeKt.size", json!({"size": dp(40)})),
        (
            "foundation.layout.SizeKt.requiredSize",
            json!({"size": dp(80)}),
        ),
    ]);
    same!(required["style"], []);
    assert!(problems(&required).iter().any(|r| r.contains("overflows")));
    // Each call adds a track.
    let column = "foundation.layout.GridConfigurationScope.column";
    let tracks = |rows: &[Given]| winner(&measured(rows), "gridTemplateColumns")["tracks"].clone();
    let one = json!({"fr": 1});
    same!(
        tracks(&[(column, json!(40), DP), (column, one.clone(), None)]),
        [dp(40), {"fr": 1}]
    );
    // A percentage counts from the space the gaps leave: 0.25 × (size − 2 × 8dp).
    let quarter = api_with(
        "foundation.layout.GridTrackSize.Companion.Percentage",
        json!({"value": v(0.25)}),
    );
    let share = json!({"value": 25, "unit": "percent"});
    let columns = [
        (column, quarter.clone(), None),
        (column, one, None),
        (column, quarter, None),
    ];
    same!(tracks(&columns), [share, {"fr": 1}, share]);
    let mut apart = columns.to_vec();
    let gap = "foundation.layout.GridConfigurationScope.columnGap";
    apart.push((gap, json!(8), DP));
    let less = json!({"sum": [share, dp(-4)]});
    same!(tracks(&apart), [less, {"fr": 1}, less]);
}

#[test]
fn compose_values_follow_the_sdk_colors_shapes_tonal_surfaces_and_text_styles() {
    // Color(0xFF6750A4) reads 32 bits as alpha, red, green and blue.
    let bits = api_with(
        "ui.graphics.ColorKt.Color",
        json!({"color": v(0xff67_50a4_u32)}),
    );
    wins(
        &chain(&[("ui.text.TextStyle.color", bits)]),
        json!({"color": color("#6750a4ff")}),
    );
    // Alpha (4.5 ln(3 + 1) + 2) / 100 of the tint #6750a4 over the surface #fef7ff.
    let tonal = api_with(
        "material3.ColorSchemeKt.surfaceColorAtElevation",
        json!({"elevation": dp(3)}),
    );
    wins(
        &chain(&[("foundation.style.AppearanceScope.background", tonal)]),
        json!({"background": color("#f2e9f8ff")}),
    );
    // The baseline scheme: primary #6750a4 and onPrimary #ffffff.
    let button = chain(&[("material3.ButtonDefaults.buttonColors", json!({}))]);
    wins(
        &button,
        json!({"background": color("#6750a4ff"), "color": color("#ffffffff")}),
    );
    let mut parts = list(&button["parts"]).iter();
    assert!(parts.any(|part| part["state"] == "disabled"));
    // Body large: 16sp on 24sp lines with 0.5sp tracking.
    let text = "material3.TextKt.Text";
    let style = json!({"style": api("material3.Typography.bodyLarge")});
    wins(
        &chain(&[(text, with(style.clone(), json!({"color": ink()})))]),
        json!({
            "color": color("#010203ff"), "fontSize": len(16, "sp"),
            "lineHeight": len(24, "sp"), "letterSpacing": len(0.5, "sp"),
            "leadingDistribution": number(0.5), "fontExtentPadding": keyword("none")
        }),
    );
    let themeless = chain_in(&[(text, style)], Theme::Own(json!({})));
    same!(themeless["style"], []);
    assert_eq!(problems(&themeless).len(), 1);
    // `border` draws inside the shape.
    let border = json!({"width": dp(2), "color": ink(), "shape": rounded(dp(8))});
    wins(
        &chain(&[("foundation.BorderKt.border", border)]),
        json!({
            "outlineWidth": in_dp(2), "outlineOffset": in_dp(-2),
            "outlineColor": color("#010203ff"), "borderTopLeftRadius": in_dp(8)
        }),
    );
    // A quarter of the smaller side, which a clip cannot hold.
    let quarter = rounded(json!({"value": 25, "unit": "percent"}));
    let share = chain(&[(BACKGROUND, json!({"color": ink(), "shape": quarter}))]);
    clean(&share);
    let rows = all(&share).into_iter();
    let rows: Vec<_> = rows.flat_map(|part| list(&part["style"])).collect();
    let held = json!({"style": rows});
    wins(&held, json!({"borderTopLeftRadius": len(25, "percent")}));
    assert_eq!(winner(&held, "cornerRadiusBasis")["value"], "short-side");
    let clipped = chain(&[("ui.draw.ClipKt.clip", json!({"shape": quarter}))]);
    assert!(problems(&clipped).iter().any(|reason| gap(reason)));
}

#[test]
fn a_layout_of_shared_elements_paints_their_overlay_at_its_own_end() {
    let path = "animation.SharedTransitionScopeKt.SharedTransitionLayout";
    let layout = chain(&[(path, json!({}))]);
    clean(&layout);
    wins(&layout, json!({"topLayerScope": keyword("painted")}));
}

#[test]
fn every_field_of_a_graphics_layer_converts_together() {
    let layer = measured(&[
        ("ui.graphics.layer.GraphicsLayer.scaleX", json!(2), None),
        ("ui.graphics.layer.GraphicsLayer.scaleY", json!(1), None),
        ("ui.graphics.layer.GraphicsLayer.rotationZ", json!(15), None),
        (
            "ui.graphics.layer.GraphicsLayer.translationX",
            json!(4),
            Some("px"),
        ),
    ]);
    clean(&layer);
    // RenderProperties multiplies the translation, the rotation and the scale, so the content
    // scales first.
    same!(
        winner(&layer, "transform")["operations"],
        [
            {"scale": {"x": 2, "y": 1}},
            {"rotate": {"degrees": 15}},
            {"translate": {"x": {"value": 4, "unit": "px"}, "y": {"value": 0, "unit": "px"}}}
        ]
    );
}

#[test]
fn android_popups_scroll_bars_cursors_menu_items_and_foregrounds_follow_r_attr() {
    // R.attr: overlapAnchor is "whether the popup window should overlap its anchor view";
    // verticalScrollbarPosition "determines which side the vertical scroll bar should be placed
    // on"; cursorVisible "makes the cursor visible (the default) or invisible".
    // showAsAction: `never` puts the item in the overflow menu, `always` in the bar; `ifRoom`
    // depends on the room the bar has.
    // foreground: "the drawable to draw over the content", as one layer over the whole box.
    let scrim = json!([0, 0, 0, 128]);
    let layers = json!([{"paint": {"kind": "solid", "color": "#00000080"}}]);
    let scrollbar = "verticalScrollbarPosition";
    for (name, value, property, expected) in [
        (
            "overlapAnchor",
            json!(true),
            "anchorPlacement",
            keyword("over"),
        ),
        (
            scrollbar,
            json!("left"),
            "scrollbarPlacement",
            keyword("left"),
        ),
        (
            scrollbar,
            json!("defaultPosition"),
            "scrollbarPlacement",
            keyword("auto"),
        ),
        (
            "cursorVisible",
            json!(false),
            "caretColor",
            color("#00000000"),
        ),
        (
            "showAsAction",
            json!("never"),
            "slotPlacement",
            keyword("overflow"),
        ),
        (
            "showAsAction",
            json!("always"),
            "slotPlacement",
            keyword("end"),
        ),
        (
            "foreground",
            scrim.clone(),
            "foregroundLayers",
            json!({"kind": "fillLayers", "layers": layers}),
        ),
    ] {
        same!(winner(&attribute(name, value), property), expected);
    }
    clean(&attribute("overlapAnchor", false));
    assert_eq!(problems(&attribute("showAsAction", "ifRoom")).len(), 1);
    let rounded = json!({"drawable": "shape", "solid": scrim, "corners": {"radius": dp(8)}});
    assert_eq!(problems(&attribute("foreground", rounded)).len(), 1);
    // View.setForegroundTintMode: "The default mode is SRC_IN", so the tint keeps the alpha.
    let layer = |given: &[Given]| {
        let mut rows = vec![("foreground", scrim.clone(), None)];
        rows.extend_from_slice(given);
        let made = attributes(&rows);
        same!(made["unresolvedStyle"], []);
        first(&made, "foregroundLayers")["value"].clone()
    };
    let tint = |alpha: i32| ("foregroundTint", json!([255, 0, 0, alpha]), None);
    let painted = |value: V| value["layers"][0]["paint"]["color"].clone();
    assert_eq!(painted(layer(&[tint(255)])), "#ff000080");
    let mode = ("foregroundTintMode", json!("src_over"), None);
    assert_eq!(painted(layer(&[tint(128), mode])), "#aa0000c0");
    // A color has no size of its own, so a gravity other than fill draws nothing.
    let gravity = ("foregroundGravity", json!("center"), None);
    same!(layer(&[gravity]), keyword("none"));
}

#[test]
fn compose_tooltip_and_menu_position_providers_name_a_side_of_the_anchor() {
    // TooltipDefaults: `rememberTooltipPositionProvider(positioning: TooltipAnchorPosition,
    // spacingBetweenTooltipAndAnchor: Dp)`; Above "places the tooltip above the anchor", and the
    // spacing lies between the tooltip and the anchor, so it is the margin toward the anchor.
    let placed = |positioning: &str| {
        let given = json!({
            "positioning": v(positioning), "spacingBetweenTooltipAndAnchor": dp(4)
        });
        let path = "material3.TooltipDefaults.rememberTooltipPositionProvider";
        chain(&[(path, given)])
    };
    wins(
        &placed("Above"),
        json!({"anchorPlacement": keyword("top"), "marginBottom": in_dp(4), "marginTop": null}),
    );
    // Left ignores the layout direction, so its gap is on the physical right side.
    for (positioning, side) in [("Start", "start"), ("Left", "left")] {
        wins(
            &placed(positioning),
            json!({"anchorPlacement": keyword(side), "marginEnd": in_dp(4)}),
        );
    }
    clean(&placed("Left"));
    // The deprecated providers place the tooltip as Above does.
    wins(
        &chain(&[(
            "material3.TooltipDefaults.rememberPlainTooltipPositionProvider",
            json!({"spacingBetweenTooltipAndAnchor": dp(8)}),
        )]),
        json!({"anchorPlacement": keyword("top"), "marginBottom": in_dp(8)}),
    );
    // MenuDefaults: `rememberDropdownMenuPopupPositionProvider(dropdownMenuAnchorPosition,
    // offset: DpOffset = DpOffset(0.dp, 0.dp))`; the offset moves the final position.
    let at = |position: &str, x: i32| {
        let given = json!({
            "dropdownMenuAnchorPosition": v(position), "offset.x": dp(x), "offset.y": dp(0)
        });
        let path = "material3.MenuDefaults.rememberDropdownMenuPopupPositionProvider";
        chain(&[(path, given)])
    };
    wins(
        &at("Below", 0),
        json!({"anchorPlacement": keyword("bottom")}),
    );
    wins(&at("End", 0), json!({"anchorPlacement": keyword("end")}));
    assert_eq!(problems(&at("Below", 8)).len(), 1);
}

#[test]
fn the_minimum_interactive_size_a_compose_composition_provides() {
    // developer.android.com LocalMinimumInteractiveComponentSize: Material 3 components that take
    // input grow their frame to it; 48.dp by default, and Dp.Unspecified (0) turns it off.
    let path = "material3.InteractiveComponentSizeKt.LocalMinimumInteractiveComponentSize";
    for size in [48, 40] {
        wins(
            &measured(&[(path, json!(size), DP)]),
            json!({"minInteractiveSize": in_dp(size)}),
        );
    }
}

#[test]
fn text_color_highlight_folds_only_the_selection_background_onto_the_text() {
    let base = ("background", json!([255, 255, 255, 255]), None);
    let omitted = attributes(std::slice::from_ref(&base));
    same!(
        pairs(list(&omitted["style"])),
        [{"property": "background", "value": color("#ffffffff")}]
    );
    let tint = json!([0, 128, 255, 102]);
    let appearance = json!({"textColorHighlight": v(tint.clone())});
    for entry in [
        ("textColorHighlight", tint, None),
        ("textAppearance", appearance, None),
    ] {
        let made = attributes(&[base.clone(), entry]);
        clean(&made);
        assert!(made["parts"].is_null());
        let rows = list(&made["style"]).iter();
        let (selected, own): (Vec<_>, Vec<_>) = rows.partition(|d| known(&d["when"]));
        same!(own, omitted["style"]);
        let selected: Vec<_> = selected
            .iter()
            .map(|d| json!([d["property"], d["value"], d["when"]]))
            .collect();
        same!(
            selected,
            [["background", color("#0080ff66"), {"highlight": "selection"}]]
        );
    }
}

#[test]
fn a_drawable_cannot_leak_paint_or_geometry_into_the_text_selection() {
    let solid = json!([17, 34, 51, 128]);
    let shape = json!({
        "drawable": "shape", "solid": solid, "corners": {"radius": dp(8)},
        "stroke": {"width": dp(2), "color": [255, 0, 0, 255]}
    });
    let gradient = json!({"type": "linear", "startColor": solid, "endColor": [0, 0, 0, 255]});
    let handle = attribute("textSelectHandle", shape.clone());
    clean(&handle);
    let part = &handle["parts"][0];
    assert_eq!(part["on"], "selectionHandle");
    wins(
        part,
        json!({"background": color("#11223380"), "borderTopLeftRadius": in_dp(9)}),
    );
    for value in [
        shape,
        json!({"drawable": "image", "path": "res/drawable/hero.png"}),
        json!({"drawable": "shape", "gradient": gradient}),
        json!([0, 0, 256, 255]),
        json!([10, 20, 30]),
        json!("@color/missing"),
    ] {
        let made = attribute("textColorHighlight", value);
        same!(made["style"], []);
        assert!(made["parts"].is_null());
        assert_eq!(list(&made["unresolvedStyle"]).len(), 1);
    }
}

#[test]
fn text_view_highlight_accepts_xml_colors_and_color_references_including_alpha() {
    let read = |reference: &str| {
        let accent = v(json!([17, 34, 51, 128]));
        let icon = v(json!({"drawable": "image", "path": "res/drawable/icon.xml"}));
        let options = json!({
            "values": {"R.attr.colorAccent": accent},
            "resources": {"$lookup": {"@color/accent": accent, "@drawable/icon": icon}}
        });
        let xml = format!(
            "<TextView xmlns:a=\"http://schemas.android.com/apk/res/android\" \
             a:textColorHighlight=\"{reference}\"/>"
        );
        call("androidLayout", json!(["label.xml", xml, options]))[0].take()
    };
    for reference in ["#80112233", "@color/accent", "?android:attr/colorAccent"] {
        let made = read(reference);
        clean(&made);
        let rows = list(&made["style"]).iter();
        let selection: Vec<_> = rows
            .filter(|d| d["when"]["highlight"] == "selection")
            .collect();
        same!(
            pairs(selection.iter().copied()),
            [{"property": "background", "value": color("#11223380")}]
        );
        assert!(word(&selection[0]["from"]["text"]).contains(reference));
    }
    for reference in ["@color/missing", "@drawable/icon"] {
        let made = read(reference);
        assert_eq!(problems(&made).len(), 1);
        let rows = all(&made).into_iter();
        let mut rows = rows.flat_map(|part| list(&part["style"]));
        assert!(!rows.any(|d| {
            let text = d["from"]["text"].as_str().unwrap_or("");
            known(&d["when"]["highlight"]) || text.starts_with("a:textColorHighlight")
        }));
    }
}

#[test]
fn a_bad_foreground_leaves_the_background_and_both_source_locations_intact() {
    let source = |text: &str, line: i32, start: i32| {
        let location = json!({
            "file": "screen.xml", "line": line, "column": 3, "start": start, "end": start + 10
        });
        json!({"syntax": "inline", "text": text, "location": location})
    };
    let background = source("background", 12, 310);
    let foreground = source("foreground", 13, 330);
    let paint = json!({"drawable": "shape", "solid": [0, 80, 120, 180]});
    let bad = json!({"drawable": "image", "path": "../bad.png"});
    let facts = [
        ("R.attr.background", paint, &background),
        ("R.attr.foreground", bad, &foreground),
    ]
    .map(|(path, value, from)| with(fact("Android", path, value, None), json!({"from": from})));
    let made = convert(&facts, Theme::None, true);
    same!(
        each(&made["style"], "/property"),
        [
            "background",
            "borderTopLeftRadius",
            "borderTopRightRadius",
            "borderBottomRightRadius",
            "borderBottomLeftRadius"
        ]
    );
    for declaration in list(&made["style"]) {
        same!(declaration["from"], background);
    }
    let reason = "The foreground is missing or not resolved, or its tint or gravity has no form in the model";
    same!(
        made["unresolvedStyle"],
        [with(foreground, json!({"reason": reason}))]
    );
}
