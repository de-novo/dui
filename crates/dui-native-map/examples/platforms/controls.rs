//! Controls of every platform through the readers, and the looks that their generators write.
use super::*;

fn location() -> V {
    json!({"file": "A.kt", "line": 1, "column": 1, "start": 0, "end": 20})
}
fn compose(type_: impl Js, args: impl Js, more: impl Js) -> V {
    let args = preset(args, json!({}));
    let more = preset(more, json!({}));
    with(
        json!({"platform": "compose", "type": type_, "arguments": args, "location": location()}),
        more.clone(),
    )
}
fn read_control(widget: V) -> V {
    let name = "adapters/native-map/controls.mts#readControl";
    call(name, json!([widget]))
}
/// What a generator says to a file that its measurements do not bear out.
fn refusal(export: &str, args: V) -> V {
    let export = json!({"$export": format!("scripts/platforms/{export}")});
    let reply = call("$call", json!([null, export, args]));
    assert!(known(&reply["error"]), "{export} accepted it");
    reply["error"]["message"].clone()
}
fn tree(root: impl Js) -> V {
    let node = converted_tree(&root);
    let valid = "adapters/native-map/offline-styles.mts#validateNode";
    same!(call(valid, json!([node])), true);
    node
}
#[test]
fn a_widget_with_its_arguments_becomes_a_control() {
    same!(tree(compose("Switch", json!({"checked": true, "enabled": false}), undef())), {"kind": "element", "id": "root", "tag": "Switch", "location": location(), "control": {"kind": "switch", "look": "compose", "state": ["disabled", "checked"]}});
}

#[test]
fn the_label_and_icon_of_a_widget_go_to_their_slots_its_content_does() {
    let node = tree(compose(
        "NavigationBarItem",
        json!({"selected": true, "label": "Home", "icon": {"type": "Icon"}}),
        json!({"children": ["More"]}),
    ));
    same!(node["control"], {"kind": "tab-bar-item", "look": "compose", "state": ["selected"], "slots": {"icon": ["root.0"], "label": ["root.1"]}});
    same!(
        each_of(&node["children"], |row| json!([row["id"], row["kind"]])),
        [
            ["root.0", "element"],
            ["root.1", "text"],
            ["root.2", "text"]
        ]
    );
    same!(node["children"][0]["control"]["kind"], "icon");
}

#[test]
fn one_class_can_be_several_controls() {
    fn kind(platform: impl Js, type_: impl Js, args: impl Js) -> V {
        read_control(json!({"platform": platform, "type": type_, "arguments": args}))["control"]
            .clone()
    }
    // SwiftUI: "A progress view can show both determinate and indeterminate progress."
    same!(
        kind("ios", "ProgressView", json!({}))["kind"],
        "progress-ring"
    );
    same!(kind("ios", "ProgressView", json!({"value": 3, "total": 5})), {"kind": "progress-bar", "look": "uikit", "numbers": {"maximum": 5, "value": 3}});
    same!(
        kind("ios", "Picker", json!({"pickerStyle": "wheel"}))["kind"],
        "picker-wheel"
    );
}

#[test]
fn the_compose_look_is_what_its_generator_writes_from_the_compose() {
    let generated = steps_of(&[(
        "look",
        "../../adapters/native-map/rust.mts#androidLook",
        json!([
            "table",
            "compose",
            file_of("rules/controls/measured/compose.v1.json"),
            file_of("rules/controls/material3.v1.json")
        ]),
    )]);
    same!(read("rules/controls/compose.v1.json"), generated);
    // Compose 1.13 draws an outlined button in outlineVariant and onSurfaceVariant
    // (ButtonDefaults.outlinedButtonBorder and outlinedButtonColors in the measured file).
    let outlined = find(&generated["controls"]["button"]["root"]["when"], |rule| {
        joined_by(&rule["if"], ",") == "variant:outlined,!disabled"
    });
    same!(outlined["style"], {"background": "#00000000", "color": "$onSurfaceVariant", "borderColor": "$outlineVariant"});
    // The slider pads to the 48 dp minimum interactive size the host measured.
    same!(
        generated["controls"]["slider"]["root"]["style"]["minInteractiveSize"],
        48
    );
}

