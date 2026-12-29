//! The layouts of the measured Android application, with its own resources.
use super::*;

const RES: &str = "scripts/platforms/android-host/app/res";
const DIMENSIONS: &str = "fixtures/android-dimensions/res";
const FIT: &str = "android:autoSizeTextType=\"uniform\"";

/// Resolves the resources of `folder` in the host and reads one layout with them.
fn layout(folder: &str, file: &str, xml: &str, density: Option<f64>) -> V {
    let folder = root().join(folder);
    let density = density.map_or_else(undef, |v| json!(v));
    let options = json!({"direction": "ltr", "resources": {"$reply": [0]}, "density": density});
    batch(vec![
        json!(["scripts/platforms/android-app.mjs#appResources", [folder]]),
        json!(["androidLayout", [file, xml, options]]),
    ])
    .remove(1)
}

fn resource(name: V) -> V {
    let rows = batch(vec![
        json!([
            "scripts/platforms/android-app.mjs#appResources",
            [root().join(RES)]
        ]),
        json!(["invoke", [{"$reply": [0]}, name]]),
    ]);
    rows[1].clone()
}

fn source(name: &str) -> String {
    text(&format!("{RES}/layout/{name}.xml"))
}

fn views(name: &str) -> V {
    layout(RES, "host", &source(name), None)
}

/// Every declaration, converted or open, names the bytes it comes from.
fn located(view: &V, file: &str, xml: &str) {
    let rows = list(&view["style"]).iter().map(|d| &d["from"]);
    for from in rows.chain(list(&view["unresolvedStyle"])) {
        let at = &from["location"];
        assert_eq!(at["file"], file);
        let byte = |key: &str| at[key].as_u64().expect("offset") as usize;
        assert_eq!(xml[byte("start")..byte("end")], *word(&from["text"]));
    }
}

fn mapped(xml: &str, density: Option<f64>) -> V {
    let file = "res/layout/label.xml";
    let view = layout(RES, file, xml, density)[0].take();
    located(&view, file, xml);
    view
}

fn open(view: &V, text: &str, reason: &str) -> bool {
    list(&view["unresolvedStyle"])
        .iter()
        .any(|d| d["text"] == text && d["reason"].as_str().is_some_and(|r| r.contains(reason)))
}

fn length(value: f64, unit: &str) -> V {
    json!({"kind": "length", "value": value, "unit": unit})
}

#[test]
fn the_resources_of_the_application_are_read_as_its_layouts_name_them() {
    let literal = |raw| call("scripts/platforms/android-app.mjs#literal", json!([raw]));
    same!(literal("7dp"), {"value": 7, "unit": "dp"});
    same!(literal("#80112233"), [17, 34, 51, 128]);
    same!(literal("0.5"), 0.5);
    same!(
        each(&resource(json!("@array/sizes"))["value"], "/value"),
        [12, 17, 40]
    );
    assert!(!known(&resource(json!("@drawable/missing"))));
    assert!(!known(&resource(undef())));
}

#[test]
fn each_layout_of_the_application_is_measured_in_both_schemes() {
    let measured = read("rules/controls/measured/android-layouts.v1.json");
    let cases = measured["cases"].as_object().expect("cases");
    let folder = root().join(RES).join("layout");
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .expect("layouts")
        .map(|e| e.expect("layout").file_name().into_string().expect("name"))
        .collect();
    files.sort();
    let mut sources: Vec<_> = cases.values().map(|c| word(&c["source"])).collect();
    sources.sort_unstable();
    assert_eq!(sources, files);
    for case in cases.values() {
        let mut scenes: Vec<_> = case["scenes"].as_object().expect("scenes").keys().collect();
        scenes.sort();
        assert_eq!(scenes, ["dark", "light"]);
    }
}

#[test]
fn a_dashed_stroke_keeps_its_dashes_and_its_fill_ends_in_the_middle_of_the_line() {
    let style = styles(&views("dashed_stroke")[0], plain);
    same!(
        [
            "borderStyle",
            "borderWidth",
            "borderDashLength",
            "borderDashGap"
        ]
        .map(|k| &style[k]),
        ["dashed", 2, 7, 3]
    );
    same!(
        style["fillLayers"]["layers"][0]["position"]["x"]["offset"],
        {"value": -1, "unit": "dp"}
    );
}

