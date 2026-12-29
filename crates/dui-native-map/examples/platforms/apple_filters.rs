//! The filters and the mask of layers and views on macOS, the appearance, grids and hidden
//! views of a stack. What a filter mixes was measured with CARenderer on macOS 26.5.
use super::*;

fn converted(
    path: impl Js,
    value: impl Js,
    around: impl Js,
    platform: impl Js,
    more: impl Js,
) -> V {
    let around = preset(around, json!([]));
    let platform = preset(platform, "macOS");
    let more = preset(more, json!({}));
    let made = convert_case(
        json!({"platform": platform, "facts": [[path, value, more]], "around": around}),
    );
    let part2 = or(&made[0], &json!({})).clone();
    let style = or(&part2["style"], &json!([])).clone();
    let open = or(&part2["open"], &json!([])).clone();
    with(object(&style), json!({"open": open}))
}
fn filter(name: impl Js, inputs: impl Js) -> V {
    let inputs = preset(inputs, json!({}));
    json!({"type": "CoreImage.CIFilter", "arguments": with(json!({"name": name}), inputs.clone())})
}
const LAYER: &str = "QuartzCore.CALayer.";
#[test]
fn a_blend_mode_by_name_is_a_mode_of_the_model_a_filter_object_mixes() {
    fn blend(value: impl Js) -> V {
        converted(
            format!("{LAYER}compositingFilter"),
            &value,
            undef(),
            undef(),
            undef(),
        )
    }
    same!(blend("multiplyBlendMode")["blendMode"]["value"], "multiply");
    same!(
        blend("colorDodgeBlendMode")["blendMode"]["value"],
        "color-dodge"
    );
    same!(
        blend(filter("CILightenBlendMode", undef()))["blendMode"]["value"],
        "lighten"
    );
    says(
        &blend(filter("CIMultiplyBlendMode", undef()))["open"][0],
        &["linear light"],
    );
    says(&blend("sparkleBlendMode")["open"][0], &["no blend mode"]);
    same!(blend(NULL), {"open": []});
}

#[test]
fn a_gaussian_blur_is_a_blur_a_filter_of_a_color_is_named() {
    fn filters(value: impl Js) -> V {
        converted(format!("{LAYER}filters"), &value, undef(), undef(), undef())
    }
    fn blur(value: impl Js) -> V {
        json!({"kind": "blur", "radius": {"value": value, "unit": "dp"}})
    }
    same!(
        filters(json!([
            filter("CIGaussianBlur", json!({"inputRadius": 3})),
            filter("CIGaussianBlur", undef())
        ]))["filter"]["operations"],
        [blur(3), blur(10)]
    );
    same!(filters(json!([]))["filter"]["value"], "none");
    says(
        &filters(json!([filter("CIColorInvert", undef())]))["open"][0],
        &["CIColorInvert changes linear light"],
    );
}

#[test]
fn the_mask_of_a_material_is_stretched_but_not_the_parts_at_its_caps() {
    fn mask(value: impl Js) -> V {
        let value = json!(value);
        converted(
            "AppKit.NSVisualEffectView.maskImage",
            with(json!({"path": "round.png"}), value.clone()),
            undef(),
            undef(),
            undef(),
        )
    }
    same!(
        mask(json!({}))["maskLayers"]["layers"][0]["paint"]["reference"]["path"],
        "round.png"
    );
    let made3 = mask(
        json!({"scale": 2, "capInsets": {"top": 8, "left": 4, "bottom": 8, "right": 4}}),
    )["maskBorder"]
        .clone();
    same!(
        json!([
            made3["slice"]["top"],
            made3["slice"]["left"],
            made3["width"]["top"]["value"],
            made3["width"]["left"]["value"]
        ]),
        [16, 8, 8, 4]
    );
    says(
        &mask(json!({"resizingMode": "tile"}))["open"][0],
        &["repeats from a corner"],
    );
}

#[test]
fn an_appearance_is_a_color_scheme_for_the_view_and_all_it_holds() {
    for path in list(&json!([
        "AppKit.NSApplication.appearance",
        "AppKit.NSAppearanceCustomization.appearance"
    ])) {
        same!(
            converted(&path, "darkAqua", undef(), undef(), undef())["colorScheme"]["value"],
            "dark"
        );
        same!(
            converted(&path, "aqua", undef(), undef(), undef())["colorScheme"]["value"],
            "light"
        );
        same!(
            size(
                &converted(
                    &path,
                    "accessibilityHighContrastAqua",
                    undef(),
                    undef(),
                    undef()
                )["open"]
            ),
            1
        );
    }
    fn traits(value: impl Js) -> V {
        converted(
            "UIKit.UIView.traitOverrides",
            &value,
            json!([]),
            "iOS",
            undef(),
        )
    }
    same!(
        traits(json!({"userInterfaceStyle": {"value": "dark"}}))["colorScheme"]["value"],
        "dark"
    );
    same!(
        size(
            &traits(json!({"userInterfaceStyle": {"value": "dark"}, "displayScale": {"value": 3}}))
                ["open"]
        ),
        1
    );
}

