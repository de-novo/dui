//! Apple inputs that had no place in the model before: values, joined inputs and refusals.
use super::*;

fn from() -> V {
    json!({"syntax": "inline", "text": "test", "location": {"file": "test", "line": 1, "column": 1, "start": 0, "end": 4}})
}
fn fact(input: impl Js, value: impl Js, more: impl Js) -> V {
    let input = json!(input);
    let (platform, path) = word(&input).split_once("/").expect("a platform and a path");
    let more = preset(more, json!({}));
    with(
        json!({"platform": platform, "path": path, "value": value, "from": from()}),
        more.clone(),
    )
}
fn dp(value: impl Js) -> V {
    json!({"value": value, "unit": "dp"})
}
fn bare(value: impl Js) -> V {
    let value = json!(value);
    if value["kind"] == "keyword" || value["kind"] == "number" {
        value["value"].clone()
    } else {
        value.clone()
    }
}
fn drawn(facts: impl Js) -> V {
    let made = convert_element(&facts);
    let parts = or(&made["parts"], &json!([])).clone();
    let all = cat(&[
        made["style"].clone(),
        flat(&each_of(&parts, |part| part["style"].clone())),
    ]);
    object(&each_of(&all, |row2| {
        json!([row2["property"], bare(&row2["value"])])
    }))
}
fn operations(facts: impl Js) -> V {
    let facts = json!(facts);
    drawn(cat(std::slice::from_ref(&facts)))["filter"]["operations"].clone()
}
const S: &str = "iOS/SwiftUICore.";
const U: &str = "iOS/UIKit.";
const LAYER: &str = "QuartzCore.CALayer.";
#[test]
fn a_foreground_layer_color_matrix_takes_the_paint_it_is_for() {
    let half = json!({"r1": 0.5, "g2": 0.5, "b3": 0.5, "a4": 1});
    let on = |name: V, marked: V| {
        let value = with(
            json!({"matrix": {"value": half}}),
            if !known(&marked) {
                json!({})
            } else {
                json!({"marked": {"value": marked}})
            },
        );
        let made3 = convert_element(json!([fact(
            format!(
                "macOS/SwiftUICore._ForegroundLayerColorMatrixEffect.{}",
                say(&name)
            ),
            &value,
            undef()
        )]));
        let unresolved_style = or(&made3["unresolvedStyle"], &json!([])).clone();
        json!([
            each_of(&made3["style"], |row4| {
                let values = &row4["value"]["operations"][0]["values"];
                list(values).iter().step_by(6).cloned().collect()
            }),
            size(&unresolved_style)
        ])
    };
    let taken = json!([[[0.5, 0.5, 0.5, 1]], 0]);
    same!(
        json!([
            on(json!("foreground"), json!(true)),
            on(json!("background"), json!(false))
        ]),
        [taken, taken]
    );
    same!(
        json!([
            on(json!("foreground"), json!(false)),
            on(json!("background"), json!(true))
        ]),
        [[[], 0], [[], 0]]
    );
    // Whether the app marked the paint is a fact of the app and not guessed.
    same!(
        json!([
            on(json!("foreground"), undef()),
            on(json!("background"), undef())
        ]),
        [[[], 1], [[], 1]]
    );
}

#[test]
fn swiftui_color_effects_give_the_pixels_that_imagerenderer_draws() {
    // Measured on macOS 26 with sRGB (51, 128, 204): what each effect gives, of 255.
    fn channel(cells: V) -> f64 {
        list(&cells)
            .iter()
            .zip([51. / 255., 128. / 255., 204. / 255., 1., 1.])
            .map(|(cell, part)| num(cell) * part)
            .sum()
    }
    fn apply(given5: impl Js) -> V {
        let given5 = json!(given5);

        each_of(&json!([0, 5, 10, 15]), |row| {
            json!(
                (255.
                    * 1.0_f64.min(channel(slice(
                        &given5[0]["values"],
                        (num(row)) as isize,
                        Some((num(row) + 5.) as isize)
                    ))))
                .round()
            )
        })
    }
    fn near(given: V, expected: V) {
        for (at, n) in list(&given).iter().enumerate() {
            assert!(
                (num(n) - num(&expected[at])).abs() <= 1.,
                "{given} for {expected}"
            );
        }
    }
    near(
        apply(operations(json!([fact(
            format!("{S}View.luminanceToAlpha()"),
            json!({}),
            undef()
        )]))),
        json!([0, 0, 0, 117]),
    );
    near(
        apply(operations(json!([fact(
            format!("{S}View.colorMultiply(_:)"),
            json!([128, 64, 255, 128]),
            undef()
        )]))),
        json!([26, 32, 204, 128]),
    );
    fn mono(part: impl Js, value: impl Js) -> V {
        let part = json!(part);
        fact(
            format!("macOS/SwiftUICore._ColorMonochromeEffect.{}", say(&part)),
            &value,
            undef(),
        )
    }
    let tint = mono("color", json!([255, 128, 0, 255]));
    near(apply(operations(json!([tint]))), json!([117, 58, 0, 255]));
    near(
        apply(operations(json!([tint, mono("amount", 0.5)]))),
        json!([84, 93, 102, 255]),
    );
    near(
        apply(operations(json!([
            tint,
            mono("amount", 0.5),
            mono("bias", 0.2)
        ]))),
        json!([109, 106, 102, 255]),
    );
    assert!(!known(&operations(json!([mono("amount", 0.5)]))));
}