#[test]
fn optical_bounds_make_a_view_larger_than_its_layout_says_and_move_all_views_alike() {
    let rows = views("optical_insets");
    let [group, first, second] = [0, 1, 2].map(|i| styles(&rows[i], plain));
    same!(
        [
            &first["width"],
            &first["height"],
            &second["width"],
            &second["height"]
        ],
        [64, 28, 44, 24]
    );
    same!(
        ["paddingStart", "paddingTop", "paddingEnd", "paddingBottom"].map(|k| &group[k]),
        [16, 14, 8, 10]
    );
}

#[test]
fn the_children_of_a_row_stand_on_its_baseline_unless_the_layout_says_otherwise() {
    let rows = views("baseline_child");
    let aligned: V = list(&rows)
        .iter()
        .map(|view| styles(view, plain)["alignSelf"].take())
        .collect();
    same!(aligned, [null, "baseline", "baseline", null, null]);
}

#[test]
fn scroll_indicators_are_flags() {
    let lines = [
        "scroll_indicators",
        "scroll_indicator_end",
        "scroll_indicators_sides",
    ]
    .map(|name| styles(&views(name)[0], plain)["scrollEdgeLine"].take());
    same!(lines, ["top bottom", "end", "start end"]);
}

// Follow the measured fit comparison's application path. The resource
// resolver supplies dimensions, and the screen supplies the scale.
#[test]
fn the_app_passes_device_density_through_xml_fitting_without_changing_sp_defaults() {
    let xml = format!("<!-- π -->\n{}", source("auto_size_step"));
    let explicit = "android:autoSizeStepGranularity=\"7sp\"";
    let omitted = xml.replacen(explicit, "", 1);
    assert_ne!(xml, omitted);
    for density in [1.0, 2.0, 2.625] {
        let view = mapped(&omitted, Some(density));
        let mode = &last(&view, "textFit")["from"];
        assert_eq!(mode["text"], FIT);
        assert_eq!(last(&view, "glyphPlacement")["value"]["value"], "pixel");
        assert_eq!(&last(&view, "glyphPlacement")["from"], mode);
        assert_eq!(&last(&view, "textFitStep")["from"], mode);
        same!(
            last(&view, "textFitStep")["value"],
            length(1.0 / density, "px")
        );
        same!(
            last(&view, "textFitMinimumSize")["value"],
            length(10.0, "sp")
        );
        same!(
            last(&view, "textFitMaximumSize")["value"],
            length(60.0, "sp")
        );
        let view = mapped(&xml, Some(density));
        let step = last(&view, "textFitStep");
        same!(step["value"], length(7.0, "sp"));
        assert_eq!(step["from"]["text"], explicit);
        let view = mapped(&xml.replacen("7sp", "2px", 1), Some(density));
        let pixels = last(&view, "textFitStep");
        same!(pixels["value"]["value"], 2.0 / density);
        assert_eq!(pixels["from"]["text"], explicit.replace("7sp", "2px"));
    }
    let without = mapped(&omitted, None);
    assert!(last(&without, "textFitStep").is_null());
    assert!(last(&without, "glyphPlacement").is_null());
    let mode = word(&last(&without, "textFit")["from"]["text"]);
    assert!(open(&without, mode, "density"));
}

#[test]
fn resolved_omitted_and_unavailable_preset_arrays_have_distinct_app_results() {
    let xml = source("auto_size_presets");
    let preset = "android:autoSizePresetSizes=\"@array/sizes\"";
    let full = mapped(&xml, Some(2.0));
    same!(full["unresolvedStyle"], []);
    let sizes = last(&full, "textFitSizes");
    assert_eq!(sizes["value"]["value"], "\"12 17 40\"");
    assert_eq!(sizes["from"]["text"], preset);
    assert!(last(&full, "textFitStep").is_null());
    let omitted = mapped(&xml.replacen(preset, "", 1), Some(2.0));
    assert!(last(&omitted, "textFitSizes").is_null());
    same!(last(&omitted, "textFitStep")["value"]["value"], 0.5);
    same!(
        last(&omitted, "textFitMinimumSize")["value"],
        length(12.0, "sp")
    );
    same!(
        last(&omitted, "textFitMaximumSize")["value"],
        length(112.0, "sp")
    );
    for bad in [
        "android:autoSizePresetSizes=\"@array/missing\"",
        "android:autoSizeStepGranularity=\"@dimen/missing\"",
    ] {
        let view = mapped(&xml.replacen(preset, bad, 1), Some(2.0));
        assert!(open(&view, bad, ""), "{bad}");
        assert!(last(&view, "textFitStep").is_null());
    }
}