#[test]
fn a_hidden_view_leaves_its_stack_unless_the_stack_keeps_its_room() {
    fn hidden(detaches: impl Js) -> V {
        let detaches = json!(detaches);
        converted(
            "AppKit.NSView.hidden",
            true,
            (if !known(&detaches) {
                json!([])
            } else {
                json!([["AppKit.NSStackView.detachesHiddenViews", detaches]])
            }),
            "macOS",
            json!({"parent": "row"}),
        )
    }
    same!(hidden(undef())["display"]["value"], "none");
    same!(hidden(true)["display"]["value"], "none");
    same!(hidden(false), {"visibility": {"kind": "keyword", "value": "hidden"}, "open": []});
}

#[test]
fn grid_rows_and_columns_give_their_cells_a_width_and_a_baseline() {
    let made4 = converted(
        "AppKit.NSGridColumn.width",
        ordered(&[("value", json!(80)), ("unit", json!("dp"))]),
        undef(),
        undef(),
        undef(),
    );
    same!(
        json!([made4["width"]["value"], made4["boxSizing"]["value"]]),
        [80, "border-box"]
    );
    same!(
        converted(
            "AppKit.NSGridRow.rowAlignment",
            "firstBaseline",
            undef(),
            undef(),
            undef()
        )["alignItems"]["value"],
        "baseline"
    );
    same!(
        converted(
            "AppKit.NSGridCell.rowAlignment",
            "firstBaseline",
            undef(),
            undef(),
            undef()
        )["alignSelf"]["value"],
        "baseline"
    );
    same!(converted("AppKit.NSGridCell.rowAlignment", "inherited", undef(), undef(), undef()), {"open": []});
    same!(
        size(
            &converted(
                "AppKit.NSGridRow.rowAlignment",
                "lastBaseline",
                undef(),
                undef(),
                undef()
            )["open"]
        ),
        1
    );
}

#[test]
fn text_without_a_side_follows_its_writing_direction_or_the_language() {
    let path = "UIKit.NSTextLayoutManager.resolvesNaturalAlignmentWithBaseWritingDirection";
    let side = |value: V, direction: V| {
        converted(
            path,
            &value,
            (if truthy(&direction) {
                json!([[
                    "UIKit.UIApplication.userInterfaceLayoutDirection",
                    direction
                ]])
            } else {
                json!([])
            }),
            "iOS",
            json!({"direction": "ltr"}),
        )
    };
    same!(side(json!(true), undef()), {"open": []});
    same!(
        each_of(&json!(["leftToRight", "rightToLeft"]), |direction| side(
            json!(false),
            direction.clone()
        )["textAlign"]["value"]
            .clone()),
        ["start", "end"]
    );
    says(
        &side(json!(false), undef())["open"][0],
        &["language of the user"],
    );
}

#[test]
fn a_rendering_attribute_paints_its_run_and_one_that_moves_text_is() {
    fn added(name: impl Js, value: impl Js) -> V {
        let value = json!(value);
        converted(
            "UIKit.NSTextLayoutManager.addRenderingAttribute(_:value:for:)",
            json!({"_": {"value": name}, "value": {"value": value}}),
            json!([]),
            "iOS",
            undef(),
        )
    }
    assert!(size(&added("backgroundColor", json!([255, 221, 0, 255]))["open"]) == 0.);
    says(&added("kern", 4)["open"][0], &["only paints"]);
}

#[test]
fn the_textured_ground_of_a_scrubber_has_a_darker_stripe_at_every() {
    // Measured on macOS 26.5: the stripes begin at the left edge of the scrubber, in both appearances.
    let made5 = converted(
        "AppKit.NSScrubber.backgroundColor",
        json!({"api": "AppKit.NSColor.scrubberTexturedBackgroundColor"}),
        undef(),
        undef(),
        undef(),
    );
    let made6 = made5["fillLayers"]["layers"][0]["paint"].clone();
    same!(made6["repeating"], true);
    same!(
        each_of(&made6["stops"], |row7| json!([
            row7["color"],
            row7["start"]["value"],
            row7["end"]["value"]
        ])),
        [["#444444", 0, 3], ["#333333", 3, 4]]
    );
    same!(made5["open"], []);
    same!(
        converted(
            "AppKit.NSScrubber.backgroundColor",
            json!([1, 2, 3, 255]),
            undef(),
            undef(),
            undef()
        )["background"]["value"],
        "#010203ff"
    );
}