#[test]
fn the_uikit_look_is_what_its_generator_writes_from_the_uikit_hosts() {
    let generated = steps_of(&[
        (
            "files",
            "../../target/look-tools/look-facts.cjs#uikitFiles",
            json!([]),
        ),
        (
            "look",
            "../../target/look-tools/look-facts.cjs#uikitTable",
            json!([{"$ref": "files"}]),
        ),
    ]);
    same!(read("rules/controls/uikit.v1.json"), generated);
    // The host reads the edge of dark glass as #373737 on a side, over #1a1a1a. At eight pixels per
    // point AppKit's glass, with the same fill and edge, is #464646 where it faces the light.
    same!(generated["colors"]["glassLight"]["dark"], "#464646");
    let inactive = keep(&generated["controls"]["button"]["root"]["when"], |rule| {
        joined_by(&rule["if"], ",") == "variant:glass,inactive"
    });
    same!(from_end(&inactive, 1)["style"]["surfaceLighting"], "none");
}

#[test]
fn the_adwaita_look_is_what_its_generator_writes_from_the_gtk_hosts() {
    let known = read("rules/controls/adwaita.v1.json");
    let generated = steps_of(&[(
        "look",
        "adwaita-look.mjs#table",
        json!([
            file_of("rules/controls/measured/gtk.v1.json"),
            file_of("rules/controls/adwaita.v1.json")
        ]),
    )]);
    same!(known, generated);
    same!(
        json!([
            generated["colors"]["view"]["light"],
            generated["colors"]["view"]["dark"]
        ]),
        ["#ffffff", "#1d1d20"]
    );
    let made2 = generated["controls"]["switch"]["root"]["style"].clone();
    same!(json!([made2["width"], made2["height"]]), [46, 26]);
}

#[test]
fn a_look_value_that_the_gtk_pictures_do_not_show_is_refused() {
    let mut measured = read("rules/controls/measured/gtk.v1.json").clone();
    let shown = &mut measured["cases"]["switch-checked"]["scenes"]["dark"]["measured"];
    shown["track"] = json!("#112233");
    let known = read("rules/controls/adwaita.v1.json");
    says(
        &refusal("adwaita-look.mjs#table", json!([measured, known])),
        &["switch-checked shows #112233 at track in dark"],
    );
}

#[test]
fn the_gtk_look_is_what_its_generator_writes_from_the_pictures_of() {
    let file = "rules/controls/measured/gtk-default.v1.json";
    let generated = steps_of(&[("look", "gtk-look.mjs#table", json!([file_of(file)]))]);
    same!(read("rules/controls/gtk.v1.json"), generated);
    // Its colors are opaque and its boxes have an edge, unlike those of libadwaita.
    assert!(!known(&generated["extends"]));
    same!(
        json!([
            generated["colors"]["view"]["light"],
            generated["colors"]["view"]["dark"]
        ]),
        ["#ffffff", "#2d2d2d"]
    );
    same!(
        generated["controls"]["button"]["root"]["style"]["border"],
        1
    );
    let mut changed = read(file).clone();
    let shown = &mut changed["cases"]["button-hovered"]["scenes"]["dark"]["measured"];
    shown["column"]["edge"][0] = json!("#112233");
    says(
        &refusal("gtk-look.mjs#table", json!([changed])),
        &["button-hovered shows #112233 at column.edge.0 in dark"],
    );
}