#[test]
fn fixed_labels_retain_the_chosen_unit_and_acquire_no_fit_declarations() {
    let xml = "<TextView xmlns:android=\"http://schemas.android.com/apk/res/android\" \
               android:textSize=\"20.5sp\" android:text=\"Fixed\"/>";
    for (raw, value, unit) in [
        ("20.5sp", 20.5, "sp"),
        ("41px", 20.5, "px"),
        ("21dp", 21.0, "dp"),
    ] {
        let fixed = mapped(&xml.replacen("20.5sp", raw, 1), Some(2.0));
        let size = last(&fixed, "fontSize");
        same!(size["value"], length(value, unit));
        assert_eq!(size["from"]["text"], format!("android:textSize=\"{raw}\""));
        for property in ["textFit", "textFitStep", "glyphPlacement"] {
            assert!(last(&fixed, property).is_null(), "{property}");
        }
    }
    let missing = mapped(&xml.replacen("20.5sp", "41px", 1), None);
    assert!(open(&missing, "android:textSize=\"41px\"", "density"));
}

#[test]
fn invalid_uniform_values_keep_their_xml_locations_and_do_not_acquire_an_omitted_stride() {
    let base = source("auto_size_step");
    for (old, bad) in [
        ("7sp", "0sp"),
        ("7sp", "-2sp"),
        ("60sp", "10sp"),
        ("10sp", "0sp"),
    ] {
        let view = mapped(&base.replacen(old, bad, 1), Some(2.0));
        let end = format!("=\"{bad}\"");
        let mut rows = list(&view["unresolvedStyle"]).iter();
        assert!(rows.any(|d| word(&d["text"]).ends_with(&end)), "{bad}");
        let mode = &last(&view, "textFit")["from"];
        let mut rows = list(&view["style"]).iter();
        assert!(!rows.any(|d| d["property"] == "textFitStep" && d["from"] == *mode));
    }
}

fn dimension_views(attributes: &[String], density: Option<f64>) -> Vec<V> {
    let file = "res/layout/dimensions.xml";
    let children: Vec<_> = attributes
        .iter()
        .map(|a| format!("<TextView android:text=\"π\" {a}/>"))
        .collect();
    let xml = format!(
        "<FrameLayout xmlns:android=\"http://schemas.android.com/apk/res/android\">\n{}</FrameLayout>",
        children.join("\n")
    );
    let rows = layout(DIMENSIONS, file, &xml, density);
    let rows = list(&rows)[1..].to_vec();
    assert_eq!(rows.len(), attributes.len());
    for row in &rows {
        located(row, file, &xml);
    }
    rows
}

#[test]
fn the_same_42_device_pixels_reach_each_text_view_property_through_literal_and_resource_xml() {
    let pairs = [
        ("textSize", "fontSize"),
        ("autoSizeMinTextSize", "textFitMinimumSize"),
        ("autoSizeMaxTextSize", "textFitMaximumSize"),
        ("autoSizeStepGranularity", "textFitStep"),
    ];
    let sources = [
        "42px",
        "@dimen/device",
        "@dimen/alternate",
        "@dimen/logical",
        "@dimen/scaled",
        "@dimen/missing",
        "",
    ];
    let mut attributes = vec![];
    for (key, _) in pairs {
        for raw in sources {
            let mode = if key == "textSize" { "" } else { FIT };
            let own = if raw.is_empty() {
                String::new()
            } else {
                format!("android:{key}=\"{raw}\"")
            };
            attributes.push(format!("{mode} {own}"));
        }
    }
    for density in [Some(1.0), Some(2.0), Some(2.625), None] {
        let rows = dimension_views(&attributes, density);
        for ((key, property), rows) in pairs.iter().zip(rows.chunks(sources.len())) {
            let [direct, reference, other, logical, scaled, missing, omitted] = rows else {
                panic!("a view for each source")
            };
            let value = |view| &last(view, property)["value"];
            let source = |name: &str| format!("android:{key}=\"@dimen/{name}\"");
            assert_eq!(last(reference, property)["from"]["text"], source("device"));
            same!(value(reference), value(direct));
            same!(value(logical), length(42.0, "dp"));
            same!(value(scaled), length(42.0, "sp"));
            assert!(open(missing, &source("missing"), ""));
            let mut rows = list(&missing["style"]).iter();
            assert!(!rows.any(|d| d["property"] == *property && d["value"]["kind"] == "length"));
            let stride = *property == "textFitStep";
            if stride {
                assert!(last(missing, property).is_null());
            }
            let Some(density) = density else {
                assert!(open(reference, &source("device"), "density"));
                continue;
            };
            same!(reference["unresolvedStyle"], []);
            same!(value(reference), length(42.0 / density, "px"));
            same!(value(other)["value"], 36.0 / density);
            assert!(!equal(value(omitted), value(reference)));
            if stride {
                same!(value(omitted)["value"], 1.0 / density);
            }
        }
    }
}