#[test]
fn a_shadow_style_falls_under_the_shape_or_lies_inside_it() {
    fn style(type_: impl Js) -> V {
        fact(
            format!("{S}ShapeStyle.shadow(_:)"),
            json!({"type": {"value": type_}, "radius": dp(3), "x": dp(1), "y": dp(2)}),
            undef(),
        )
    }
    let shadow = json!({"x": dp(1), "y": dp(2), "blur": dp(6)});
    same!(
        operations(json!([style("drop")])),
        [with(
            with(json!({"kind": "dropShadow"}), shadow.clone()),
            json!({"color": "#00000054"})
        )]
    );
    same!(
        drawn(json!([style("inner")]))["boxShadow"],
        "inset 1px 2px 6px 0px #0000008c"
    );
}

#[test]
fn a_turn_in_depth_is_seen_from_the_longer_side_of_the_box() {
    // crates/dui-layout checks these operations against the places that SwiftUI draws.
    fn turn(more: impl Js, input: impl Js) -> V {
        let more = json!(more);
        let input = preset(
            input,
            format!("{S}View.rotation3DEffect(_:axis:anchor:anchorZ:perspective:)"),
        );
        drawn(json!([fact(
            &input,
            with(
                json!({"angle.degrees": {"value": 40}, "axis.y": {"value": 1}}),
                more.clone()
            ),
            undef()
        )]))
    }
    let rotate3d = json!({"x": 0, "y": 1, "z": 0, "degrees": 40});
    same!(turn(json!({}), undef())["transform"]["operations"], [{"rotate3d": rotate3d}, {"perspective": {"longerSides": 1}}]);
    let near = turn(
        json!({"anchorZ": dp(30), "perspective": {"value": 0.5}, "anchor.x": {"value": 0}}),
        undef(),
    );
    let zero = json!({"value": 0, "unit": "px"});
    same!(near["transform"]["operations"], [{"translate": {"x": zero, "y": zero, "z": dp(-30)}}, {"rotate3d": rotate3d}, {"perspective": {"longerSides": 2}}]);
    same!(near["transformOriginX"]["value"], 0);
    let flat = json!({"perspective": {"value": 0}});
    same!(turn(&flat, undef())["transform"]["operations"], [{"rotate3d": rotate3d}]);
    for owner in list(&json!(["View", "VisualEffect"])) {
        let input = format!(
            "macOS/SwiftUICore.{}.rotation3DEffect(_:axis:y:z:)",
            say(owner)
        );
        same!(turn(&flat, &input), turn(&flat, undef()));
    }
}

#[test]
fn a_second_turn_in_depth_starts_from_the_flat_picture_of_the_first() {
    let turn = fact(
        format!("{S}View.rotation3DEffect(_:axis:anchor:anchorZ:perspective:)"),
        json!({"angle.degrees": {"value": 40}, "axis.y": {"value": 1}}),
        undef(),
    );
    let once = drawn(json!([turn]))["transform"]["operations"].clone();
    let flat = json!({"scale": {"x": 1, "y": 1, "z": 1e-6}});
    same!(
        drawn(json!([turn, turn]))["transform"]["operations"],
        cat(&[once.clone(), json!([flat]), once.clone()])
    );
}

#[test]
fn a_style_blends_as_the_view_it_fills_does() {
    for platform in list(&json!(["iOS", "macOS"])) {
        let blend = |mode: V| {
            drawn(json!([fact(
                format!("{}/SwiftUICore.ShapeStyle.blendMode(_:)", say(platform)),
                &mode,
                undef()
            )]))
        };
        same!(blend(json!("multiply"))["blendMode"], "multiply");
        same!(blend(json!("plusLighter"))["blendMode"], "plus-lighter");
    }
    // Under content it blends without that content, which one element cannot say.
    let fill = json!({"style.color": {"value": [255, 0, 0, 255]}});
    let made6 = convert_element(json!([
        fact(
            format!("{S}View.background(_:ignoresSafeAreaEdges:)"),
            &fill,
            undef()
        ),
        fact(format!("{S}ShapeStyle.blendMode(_:)"), "multiply", undef())
    ]));
    same!(
        each_of(&made6["style"], |row7| row7["property"].clone()),
        ["background"]
    );
    says(
        &made6["unresolvedStyle"][0]["reason"],
        &["blends the paint"],
    );
}