#[test]
fn macos_controls_take_the_look_that_the_appkit_host_measured() {
    fn read(type_: impl Js, args: impl Js) -> V {
        read_control(json!({"platform": "macos", "type": type_, "arguments": args}))["control"]
            .clone()
    }
    // `NSButton(checkboxWithTitle:target:action:)` makes a checkbox.
    same!(read("AppKit.NSButton", json!({"checkboxWithTitle": "Wrap", "state": "on"})), {"kind": "checkbox", "look": "appkit", "state": ["checked"]});
    // A key equivalent of Return makes the default button.
    same!(
        read("NSButton", json!({"keyEquivalent": "\r"}))["variant"],
        "default"
    );
    same!(
        read("NSButton", json!({"bezelStyle": "rounded"}))["variant"],
        "push"
    );
    same!(read("NSProgressIndicator", json!({"style": "spinning", "isIndeterminate": true})), {"kind": "progress-ring", "look": "appkit", "state": ["indeterminate"]});
    same!(
        read("NSSwitch", json!({"controlSize": "extraLarge"}))["size"],
        "extra-large"
    );
    // A SwiftUI toggle draws as a checkbox on macOS, unless its style says otherwise.
    same!(
        read("SwiftUI.Toggle", json!({"isOn": true}))["kind"],
        "checkbox"
    );
    same!(
        read("Toggle", json!({"toggleStyle": "switch"}))["kind"],
        "switch"
    );
    same!(
        read("NSBox", json!({"boxType": "separator"}))["kind"],
        "divider"
    );
}

#[test]
fn the_cupertino_look_holds_the_colors_and_inks_the_flutter_host() {
    let text = json!(crate::android_proofs::text(
        "rules/controls/cupertino.v1.json"
    ));
    same!(
        steps_of(&[(
            "look",
            "cupertino-look.mjs#rewrite",
            json!([text, file_of("rules/controls/measured/flutter.v1.json")])
        )]),
        text
    );
    let colors = parsed(&text)["colors"].clone();
    same!(
        json!([colors["systemBlue"]["light"], colors["systemBlue"]["dark"]]),
        ["#007aff", "#0a84ff"]
    );
    same!(
        json!([colors["checkFill"]["dark"], colors["checkMark"]["dark"]]),
        ["#3264d7", "#dee8f8"]
    );
}

#[test]
fn an_argument_that_is_not_understood_is_reported_not_dropped() {
    let node = tree(compose(
        "Switch",
        json!({"checked": "isOn", "sparkle": 3}),
        undef(),
    ));
    assert!(!known(&node["control"]["state"]));
    same!(
        each_of(&node["unresolvedStyle"], |row3| row3["reason"].clone()),
        [
            "The argument checked of Switch is not a known part of the control",
            "The argument sparkle of Switch is not a known part of the control"
        ]
    );
}

#[test]
fn the_style_facts_of_a_widget_stay_its_own_declarations() {
    let path = "androidx.compose.ui.draw.AlphaKt.alpha";
    let node = tree(compose(
        "Switch",
        json!({}),
        json!({"facts": [{"platform": "Compose", "path": path, "value": 0.5, "from": {"syntax": "modifier", "text": "alpha(0.5f)", "location": location()}}]}),
    ));
    same!(node["control"]["kind"], "switch");
    same!(
        each_of(&node["style"], |row4| row4["property"].clone()),
        ["opacity", "clipShape"]
    );
}

#[test]
fn an_android_layout_holds_controls() {
    let xml = r#"<LinearLayout xmlns:android="http://schemas.android.com/apk/res/android">
    <Switch android:checked="true" android:text="Wi-Fi"/>
    <ProgressBar style="?android:attr/progressBarStyleHorizontal" android:progress="40"/>
    <CheckBox android:text="@string/remember"/></LinearLayout>"#;
    let elements = android_layout("a.xml", xml, undef());
    same!(each_of(&elements, |row5| row5["control"].clone()), [undef(), {"kind": "switch", "look": "android-views", "state": ["checked"]}, {"kind": "progress-bar", "look": "android-views", "numbers": {"value": 40}}, {"kind": "checkbox", "look": "android-views"}]);
    same!(elements[1]["controlTexts"], {"content": "Wi-Fi"});
}