#[test]
fn resolved_step_and_range_errors_retain_the_resource_declaration_and_cannot_create_a_stride() {
    let maximum = "android:autoSizeMaxTextSize=\"@dimen/device\"";
    let bad = [
        "android:autoSizeStepGranularity=\"@dimen/zero\"".to_owned(),
        "android:autoSizeStepGranularity=\"@dimen/negative\"".to_owned(),
        "android:autoSizeMinTextSize=\"@dimen/zero\"".to_owned(),
        format!("android:autoSizeMinTextSize=\"21dp\" {maximum}"),
        format!("android:autoSizeMinTextSize=\"@dimen/device\" {maximum}"),
    ];
    let attributes = bad.each_ref().map(|own| format!("{FIT} {own}"));
    let rows = dimension_views(&attributes, Some(2.0));
    for (index, row) in rows.iter().enumerate() {
        let source = if index < 3 { &bad[index] } else { maximum };
        assert!(open(row, source, ""), "{source}");
        let mut rows = list(&row["style"]).iter();
        assert!(!rows.any(|d| d["property"] == "textFitStep" && d["from"]["text"] == FIT));
    }
    let valid = dimension_views(&attributes[3..4], Some(1.0)).remove(0);
    same!(valid["unresolvedStyle"], []);
    same!(last(&valid, "textFitStep")["value"]["value"], 1);
}

const NAMES: &str = "xmlns:android=\"http://schemas.android.com/apk/res/android\"";

/// The last value of each property that a layout gives its one view.
fn own_style(attributes: &str, tag: &str) -> V {
    let xml = format!("<FrameLayout {NAMES}><{tag} {attributes}/></FrameLayout>");
    style_of(&call("androidLayout", json!(["a.xml", xml]))[1])
}

/// The ambient and the spot color of an elevation shadow and what lies under the box.
fn under(attributes: &str, tag: &str) -> V {
    let style = own_style(&format!("android:elevation=\"4dp\" {attributes}"), tag);
    [
        "elevationAmbientColor",
        "elevationSpotColor",
        "elevationUnderBox",
    ]
    .iter()
    .map(|k| style[k].clone())
    .collect()
}

#[test]
fn the_shadow_of_a_raised_view_is_as_strong_as_its_outline_is_opaque() {
    let half = "android:background=\"#80ff0000\"";
    same!(under(half, "View"), ["#00000080", "#00000080", "whole"]);
    same!(
        under("android:background=\"#ff0000\"", "View"),
        [null, null, null]
    );
    same!(
        under("android:background=\"@null\"", "View"),
        ["#00000000", "#00000000", null]
    );
    let colored = format!("{half} android:outlineSpotShadowColor=\"#80112233\"");
    same!(under(&colored, "View"), ["#00000080", "#11223340", "whole"]);
}

#[test]
fn a_raised_view_without_a_background_has_no_outline_unless_the_layout_asks_for_one() {
    let none = json!(["#00000000", "#00000000", null]);
    same!(under("", "View"), none);
    same!(
        under("android:outlineProvider=\"bounds\"", "View"),
        [null, null, "band"]
    );
    let hidden = "android:background=\"#ff0000\" android:outlineProvider=\"none\"";
    same!(under(hidden, "View"), none);
    // What the layout does not tell stays as it is: a drawable, a style and a class of an application.
    for (attributes, tag) in [
        ("android:background=\"@drawable/card\"", "View"),
        ("style=\"@style/Card\"", "View"),
        ("", "com.example.Card"),
    ] {
        same!(under(attributes, tag), [null, null, null]);
    }
}