#[test]
fn a_sublayer_transform_converts_only_as_a_viewer_distance() {
    fn matrix(m34: impl Js, m11: impl Js) -> V {
        let m11 = preset(m11, 1);
        fact(
            format!("iOS/{LAYER}sublayerTransform"),
            json!([m11, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, m34, 0, 0, 0, 1]),
            undef(),
        )
    }
    same!(
        drawn(json!([matrix(-1. / 400., undef())]))["perspectiveDistance"],
        with(json!({"kind": "length"}), dp(400))
    );
    same!(
        drawn(json!([matrix(0, undef())]))["perspectiveDistance"],
        "none"
    );
    same!(drawn(json!([matrix(-1. / 400., 2)])), {});
}

#[test]
fn the_bottom_edge_of_an_antialiasing_mask_is_the_one_of_the_least_y() {
    let edges = json!(["layerBottomEdge", "layerLeftEdge"]);
    let mask = |platform: V, more: V| {
        drawn(json!([fact(
            format!("{}/{LAYER}edgeAntialiasingMask", say(&platform)),
            &edges,
            &more
        )]))["edgeAntialiasing"]
            .clone()
    };
    // Measured with UIKit (`edges-*`): a layer that is not told to smooth its edges smooths none.
    same!(mask(json!("iOS"), undef()), "none");
    fn allowed(value: impl Js, more: impl Js) -> V {
        let more = json!(more);
        drawn(cat(&[
            json!([fact(
                format!("iOS/{LAYER}allowsEdgeAntialiasing"),
                &value,
                undef()
            )]),
            more.clone(),
        ]))["edgeAntialiasing"]
            .clone()
    }
    let given = fact(format!("iOS/{LAYER}edgeAntialiasingMask"), &edges, undef());
    same!(
        json!([
            allowed(true, json!([given])),
            allowed(false, json!([given])),
            allowed(true, json!([]))
        ]),
        ["top left", "none", "top right bottom left"]
    );
    same!(mask(json!("macOS"), undef()), "bottom left");
    same!(mask(json!("macOS"), json!({"yAxis": "down"})), "top left");
}

#[test]
fn a_path_casts_the_shadow_of_its_layer_in_place_of_what_the_layer() {
    fn cast(more: impl Js) -> V {
        let more = json!(more);
        sorted(&keys(&drawn(cat(&[
            json!([fact(format!("iOS/{LAYER}shadowOpacity"), 0.5, undef())]),
            more.clone(),
        ]))))
    }
    same!(cast(json!([])), ["filter"]);
    let path = fact(
        format!("iOS/{LAYER}shadowPath"),
        json!({"data": "M0 0H12L6 8Z", "fillType": "evenOdd"}),
        undef(),
    );
    same!(
        cast(json!([path])),
        [
            "shadowBlur",
            "shadowColor",
            "shadowOutline",
            "shadowSpread",
            "shadowX",
            "shadowY"
        ]
    );
}