#[test]
fn the_style_of_an_android_view_says_how_the_control_looks() {
    fn styled(tag: impl Js, style: impl Js) -> V {
        let tag = json!(tag);
        let style = json!(style);
        android_layout(
            "a.xml",
            format!(r#"<{} style="{}"/>"#, say(&tag), say(&style)),
            undef(),
        )[0]["control"]
            .clone()
    }
    let cases = json!([["Button", "?android:attr/borderlessButtonStyle", {"variant": "borderless"}], ["Button", "@android:style/Widget.Material.Light.Button.Borderless.Colored", {"variant": "borderless-colored"}], ["Button", "@android:style/Widget.DeviceDefault.Button.Colored", {"variant": "colored"}], ["Button", "?attr/buttonBarPositiveButtonStyle", {"variant": "button-bar"}], ["Button", "?android:attr/buttonStyleSmall", {"size": "small"}], ["Button", "@style/Fancy.Button.Colored", {}], ["ProgressBar", "?android:attr/progressBarStyleLarge", {"size": "large"}], ["ProgressBar", "@style/Widget.AppCompat.ProgressBar.Horizontal", {"kind": "progress-bar"}], ["RatingBar", "?android:attr/ratingBarStyleIndicator", {"size": "indicator"}]]);
    for row6 in list(&cases) {
        let made7 = styled(&row6[0], &row6[1]);
        let rest = without(&made7, &["look", "kind"]);
        same!(made7["look"], "android-views");
        check(
            &rest,
            &object(&keep(&pairs(&row6[2]), |row8| row8[0] != "kind")),
            word(&row6[1]),
        );
        if truthy(&row6[2]["kind"]) {
            same!(made7["kind"], row6[2]["kind"]);
        }
    }
}

#[test]
fn the_views_of_material_components_take_the_look_of_the_library() {
    let material = "com.google.android.material.";
    fn layout(xml: impl Js, options: impl Js) -> V {
        let xml = json!(xml);
        slice(
            &android_layout(
                "a.xml",
                format!(
                    r#"<LinearLayout xmlns:android="http://schemas.android.com/apk/res/android" xmlns:app="http://schemas.android.com/apk/res-auto">{}</LinearLayout>"#,
                    say(&xml)
                ),
                &options,
            ),
            1,
            None,
        )
    }
    let look = "android-material";
    let made9 = layout(
        format!(
            r#"<{material}button.MaterialButton style="?attr/materialButtonTonalStyle" android:text="Save"/>"#
        ),
        undef(),
    );
    same!(json!([made9[0]["control"], made9[0]["controlTexts"]]), [{"kind": "button", "look": look, "variant": "tonal"}, {"content": "Save"}]);
    // A style of the library or a theme of it makes a plain tag a view of the library.
    same!(layout(r#"<Button style="@style/Widget.Material3.Button.IconButton.Filled"/>"#, undef())[0]["control"], {"kind": "icon-button", "look": look, "variant": "filled"});
    same!(layout(r#"<CheckBox android:checked="true"/>"#, json!({"theme": "Theme.Material3.DayNight"}))[0]["control"], {"kind": "checkbox", "look": look, "state": ["checked"]});
    same!(
        layout("<CheckBox/>", undef())[0]["control"]["look"],
        "android-views"
    );
    // The text of a field is typed into a view inside it.
    let made10 = layout(
        format!(
            r#"<{material}textfield.TextInputLayout android:hint="Name"><{material}textfield.TextInputEditText android:text="Ada" android:enabled="false"/></{material}textfield.TextInputLayout>"#
        ),
        undef(),
    );
    same!(json!([made10[0]["control"], made10[0]["controlTexts"]]), [{"kind": "text-field", "look": look, "variant": "outlined", "state": ["disabled"]}, {"label": "Name", "text": "Ada"}]);
    assert!(!known(&made10[1]["control"]));
    let made11 = layout(
        format!(
            r#"<{material}button.MaterialButtonToggleGroup><{material}button.MaterialButton android:text="Day"/></{material}button.MaterialButtonToggleGroup>"#
        ),
        undef(),
    );
    same!(
        json!([made11[0]["control"]["kind"], made11[1]["control"]["kind"]]),
        ["segmented-control", "segment"]
    );
    same!(layout(format!(r#"<{material}slider.Slider android:value="40" android:valueFrom="0" android:valueTo="100"/>"#), undef())[0]["control"]["numbers"], {"maximum": 100, "minimum": 0, "value": 40});
}

#[test]
fn a_theme_or_a_style_of_the_design_before_material_3_gives_the_look() {
    let material = "com.google.android.material.";
    let names = r#"xmlns:android="http://schemas.android.com/apk/res/android""#;
    let layout = |xml: V, theme: V| {
        each_of(
            &slice(
                &android_layout(
                    "a.xml",
                    format!("<FrameLayout {names}>{}</FrameLayout>", say(&xml)),
                    json!({"theme": theme}),
                ),
                1,
                None,
            ),
            |row12| row12["control"].clone(),
        )
    };
    let made13 = json!([
        "android-material2",
        "android-material",
        "Theme.MaterialComponents.DayNight.DarkActionBar"
    ]);
    same!(
        each_of(
            &layout(json!("<Button/><CheckBox/><Switch/>"), made13[2].clone()),
            |one| one["look"].clone()
        ),
        [made13[0], made13[0], "android-views"]
    );
    same!(layout(json!(r#"<Button style="@style/Widget.MaterialComponents.Button.UnelevatedButton"/>"#), undef()), [{"kind": "button", "look": made13[0], "variant": "unelevated"}]);
    // The style of a view comes before the theme.
    let button = format!(
        r#"<{material}button.MaterialButton style="@style/Widget.Material3.Button.OutlinedButton"/>"#
    );
    same!(layout(json!(button), made13[2].clone()), [{"kind": "button", "look": made13[1], "variant": "outlined"}]);
    let field = |style: V| {
        format!(
            r#"<{material}textfield.TextInputLayout style="{}"/>"#,
            say(&style)
        )
    };
    same!(layout(json!(field(json!("@style/Widget.MaterialComponents.TextInputLayout.OutlinedBox.Dense"))), undef()), [{"kind": "text-field", "look": made13[0], "variant": "outlined", "size": "dense"}]);
    same!(layout(json!(field(json!(""))), made13[2].clone()), [{"kind": "text-field", "look": made13[0], "variant": "filled"}]);
    same!(layout(json!(format!(r#"<{material}chip.Chip style="@style/Widget.MaterialComponents.Chip.Choice" android:checked="true"/>"#)), undef()), [{"kind": "chip", "look": made13[0], "variant": "choice", "state": ["selected"]}]);
    let bar = |type_: V, style: V| {
        layout(
            json!(format!(
                r#"<{material}{} style="@style/Widget.MaterialComponents.{}"/>"#,
                say(&type_),
                say(&style)
            )),
            undef(),
        )[0]
        .clone()
    };
    same!(bar(json!("appbar.MaterialToolbar"), json!("Toolbar.Primary")), {"kind": "navigation-bar", "look": made13[0], "variant": "primary"});
    same!(bar(json!("bottomnavigation.BottomNavigationView"), json!("BottomNavigationView.Colored")), {"kind": "tab-bar", "look": made13[0], "variant": "primary"});
    // Only one of the designs has these views.
    same!(layout(json!(format!("<{material}switchmaterial.SwitchMaterial/>")), undef()), [{"kind": "switch", "look": made13[0]}]);
    same!(
        layout(
            json!(format!("<{material}switchmaterial.SwitchMaterial/>")),
            json!("Theme.Material3.Light")
        ),
        [undef()]
    );
    same!(layout(json!(format!("<{material}materialswitch.MaterialSwitch/>")), made13[2].clone()), [{"kind": "switch", "look": made13[1]}]);
}

#[test]
fn a_view_of_material_components_is_read_with_the_place_it_stands_in() {
    let material = "com.google.android.material.";
    let names = r#"xmlns:android="http://schemas.android.com/apk/res/android""#;
    let layout = |xml: V| {
        each_of(
            &slice(
                &android_layout(
                    "a.xml",
                    format!("<FrameLayout {names}>{}</FrameLayout>", say(&xml)),
                    undef(),
                ),
                1,
                None,
            ),
            |row14| row14["control"].clone(),
        )
    };
    let look = "android-material";
    let icon =
        format!(r#"<{material}button.MaterialButton style="?attr/materialIconButtonStyle"/>"#);
    let bar = |type_: V, inside: V, style: V| {
        let style = preset(style, "");
        layout(json!(format!(
            "<{material}{} {}>{}</{material}{}>",
            say(&type_),
            say(&style),
            say(&inside),
            say(&type_)
        )))
    };
    let button = json!({"kind": "icon-button", "look": look, "variant": "toolbar"});
    same!(bar(json!("dockedtoolbar.DockedToolbarLayout"), json!(icon), json!(r#"style="?attr/dockedToolbarVibrantStyle""#)), [{"kind": "toolbar", "look": look, "variant": "docked-vibrant"}, button]);
    let upright = format!(r#"<LinearLayout android:orientation="vertical">{icon}</LinearLayout>"#);
    same!(bar(json!("floatingtoolbar.FloatingToolbarLayout"), json!(upright), undef()), [{"kind": "toolbar", "look": look, "variant": "floating-vertical"}, undef(), button]);
    same!(layout(json!(icon)), [{"kind": "icon-button", "look": look}]);
    let drawer = format!("<{material}navigation.NavigationView/>");
    same!(layout(json!(drawer)), [{"kind": "navigation-drawer", "look": look, "variant": "permanent"}]);
    let over = "androidx.drawerlayout.widget.DrawerLayout";
    same!(layout(json!(format!("<{over}>{drawer}</{over}>")))[1], {"kind": "navigation-drawer", "look": look});
    let split = |style: V, checked: V| {
        format!(
            r#"<{material}button.MaterialButton style="@style/Widget.Material3.SplitButton.{}" android:checked="{}"/>"#,
            say(&style),
            say(&checked)
        )
    };
    same!(bar(json!("button.MaterialSplitButton"), json!(format!("{}{}", split(json!("LeadingButton.Filled"), json!(false)), split(json!("IconButton.Filled"), json!(true)))), undef()), [{"kind": "split-button", "look": look}, {"kind": "split-button-leading", "look": look, "variant": "filled"}, {"kind": "split-button-trailing", "look": look, "variant": "filled", "state": ["selected"]}]);
    same!(layout(json!(format!("<{material}loadingindicator.LoadingIndicator/>"))), [{"kind": "progress-ring", "look": look, "variant": "morphing", "state": ["indeterminate"]}]);
    same!(layout(json!(format!(r#"<{material}listitem.ListItemCardView style="?attr/listItemCardViewSegmentedStyle" android:checked="true"/>"#))), [{"kind": "list-row", "look": look, "variant": "segmented", "state": ["selected"]}]);
    fn recycler(manager: impl Js) -> String {
        let manager = json!(manager);
        format!(
            r#"<androidx.recyclerview.widget.RecyclerView xmlns:app="http://schemas.android.com/apk/res-auto" app:layoutManager="{}"/>"#,
            say(&manager)
        )
    }
    same!(layout(json!(recycler(format!("{material}carousel.CarouselLayoutManager")))), [{"kind": "carousel", "look": look}]);
    same!(layout(json!(recycler("LinearLayoutManager"))), [undef()]);
    same!(layout(json!(format!(r#"<{material}search.SearchView android:hint="Search"/>"#))), [{"kind": "search-view", "look": look, "variant": "full-screen"}]);
    same!(layout(json!(format!(r#"<{material}floatingactionbutton.FloatingActionButton style="@style/Widget.Material3.FloatingActionButton.Small.Tertiary"/>"#))), [{"kind": "floating-action-button", "look": look, "variant": "tertiary", "size": "small"}]);
}

#[test]
fn a_gridview_is_a_grid_of_equal_columns_without_a_control_of_its_own() {
    let made15 = android_layout(
        "a.xml",
        r#"<GridView xmlns:android="http://schemas.android.com/apk/res/android" android:numColumns="3"/>"#,
        undef(),
    );
    assert!(!known(&made15[0]["control"]));
    let value = |name: V| {
        find(&made15[0]["style"], |row16| {
            equal(&row16["property"], &name)
        })["value"]
            .clone()
    };
    same!(value(json!("display"))["value"], "grid");
    same!(each_of(&value(json!("gridTemplateColumns"))["tracks"], |row17| row17["max"].clone()), [{"fr": 1}, {"fr": 1}, {"fr": 1}]);
}

#[test]
fn a_class_that_is_no_platform_control_stays_without_one() {
    assert!(!known(&call(
        "adapters/native-map/controls.mts#bindingFor",
        json!(["compose", "Column"])
    )));
    assert!(!known(&read_control(
        json!({"platform": "compose", "type": "toString"})
    )));
    assert!(!known(
        &tree(
            json!({"platform": "compose", "type": "Column", "location": location(), "children": ["a"]})
        )["control"]
    ));
}

#[test]
fn a_word_means_something_else_beside_another_argument_and_one_that() {
    fn read(type_: impl Js, args: impl Js) -> V {
        read_control(json!({"platform": "macos", "type": type_, "arguments": args}))["control"]
            .clone()
    }
    // Only a glass button has a prominent glass.
    same!(
        read("AppKit.NSButton", json!({"tintProminence": "primary"}))["variant"],
        "default"
    );
    same!(
        read(
            "AppKit.NSButton",
            json!({"tintProminence": "primary", "bezelStyle": "glass"})
        )["variant"],
        "prominent-glass"
    );
    same!(
        read(
            "AppKit.NSButton",
            json!({"isBordered": false, "bezelStyle": "toolbar"})
        )["variant"],
        "borderless"
    );
    // The border of a page shows only without tabs.
    same!(
        read(
            "AppKit.NSTabView",
            json!({"tabPosition": "none", "tabViewBorderType": "line"})
        )["variant"],
        "line"
    );
    same!(
        read("AppKit.NSTabView", json!({"tabPosition": "left"}))["variant"],
        "left"
    );
    // The corner of a button belongs to its size.
    fn corner(more: impl Js) -> V {
        let more = json!(more);
        read_control(json!({"platform": "ios", "type": "UIKit.UIButton", "arguments": with(json!({"cornerStyle": "large"}), more.clone())}))["control"]["numbers"].clone()
    }
    same!(corner(json!({})), {"radius": 8.625, "rectangle": 1});
    same!(corner(json!({"buttonSize": "large"})), {"radius": 12.625, "rectangle": 1});
}

#[test]
fn a_constant_can_hide_several_parts_of_a_control_and_place_others() {
    fn read(type_: impl Js, args: impl Js) -> V {
        read_control(json!({"platform": "macos", "type": type_, "arguments": args}))
    }
    same!(
        read("AppKit.NSWindow", json!({"titleVisibility": "hidden"}))["hidden"],
        ["title", "subtitle"]
    );
    same!(
        read("AppKit.NSBox", json!({"titlePosition": "noTitle"}))["hidden"],
        ["title"]
    );
    let below = read("AppKit.NSBox", json!({"titlePosition": "belowTop"}));
    same!(json!([below["hidden"], below["control"]["numbers"]]), [[], {"title-inside": 1}]);
    same!(
        read("AppKit.NSBox", json!({"titlePosition": "middle"}))["unresolved"],
        ["titlePosition"]
    );
}

#[test]
fn a_style_that_the_application_makes_replaces_the_control_with_its() {
    fn styled(style: impl Js) -> V {
        tree(
            json!({"platform": "macos", "type": "SwiftUI.GroupBox", "arguments": {"_": "Box"}, "modifiers": [{"name": "groupBoxStyle", "arguments": {"_": style}}], "location": location()}),
        )
    }
    let node = styled(
        json!({"type": "App.Card", "arguments": {"makeBody": {"type": "SwiftUICore.Text", "arguments": {"_": "Card"}}}}),
    );
    says(&json!(node.clone().to_string()), &["Card"]);
    assert!(!node.to_string().contains("group-box"), "{node}");
}