#[test]
fn a_faded_view_shows_its_shadow_through_itself() {
    let faded = |attributes: &str, inside: &str, tag: &str| {
        let raised = format!(
            "<{tag} android:elevation=\"4dp\" android:alpha=\"0.5\" {attributes}>{inside}</{tag}>"
        );
        let xml = format!("<FrameLayout {NAMES}>{raised}</FrameLayout>");
        let own = style_of(&call("androidLayout", json!(["a.xml", xml]))[1]);
        [
            "opacity",
            "elevationSpotColor",
            "elevationUnderBox",
            "opacityCompositing",
        ]
        .map(|k| own[k].clone())
    };
    let red = "android:background=\"#ff0000\"";
    same!(faded(red, "", "View"), [0.5, null, "whole", "per-draw"]);
    same!(
        faded("android:background=\"#80ff0000\"", "", "View"),
        [0.5, "#00000080", "whole", "per-draw"]
    );
    same!(
        faded("android:outlineProvider=\"bounds\"", "", "View"),
        [0.5, null, "whole", "per-draw"]
    );
    same!(faded("", "", "View"), [0.5, "#00000000", null, null]);
    // What stands on the background fades with it as one picture, but not the shadow.
    let group = json!([0.5, null, "whole", "shadow-apart"]);
    same!(faded(red, "<View/>", "FrameLayout"), group);
    same!(
        faded(&format!("{red} android:text=\"a\""), "", "TextView"),
        group
    );
}

#[test]
fn a_text_view_of_any_class_rounds_the_advances_of_its_glyphs() {
    let view = "androidx.appcompat.widget.AppCompatTextView";
    let written = own_style("android:text=\"a\"", view);
    assert_eq!(written["glyphAdvanceRounding"], "device-pixel");
    assert_eq!(written["letterSpacingEdges"], "trim");
    let hinted = own_style("android:hint=\"a\"", view);
    assert_eq!(hinted["glyphAdvanceRounding"], "device-pixel");
    assert!(own_style("", "View")["glyphAdvanceRounding"].is_null());
}

const CENTERED: &str = r#"<FrameLayout xmlns:android="http://schemas.android.com/apk/res/android" android:layout_width="164dp" android:layout_height="112dp" android:padding="8dp">
<View android:layout_width="44dp" android:layout_height="28dp" android:layout_gravity="center" android:layout_marginStart="8dp" android:layout_marginEnd="4dp" android:layout_marginTop="6dp" android:layout_marginBottom="2dp" />
</FrameLayout>"#;

#[test]
fn padded_frame_keeps_the_original_source_and_offsets_only_half_the_margin_difference() {
    let views = layout(RES, "host", CENTERED, None);
    for view in list(&views) {
        located(view, "host", CENTERED);
    }
    let parent = style_of(&views[0]);
    assert_eq!(parent["overflowClipBox"], "content-box");
    assert_eq!(parent["overflowX"], "clip");
    assert_eq!(parent["overflowY"], "clip");
    let child = style_of(&views[1]);
    assert_eq!(child["gridColumnStart"], 1);
    assert_eq!(child["gridRowStart"], 1);
    assert_eq!(child["left"], 2);
    assert_eq!(child["top"], 2);
    assert_eq!(child["position"], "relative");
    let opt_out = CENTERED.replace(
        "<FrameLayout",
        r#"<FrameLayout android:clipToPadding="false""#,
    );
    let parent = style_of(&layout(RES, "host", &opt_out, None)[0]);
    assert_eq!(parent["overflowClipBox"], "padding-box");
    assert!(parent.get("overflowX").is_none());
}

#[test]
fn mixed_centering_units_leave_the_other_axis_intact() {
    let xml = CENTERED.replace("marginEnd=\"4dp\"", "marginEnd=\"4px\"");
    let views = layout(RES, "host", &xml, None);
    let child = &views[1];
    located(child, "host", &xml);
    assert_eq!(
        reasons(child),
        json!(["Centered layout gravity needs resolved opposite margins and a free offset"])
    );
    let style = style_of(child);
    assert!(style.get("left").is_none());
    assert_eq!(style["top"], 2);
}

#[test]
fn unlinked_relative_child_keeps_parent_edges_and_width_provenance() {
    let xml = CENTERED
        .replace("FrameLayout", "RelativeLayout")
        .replace(r#" android:layout_gravity="center""#, "");
    let views = layout(RES, "host", &xml, None);
    let child = &views[1];
    located(child, "host", &xml);
    let edge = list(&child["style"])
        .iter()
        .find(|d| d["property"] == "edgeConstraint")
        .expect("parent edges");
    assert_eq!(
        edge["value"]["value"],
        r#""left = parent.left + 8, top = parent.top + 6""#
    );
    assert!(word(&edge["from"]["text"]).contains("44dp"));
}