fn layer_shadow(part: impl Js, value: impl Js, more: impl Js) -> V {
    let part = json!(part);
    fact(format!("iOS/{LAYER}shadow{}", say(&part)), &value, &more)
}
fn ui_shadow(part: impl Js, value: impl Js, more: impl Js) -> V {
    let part = json!(part);
    fact(
        format!("{U}UIShadowProperties.{}", say(&part)),
        &value,
        &more,
    )
}
fn triangle() -> V {
    json!({"data": "M0 0H12L6 8Z", "fillType": "nonzero"})
}
fn offset(x: impl Js, y: impl Js) -> V {
    json!({"width": dp(&x), "height": dp(&y)})
}
#[test]
fn uikit_casts_from_view_bounds_calayer_from_composited_alpha_without() {
    let visible = ui_shadow("opacity", 0.5, undef());
    let zero = json!([
        ui_shadow("offset", offset(0, 0), undef()),
        ui_shadow("radius", 0, json!({"unit": "dp"}))
    ]);
    let clear = fact(
        format!("iOS/{LAYER}backgroundColor"),
        json!([12, 34, 56, 0]),
        undef(),
    );
    let bounds = drawn(json!([visible]));
    same!(bounds, drawn(cat(&[zero.clone(), json!([visible])])));
    same!(bounds["shadowY"]["value"], 0);
    same!(bounds["shadowBlur"]["value"], 0);
    same!(bounds["shadowColor"]["value"], "#00000080");
    assert!(!known(&bounds["filter"]));
    let tinted = drawn(json!([
        visible,
        clear,
        ui_shadow("color", json!([15, 90, 200, 128]), undef()),
        ui_shadow("offset", offset(-4, 9), undef()),
        ui_shadow("radius", 5, json!({"unit": "dp"}))
    ]));
    same!(
        json!([
            tinted["shadowX"]["value"],
            tinted["shadowY"]["value"],
            tinted["shadowBlur"]["value"],
            tinted["shadowColor"]["value"]
        ]),
        [-4, 9, 10, "#0f5ac840"]
    );
    same!(tinted["background"]["value"], "#0c223800");
    assert!(!known(&tinted["shadowOutline"]));
    assert!(!known(&tinted["filter"]));
    let cast = drawn(json!([clear, layer_shadow("Opacity", 0.5, undef())]));
    same!(cast["filter"]["operations"][0]["kind"], "dropShadow");
    assert!(!known(&cast["shadowY"]));
    assert!(!known(
        &drawn(cat(std::slice::from_ref(&zero)))["shadowColor"]
    ));
    assert!(!known(
        &drawn(json!([visible, ui_shadow("opacity", 0, undef())]))["shadowColor"]
    ));
}

#[test]
fn nullable_shadow_paths_clear_and_replace_an_earlier_path_in() {
    for row8 in list(&json!([
        [
            ui_shadow("opacity", 0.5, undef()),
            ui_shadow("path", triangle(), undef()),
            ui_shadow("path", NULL, undef())
        ],
        [
            layer_shadow("Opacity", 0.5, undef()),
            layer_shadow("Path", triangle(), undef()),
            layer_shadow("Path", NULL, undef())
        ]
    ])) {
        let ui = word(&row8[0]["path"]).starts_with("UIKit.");
        let normal = drawn(json!([row8[0]]));
        for list in list(&json!([[row8[2]], [row8[1], row8[2]]])) {
            same!(
                convert_element(cat(&[json!([row8[0]]), list.clone()]))["unresolvedStyle"],
                []
            );
            same!(
                drawn(cat(&[json!([row8[0]]), list.clone()])),
                with(normal.clone(), json!({"shadowOutline": "none"}))
            );
        }
        for list in list(&json!([[row8[1]], [row8[2], row8[1]]])) {
            same!(
                convert_element(cat(&[list.clone(), json!([row8[0]])]))["unresolvedStyle"],
                []
            );
            let cast = drawn(cat(&[list.clone(), json!([row8[0]])]));
            same!(cast["shadowOutline"]["kind"], "clipShape");
            same!(
                cast["shadowY"]["value"],
                (if ui { json!(0) } else { json!(-3) })
            );
            same!(
                cast["shadowBlur"]["value"],
                (if ui { json!(0) } else { json!(6) })
            );
            assert!(!known(&cast["filter"]));
        }
    }
}

#[test]
fn resetting_a_shadow_path_preserves_other_filters_in_declaration() {
    let contrast = fact(format!("{S}View.contrast(_:)"), 1.5, undef());
    let made9 = operations(json!([contrast]));
    let made10 = operations(json!([layer_shadow("Opacity", 0.5, undef())]));
    for ui in list(&json!([false, true])) {
        let path = |value: V| {
            if truthy(ui) {
                ui_shadow("path", &value, undef())
            } else {
                layer_shadow("Path", &value, undef())
            }
        };
        for opacity in list(&json!([0, 0.5])) {
            let alpha = if truthy(ui) {
                ui_shadow("opacity", opacity, undef())
            } else {
                layer_shadow("Opacity", opacity, undef())
            };
            let extra = if truthy(ui) || !truthy(opacity) {
                json!([])
            } else {
                json!([made10[0]])
            };
            for paths in list(&json!([[], [path(NULL)], [path(triangle()), path(NULL)]])) {
                for first in list(&json!([false, true])) {
                    let facts = if truthy(first) {
                        cat(&[json!([contrast, alpha]), paths.clone()])
                    } else {
                        cat(&[json!([alpha]), paths.clone(), json!([contrast])])
                    };
                    let made11 = convert_element(&facts);
                    same!(made11["unresolvedStyle"], []);
                    let filters = keep(&made11["style"], |s| s["property"] == "filter");
                    same!(
                        each_of(&filters, |s| s["value"]["operations"].clone()),
                        [(if truthy(first) {
                            cat(&[json!([made9[0]]), extra.clone()])
                        } else {
                            cat(&[extra.clone(), json!([made9[0]])])
                        })]
                    );
                }
            }
            same!(
                operations(json!([contrast, alpha, path(triangle())])),
                [made9[0]]
            );
        }
    }
}

#[test]
fn gradient_contents_do_not_change_how_either_sdk_selects_its_shadow() {
    fn colors(alpha: impl Js) -> V {
        fact(
            "iOS/QuartzCore.CAGradientLayer.colors",
            json!([[9, 8, 7, alpha], [1, 2, 3, 255]]),
            undef(),
        )
    }
    for opacity in list(&json!([
        ui_shadow("opacity", 1, undef()),
        layer_shadow("Opacity", 1, undef())
    ])) {
        let shadow = drawn(json!([opacity]));
        let made12 = drawn(json!([colors(255), opacity]));
        let rest = without(&made12, &["fillLayers"]);
        assert!(truthy(&made12["fillLayers"]));
        same!(rest, shadow);
        // A translucent gradient remains unconverted, independently of the shadow.
        same!(
            size(&convert_element(json!([colors(0), opacity]))["unresolvedStyle"]),
            1
        );
        same!(drawn(json!([colors(0), opacity])), shadow);
    }
}

#[test]
fn an_unreadable_shadow_path_cannot_claim_a_bounds_or_alpha_shadow() {
    let ink = fact(
        format!("iOS/{LAYER}backgroundColor"),
        json!([1, 2, 3, 255]),
        undef(),
    );
    for value in list(&json!([false, 0, "", {"data": "bad"}, undef(), {"api": "unknown"}])) {
        for row13 in list(&json!([
            [
                ui_shadow("opacity", 1, undef()),
                ui_shadow("path", value, undef())
            ],
            [
                layer_shadow("Opacity", 1, undef()),
                layer_shadow("Path", value, undef())
            ]
        ])) {
            let made14 = convert_element(json!([ink, row13[0], row13[1]]));
            same!(size(&made14["unresolvedStyle"]), 2);
            let words =
                [0, 1].map(|at| word(&made14["unresolvedStyle"][at]["reason"]).to_lowercase());
            assert!(words[0].contains("shadow"), "{words:?}");
            assert!(
                words[1].contains("unresolved") || words[1].contains("unknown"),
                "{words:?}"
            );
            same!(
                each_of(&made14["style"], |s| s["property"].clone()),
                ["background"]
            );
        }
    }
}

#[test]
fn a_background_configuration_preserves_an_explicit_reset_and_a() {
    fn bundle(path: impl Js) -> V {
        fact(
            format!("{U}UIBackgroundConfiguration.shadowProperties"),
            json!({"opacity": {"value": 0.5}, "path": path}),
            undef(),
        )
    }
    let previous = ui_shadow("path", triangle(), undef());
    let reset = bundle(json!({"value": null}));
    same!(
        drawn(json!([previous, reset])),
        with(
            drawn(json!([ui_shadow("opacity", 0.5, undef())])),
            json!({"shadowOutline": "none"})
        )
    );
    same!(
        convert_element(json!([previous, reset]))["unresolvedStyle"],
        []
    );
    let unknown = bundle(json!({"value": null, "problem": "Path is dynamic"}));
    let result = convert_element(json!([unknown]));
    same!(result["style"], []);
    assert!(
        list(&result["unresolvedStyle"])
            .iter()
            .any(|s| s["reason"] == "Path is dynamic")
    );
}

#[test]
fn bad_shadow_members_cannot_use_defaults_or_discard_a_valid_sibling() {
    let ink = fact(
        format!("{U}UIView.backgroundColor"),
        json!([20, 30, 40, 255]),
        undef(),
    );
    for bad in list(&json!([
        ui_shadow("color", json!({"api": "unknown"}), undef()),
        ui_shadow("color", json!([1, 2, 3, 4]), json!({"unit": "dp"})),
        ui_shadow("offset", json!({"width": dp(1)}), undef()),
        ui_shadow("radius", -1, json!({"unit": "dp"})),
        ui_shadow("opacity", 2, undef()),
        layer_shadow("Radius", 2, json!({"unit": "dp"}))
    ])) {
        let result = convert_element(json!([ink, ui_shadow("opacity", 0.5, undef()), bad]));
        assert!(
            truthy(&json!(size(&result["unresolvedStyle"]))),
            "{}",
            say(&bad["path"])
        );
        check(
            &each_of(&result["style"], |s| s["property"].clone()),
            &json!(["background"]),
            word(&bad["path"]),
        );
    }
    assert!(truthy(&json!(size(
        &convert_element(json!([ui_shadow("radius", -1, json!({"unit": "dp"}))]))["unresolvedStyle"]
    ))));
    same!(drawn(json!([ui_shadow("opacity", 0, undef())])), {});
}

#[test]
fn ticks_are_shares_of_the_range_of_the_slider() {
    let slider = "iOS/SwiftUI.Slider.init(value:in:neutralValue:enabledBounds:label:currentValueLabel:minimumValueLabel:maximumValueLabel:ticks:onEditingChanged:)";
    let ticks = |values: V, given15: V| {
        let given15 = preset(given15, json!([0, 100]));
        drawn(json!([fact(slider, json!({"ticks": {"value": values}, "in.lowerBound": {"value": given15[0]}, "in.upperBound": {"value": given15[1]}}), undef())]))["tickMarkPositions"].clone()
    };
    same!(ticks(json!([20, 50]), undef()), r#""0.2 0.5""#);
    same!(ticks(json!([20, 50]), json!([10, 50])), r#""0.25 1""#);
    assert!(!known(&ticks(json!([120]), undef())));
}

#[test]
fn list_markers_keep_their_format_and_the_marker_of_the_list_around() {
    fn lists(values: impl Js) -> V {
        drawn(json!([fact(
            format!("{U}NSParagraphStyle.textLists"),
            &values,
            undef()
        )]))["listMarkerFormat"]
            .clone()
    }
    fn list(marker_format: impl Js, list_options: impl Js) -> V {
        let list_options = preset(list_options, json!([]));
        json!({"markerFormat": marker_format, "listOptions": list_options})
    }
    same!(
        lists(json!([list("lowercaseAlpha", undef())])),
        r#""{lower-alpha}""#
    );
    let nested = list("{decimal}.", json!(["prependEnclosingMarker"]));
    same!(
        lists(json!([list("{decimal}", undef()), nested])),
        r#""{enclosing}{decimal}.""#
    );
    same!(lists(json!([])), "auto");
    assert!(!known(&lists(json!([list("{klingon}", undef())]))));
}

#[test]
fn a_list_counts_from_its_start_number_and_a_list_inside_another_from() {
    for type_ in list(&json!([U, "macOS/AppKit."])) {
        let lists = |values: V| {
            drawn(json!([fact(
                format!("{}NSParagraphStyle.textLists", say(type_)),
                &values,
                undef()
            )]))["listMarkerFormat"]
                .clone()
        };
        fn list(marker_format: impl Js, starting_item_number: impl Js) -> V {
            json!({"markerFormat": marker_format, "listOptions": [], "startingItemNumber": starting_item_number})
        }
        same!(lists(json!([list("{decimal}.", 5)])), r#""{decimal}." 5"#);
        same!(lists(json!([list("{decimal}.", 0)])), r#""{decimal}.""#);
        same!(
            lists(json!([list("{decimal}.", 2), list("{decimal})", 5)])),
            r#""{decimal})" 2"#
        );
        same!(
            lists(json!([
                list("{decimal}.", undef()),
                list("{decimal})", 5),
                list("({decimal})", 9)
            ])),
            r#""({decimal})" 5"#
        );
    }
}

#[test]
fn the_two_switches_of_a_layout_manager_join_into_one_set_of_marks() {
    fn shows(name: impl Js, value: impl Js) -> V {
        let name = json!(name);
        fact(
            format!("{U}NSLayoutManager.shows{}", say(&name)),
            &value,
            undef(),
        )
    }
    fn marks(facts: impl Js) -> V {
        let facts = json!(facts);
        drawn(cat(std::slice::from_ref(&facts)))["invisibleCharacterMarks"].clone()
    }
    same!(
        marks(json!([
            shows("InvisibleCharacters", true),
            shows("ControlCharacters", true)
        ])),
        "spaces controls"
    );
    same!(marks(json!([shows("InvisibleCharacters", true)])), "spaces");
    same!(marks(json!([shows("ControlCharacters", true)])), "controls");
    same!(marks(json!([shows("InvisibleCharacters", false)])), "none");
}

#[test]
fn two_scroll_indicators_share_an_edge_only_when_they_agree_on_it() {
    fn insets(bar: impl Js, bottom: impl Js) -> V {
        let bar = json!(bar);
        let value = json!({"top": dp(1), "left": dp(2), "bottom": dp(&bottom), "right": dp(4)});
        fact(
            format!("{U}UIScrollView.{}ScrollIndicatorInsets", say(&bar)),
            &value,
            json!({"direction": "rtl"}),
        )
    }
    let both = drawn(json!([insets("vertical", 3), insets("horizontal", 3)]));
    let sides = each_of(&json!(["Start", "End", "Bottom"]), |side| {
        both[&format!("scrollbarInset{}", say(side))]["value"].clone()
    });
    same!(sides, [4, 2, 3]);
    same!(
        drawn(json!([insets("vertical", 3), insets("horizontal", 5)])),
        {}
    );
}

#[test]
fn a_section_header_is_pinned_at_the_edge_its_section_reaches() {
    let zero = with(json!({"kind": "length"}), dp(0));
    let pinned = json!({"position": "sticky", "top": zero, "bottom": zero});
    let item = format!("{U}NSCollectionLayoutBoundarySupplementaryItem.pinToVisibleBounds");
    let flow = "macOS/AppKit.NSCollectionViewFlowLayout.sectionHeadersPinToVisibleBounds";
    same!(drawn(json!([fact(&item, true, undef())])), pinned);
    same!(drawn(json!([fact(flow, true, undef())])), pinned);
    same!(
        drawn(json!([fact(
            "macOS/AppKit.NSTableView.floatsGroupRows",
            false,
            undef()
        )])),
        {}
    );
}

#[test]
fn content_priorities_name_the_axis_they_hold_for() {
    fn set(name: impl Js, priority: impl Js, axis: impl Js) -> V {
        let name = json!(name);
        fact(
            format!("{U}UIView.setContent{}Priority(_:for:)", say(&name)),
            json!({"priority": {"value": priority}, "axis": {"value": axis}}),
            undef(),
        )
    }
    same!(drawn(json!([set("Hugging", 251, "horizontal"), set("CompressionResistance", 749, "vertical")])), {"contentHuggingX": 251, "contentResistanceY": 749});
}

#[test]
fn a_text_style_carries_its_leading_to_the_text_that_takes_it() {
    fn tight(font: impl Js) -> V {
        json!({"api": "SwiftUICore.Font.leading(_:)", "args": {"self": {"value": font}, "leading": {"value": {"api": "SwiftUICore.Font.Leading.tight"}}}})
    }
    let reader = json!({"environment": {"contentSize": "large"}});
    let title = tight(json!({"api": "SwiftUICore.Font.title2"}));
    let style = drawn(json!([fact(format!("{S}View.font(_:)"), &title, &reader)]));
    // 28 points from line to line, of which the font fills 25.91; two less when it is tight.
    same!(style["fontLeading"]["value"], 0.0899);
    // A font of a given size has one leading (measured with NSFont on macOS 26).
    let fixed =
        json!({"api": "SwiftUICore.Font.system(size:weight:design:)", "args": {"size": dp(17)}});
    let plain = drawn(json!([fact(
        format!("{S}View.font(_:)"),
        tight(&fixed),
        undef()
    )]));
    assert!(!known(&plain["fontLeading"]));
    same!(plain["fontSize"]["value"], 17);
}

#[test]
fn a_step_of_a_superscript_is_four_tenths_of_the_line_of_the_font() {
    // `NSLayoutManager` raised by 94 points in a system font of 200, whose line is 235.5 points high.
    fn raised(steps: impl Js) -> V {
        drawn(json!([fact(
            "macOS/AppKit.Foundation.AttributeScopes.superscript",
            &steps,
            undef()
        )]))["verticalAlign"]
            .clone()
    }
    same!(raised(1), {"kind": "length", "value": 40, "unit": "percent"});
    same!(raised(-2), {"kind": "length", "value": -80, "unit": "percent"});
}

#[test]
fn one_shadow_cannot_mix_uikit_and_calayer_assignments_even_to_the() {
    let ink = fact(
        format!("{U}UIView.backgroundColor"),
        json!([20, 30, 40, 255]),
        undef(),
    );
    for pair in list(&json!([
        [
            ui_shadow("opacity", 0.5, undef()),
            layer_shadow("Opacity", 1, undef())
        ],
        [
            ui_shadow("opacity", 1, undef()),
            layer_shadow("Path", triangle(), undef())
        ],
        [
            ui_shadow("path", NULL, undef()),
            layer_shadow("Path", triangle(), undef())
        ],
        [
            ui_shadow("radius", 3, json!({"unit": "dp"})),
            layer_shadow("Opacity", 1, undef())
        ]
    ])) {
        for facts in list(&json!([pair, [pair[1], pair[0]]])) {
            let made16 = convert_element(cat(&[json!([ink]), facts.clone()]));
            same!(
                each_of(&made16["style"], |s| s["property"].clone()),
                ["background"]
            );
            same!(size(&made16["unresolvedStyle"]), 2);
            says(
                &made16["unresolvedStyle"][0]["reason"],
                &["UIKit", "CALayer"],
            );
        }
    }
    same!(drawn(json!([ui_shadow("path", triangle(), undef()), ui_shadow("path", NULL, undef())])), {"shadowOutline": "none"});
    same!(drawn(json!([layer_shadow("Path", NULL, undef())])), {"shadowOutline": "none"});
}

#[test]
fn independent_filters_compose_on_either_side_of_one_layer_shadow() {
    let contrast = fact(format!("{S}View.contrast(_:)"), 1.5, undef());
    let gray = fact(format!("{S}View.grayscale(_:)"), 0.5, undef());
    let opacity = layer_shadow("Opacity", 0.5, undef());
    let invert = fact(format!("{S}View.colorInvert()"), json!({}), undef());
    let a = operations(json!([contrast]))[0].clone();
    let b = operations(json!([gray]))[0].clone();
    let s = operations(json!([opacity]))[0].clone();
    for row17 in list(&json!([
        [[opacity, contrast, gray], [s, a, b]],
        [[gray, contrast, opacity], [b, a, s]],
        [[contrast, opacity, gray], [a, s, b]],
        [
            [contrast, invert, opacity, gray],
            cat(&[json!([a]), operations(json!([invert])), json!([s, b])])
        ],
        [[opacity, contrast, opacity, gray], [a, s, b]],
        [
            [
                gray,
                opacity,
                layer_shadow("Path", triangle(), undef()),
                layer_shadow("Path", NULL, undef()),
                contrast
            ],
            [b, s, a]
        ],
        [
            [contrast, layer_shadow("Opacity", 0, undef()), gray],
            [a, b]
        ]
    ])) {
        let made18 = convert_element(&row17[0]);
        same!(made18["unresolvedStyle"], []);
        same!(
            each_of(
                &keep(&made18["style"], |s| s["property"] == "filter"),
                |s| s["value"]["operations"].clone()
            ),
            [row17[1]]
        );
    }
}

#[test]
fn a_layer_shadow_cannot_silently_cross_another_effect_or_hide_a() {
    let ink = fact(
        format!("{U}UIView.backgroundColor"),
        json!([20, 30, 40, 255]),
        undef(),
    );
    let opacity = layer_shadow("Opacity", 0.5, undef());
    let contrast = fact(format!("{S}View.contrast(_:)"), 1.5, undef());
    for facts in list(&json!([
        [
            opacity,
            contrast,
            layer_shadow("Radius", 4, json!({"unit": "dp"}))
        ],
        [
            opacity,
            fact(format!("{S}View.opacity(_:)"), 0.7, undef()),
            contrast
        ],
        [
            contrast,
            fact(format!("{S}View.opacity(_:)"), 0.7, undef()),
            opacity
        ],
        [
            contrast,
            opacity,
            fact(format!("{S}View.grayscale(_:)"), -1, undef())
        ]
    ])) {
        let made19 = convert_element(cat(&[json!([ink]), facts.clone()]));
        assert!(truthy(&json!(size(&made19["unresolvedStyle"]))));
        assert!(
            list(&made19["style"])
                .iter()
                .any(|s| s["property"] == "background")
        );
        assert!(
            !list(&made19["style"])
                .iter()
                .any(|s| s["property"] == "filter")
        );
    }
    let unordered = convert_with(json!([opacity, contrast]), json!({"unordered": true}));
    assert!(truthy(&json!(size(&unordered["unresolvedStyle"]))));
    same!(unordered["style"], []);
}

#[test]
fn filter_assignments_need_a_single_owner_and_a_valid_position() {
    let multiply = fact(
        format!("{S}GraphicsContext.Filter.colorMultiply(_:)"),
        json!([0, 35, 80, 255]),
        undef(),
    );
    let luma = fact(
        format!("{S}GraphicsContext.Filter.luminanceToAlpha"),
        true,
        undef(),
    );
    let opacity = layer_shadow("Opacity", 0.7, undef());
    for filter in list(&json!([multiply, luma])) {
        same!(size(&operations(json!([filter]))), 1);
        for pair in list(&json!([[opacity, filter], [filter, opacity]])) {
            same!(
                operations(cat(std::slice::from_ref(pair))),
                flat(&each_of(pair, |f| operations(json!([f]))))
            );
        }
    }
    for list in list(&json!([
        [multiply, opacity, luma],
        [opacity, luma, multiply]
    ])) {
        let result = convert_element(list);
        same!(result["style"], []);
        same!(size(&result["unresolvedStyle"]), 3);
        says(
            &result["unresolvedStyle"][0]["reason"],
            &["Competing filter assignments"],
        );
    }
}
