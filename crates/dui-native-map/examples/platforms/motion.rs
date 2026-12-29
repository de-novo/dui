//! Motion inputs of the platforms as animations of the model. Curves and springs are checked
//! at several times by crates/dui-core/tests/native_motion.rs with the same fixture.
use super::*;

fn table() -> &'static V {
    read("rules/input/motion.v1.json")
}
fn from() -> V {
    json!({"syntax": "modifier", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn call(type_: impl Js, given: impl Js) -> V {
    let given = preset(given, json!({}));
    json!({"type": type_, "arguments": given})
}
fn percent(value: impl Js) -> V {
    json!({"value": value, "unit": "percent"})
}
fn px(value: impl Js) -> V {
    json!({"value": value, "unit": "px"})
}
fn timing_of(platform: impl Js, spec: impl Js) -> V {
    motion_fact("timingOf", json!([platform, spec]))
}
/// The opacity that the last digits of a color say, or a whole one without them.
fn opacity_of(color: &str) -> f64 {
    let digits = color.get(7..).filter(|digits| !digits.is_empty());
    let digits = digits.unwrap_or("ff");
    f64::from(u8::from_str_radix(digits, 16).expect("an opacity"))
}
fn motion(fact: impl Js, options: impl Js) -> V {
    let fact = json!(fact);
    let options = json!(options);
    convert_motion(
        json!([with(json!({"from": from()}), fact.clone())]),
        with(json!({"target": "card"}), options.clone()),
    )
}
fn animations(fact: impl Js, options: impl Js) -> V {
    let made = motion(&fact, &options);
    same!(made["unresolved"], []);
    made["animations"].clone()
}
fn reason(fact: impl Js, options: impl Js) -> V {
    let made2 = motion(&fact, &options);
    same!(made2["animations"], []);
    made2["unresolved"][0]["reason"].clone()
}
/// The values of a track by offset.
fn values(given3: impl Js) -> V {
    let given3 = json!(given3);

    each_of(&given3["keyframes"], |row4| {
        json!([
            row4["offset"],
            or(&row4["value"]["value"], &row4["value"]["operations"]).clone()
        ])
    })
}
/// The same model, with numbers as near as the recorded digits.
#[track_caller]
fn close(actual: impl Js, expected: impl Js, path: impl Js) {
    let path = preset(path, "");
    close_at(&json!(actual), &json!(expected), word(&path));
}
#[track_caller]
fn close_at(actual: &V, expected: &V, path: &str) {
    if let Some(wanted) = expected.as_f64() {
        let gap = (num(actual) - wanted).abs();
        assert!(
            gap <= 1e-6 * wanted.abs().max(1.),
            "{path}: {actual}, not {wanted}"
        );
        return;
    }
    let rows: Vec<_> = match expected {
        V::Array(rows) => {
            assert_eq!(list(actual).len(), rows.len(), "{path}");
            let rows = rows.iter().zip(list(actual)).enumerate();
            rows.map(|(at, (row, own))| (at.to_string(), own, row))
                .collect()
        }
        V::Object(fields) => {
            check(&keys(actual), &keys(expected), path);
            let fields = fields.iter();
            fields
                .map(|(name, field)| (name.clone(), &actual[name], field))
                .collect()
        }
        V::Null | V::Bool(_) | V::Number(_) | V::String(_) => return check(actual, expected, path),
    };
    for (name, own, row) in rows {
        close_at(own, row, &format!("{path}/{name}"));
    }
}
#[test]
fn each_spec_has_the_timing_the_sampler_is_checked_with() {
    for row6 in list(read("fixtures/native-motion/timings.json")) {
        let actual = without(
            &timing_of(&row6["platform"], &row6["spec"])["timing"],
            &["fill"],
        );
        close(&actual, &row6["timing"], &row6["name"]);
    }
}

#[test]
fn each_fact_has_the_animations_the_sampler_is_checked_with() {
    let rows = flat(&each_of(&json!(["frames", "shared"]), |file| {
        read(&format!("fixtures/native-motion/{}.json", word(file))).clone()
    }));
    // The boxes of one screen, each with facts of its own.
    for row7 in list(read("fixtures/native-motion/lookahead.json")) {
        let converted = each_of(&pairs(&row7["facts"]), |row8| {
            convert_motion(
                each_of(&row8[1], |fact| {
                    with(
                        json!({"from": from(), "platform": row7["platform"]}),
                        fact.clone(),
                    )
                }),
                json!({"target": row8[0]}),
            )
        });
        check(
            &flat(&each_of(&converted, |row9| row9["unresolved"].clone())),
            &json!([]),
            word(&row7["name"]),
        );
        close(
            flat(&each_of(&converted, |row10| row10["animations"].clone())),
            &row7["animations"],
            &row7["name"],
        );
    }
    for row11 in list(&rows) {
        let added = or(&row11["parts"], &json!([])).clone();
        let made12 = convert_motion(
            each_of(&row11["facts"], |fact| {
                with(
                    json!({"from": from(), "platform": row11["platform"]}),
                    fact.clone(),
                )
            }),
            with(json!({"target": "card"}), row11["options"].clone()),
        );
        check(&made12["unresolved"], &json!([]), word(&row11["name"]));
        close(&made12["animations"], &row11["animations"], &row11["name"]);
        close(&made12["parts"], &added, &row11["name"]);
    }
}

#[test]
fn every_curve_and_timing_of_the_table_converts_or_names_a_gap() {
    let made13 = table();
    fn walk(value: &V, gaps: &V) {
        let rows: Vec<&V> = match value {
            V::Array(rows) => rows.iter().collect(),
            V::Object(fields) => fields.values().collect(),
            V::Null | V::Bool(_) | V::Number(_) | V::String(_) => return,
        };
        if let Some(open) = value["open"].as_str() {
            assert!(truthy(&gaps[open]), "{open}");
        }
        for row in rows {
            walk(row, gaps);
        }
    }
    walk(&made13["platforms"], &made13["gaps"]);
    for row14 in list(&super::values(&made13["platforms"])) {
        for url in list(&super::values(or(&row14["sources"], &json!({})))) {
            begins(url, "https:");
        }
    }
}

#[test]
fn an_implicit_animation_declares_how_its_values_change() {
    let made15 = animations(
        json!({"platform": "Flutter", "motion": "widget", "type": "AnimatedOpacity", "inputs": ["opacity"], "arguments": {"duration": 200, "curve": "Curves.easeIn"}}),
        undef(),
    );
    same!(made15[0]["trigger"], {"kind": "change"});
    same!(made15[0]["tracks"], [{"property": "opacity"}]);
    same!(made15[0]["timing"]["durationMs"], 200);
    same!(made15[0]["timing"]["fill"], "both");
    let made16 = animations(
        json!({"platform": "iOS", "motion": "change", "inputs": ["UIKit.UIView.alpha", "UIKit.UIView.backgroundColor"], "spec": call("UIView.animate", json!({"withDuration": 0.3}))}),
        undef(),
    );
    same!(made16[0]["tracks"], [{"property": "opacity"}, {"property": "background"}]);
}

#[test]
fn keyframes_keep_their_times_values_and_curves() {
    let spec = call(
        "keyframes",
        json!({"durationMillis": 400, "at": [{"value": 0.2, "at": 100, "using": "FastOutSlowInEasing"}, {"value": 0.8, "at": 200}]}),
    );
    let made17 = animations(
        json!({"platform": "Compose", "motion": "animate", "input": "alpha", "values": {"from": 0, "to": 1}, "spec": spec}),
        undef(),
    );
    same!(
        values(&made17[0]["tracks"][0]),
        [[0, 0], [0.25, 0.2], [0.5, 0.8], [1, 1]]
    );
    same!(made17[0]["tracks"][0]["keyframes"][1]["easing"], {"kind": "cubicBezier", "points": [0.4, 0, 0.2, 1]});
    // CAKeyframeAnimation spreads values without times evenly, and a discrete one holds each.
    fn layer(given: impl Js) -> V {
        let given = json!(given);
        animations(json!({"platform": "iOS", "motion": "animate", "input": "opacity", "spec": call("CAKeyframeAnimation", with(json!({"duration": 1}), given.clone()))}), undef())[0].clone()
    }
    same!(
        values(&layer(json!({"values": [0, 1, 0.5]}))["tracks"][0]),
        [[0, 0], [0.5, 1], [1, 0.5]]
    );
    let held = layer(json!({"values": [0, 1], "calculationMode": "discrete"}))["tracks"][0].clone();
    same!(values(&held), [[0, 0], [0.5, 1], [1, 1]]);
    same!(held["keyframes"][0]["easing"]["kind"], "steps");
    // UIKit's keyframes start from the value before them.
    let spans = call(
        "UIView.animateKeyframes",
        json!({"withDuration": 1, "keyframes": [{"relativeStartTime": 0, "relativeDuration": 0.5, "value": 0.2}, {"relativeStartTime": 0.75, "relativeDuration": 0.25, "value": 1}]}),
    );
    let made18 = animations(
        json!({"platform": "iOS", "motion": "animate", "input": "alpha", "spec": spans}),
        undef(),
    );
    same!(
        values(&made18[0]["tracks"][0]),
        [[0, undef()], [0.5, 0.2], [0.75, 0.2], [1, 1]]
    );
    // SwiftUI keyframes say how long each takes.
    let track = call(
        "KeyframeTrack",
        json!({"keyframes": [call("LinearKeyframe", json!({"to": 1, "duration": 0.3})), call("MoveKeyframe", json!({"to": 0.5})), call("LinearKeyframe", json!({"to": 0, "duration": 0.1}))]}),
    );
    let made19 = animations(
        json!({"platform": "iOS", "motion": "animate", "input": "opacity", "values": {"from": 0}, "spec": track}),
        undef(),
    );
    same!(
        values(&made19[0]["tracks"][0]),
        [[0, 0], [0.75, 1], [0.75, 0.5], [1, 0]]
    );
    same!(made19[0]["timing"]["durationMs"], 400);
}

#[test]
fn one_axis_of_a_transform_moves_beside_the_others() {
    fn animate(input: impl Js, more: impl Js) -> V {
        let more = json!(more);
        animations(with(json!({"platform": "Compose", "motion": "animate", "input": input, "values": {"from": 0, "to": 10}, "unit": "px", "spec": call("tween", undef())}), more.clone()), undef())[0]["tracks"][0].clone()
    }
    let x = animate("translationX", undef());
    same!(x["part"], "translate");
    same!(values(&x), [[0, [{"translate": {"x": px(0), "y": px(0)}}]], [1, [{"translate": {"x": px(10), "y": px(0)}}]]]);
    same!(x["keyframes"][0]["composition"], "accumulate");
    same!(values(animate("scaleY", json!({"values": {"from": 1, "to": 2}})))[1], [1, [{"scale": {"x": 1, "y": 2}}]]);
    let turn = json!({"platform": "iOS", "motion": "animate", "input": "transform.rotation.z", "values": {"from": 0, "to": PI}, "spec": call("CAMediaTiming", json!({"duration": 1}))});
    same!(values(&animations(&turn, undef())[0]["tracks"][0])[1], [1, [{"rotate": {"degrees": 180}}]]);
    same!(
        reason(&turn, json!({"ownTransform": true})),
        format!(
            "{}: transform.rotation.z",
            say(&table()["gaps"]["mixedTransform"])
        )
    );
}

#[test]
fn compose_transitions_start_and_end_where_the_reference_says() {
    fn transition(value: impl Js, options: impl Js) -> V {
        animations(
            json!({"platform": "Compose", "motion": "transition", "transition": value}),
            &options,
        )
    }
    let made20 = transition(call("fadeIn", undef()), undef());
    same!(made20[0]["trigger"], {"kind": "presence", "phase": "enter"});
    same!(made20[0]["timing"]["easing"]["stiffness"], 400);
    same!(values(&made20[0]["tracks"][0]), [[0, 0], [1, undef()]]);
    let made21 = transition(
        call(
            "slideInHorizontally",
            json!({"animationSpec": call("tween", undef())}),
        ),
        undef(),
    );
    same!(values(&made21[0]["tracks"][0])[0], [0, [{"translate": {"x": percent(-50), "y": px(0)}}]]);
    let made22 = transition(call("expandVertically", undef()), undef());
    same!(made22[0]["geometry"], {"changes": "size", "from": {"width": 1, "height": 0}, "anchor": {"x": 0.5, "y": 1}, "clip": true});
    let made23 = transition(
        call("shrinkHorizontally", json!({"shrinkTowards": "Start"})),
        json!({"direction": "rtl"}),
    );
    same!(made23[0]["geometry"], {"changes": "size", "to": {"width": 0, "height": 1}, "anchor": {"x": 1, "y": 0.5}, "clip": true});
    // A scale around a corner also moves the node: half its size at scale 0.
    let made24 = transition(
        call(
            "scaleIn",
            json!({"transformOrigin": {"pivotFractionX": 0, "pivotFractionY": 1}}),
        ),
        undef(),
    );
    same!(values(&made24[0]["tracks"][1])[0], [0, [{"translate": {"x": percent(-50), "y": percent(50)}}]]);
    same!(
        size(&transition(
            call(
                "plus",
                json!({"transitions": [call("fadeIn", undef()), call("scaleIn", undef())]})
            ),
            undef()
        )),
        2
    );
    same!(
        size(&animations(
            json!({"platform": "Compose", "motion": "widget", "type": "AnimatedVisibility", "arguments": {}}),
            undef()
        )),
        4
    );
    let cross = animations(
        json!({"platform": "Compose", "motion": "widget", "type": "Crossfade", "arguments": {}}),
        undef(),
    );
    same!(
        each_of(&cross, |row25| json!([
            row25["trigger"]["phase"],
            row25["timing"]["durationMs"]
        ])),
        [["enter", 300], ["exit", 300]]
    );
}

#[test]
fn swiftui_transitions_move_by_the_nodes_own_size() {
    fn transition(value: impl Js, options: impl Js) -> V {
        animations(
            json!({"platform": "iOS", "motion": "transition", "transition": value, "spec": "default"}),
            &options,
        )
    }
    fn first(given26: impl Js) -> V {
        let given26 = json!(given26);

        find(&given26["tracks"][0]["keyframes"], |row27| {
            truthy(&row27["value"])
        })["value"]["operations"]
            .clone()
    }
    let made28 = transition("slide", undef());
    same!(first(&made28[0]), [{"translate": {"x": percent(-100), "y": percent(0)}}]);
    same!(first(&made28[1]), [{"translate": {"x": percent(100), "y": percent(0)}}]);
    same!(first(&transition("slide", json!({"direction": "rtl"}))[0]), [{"translate": {"x": percent(100), "y": percent(0)}}]);
    let push = transition(call("push", json!({"edge": ".bottom"})), undef());
    same!(each_of(&push, |v| first(v)), [[{"translate": {"x": percent(0), "y": percent(100)}}], [{"translate": {"x": percent(0), "y": percent(-100)}}]]);
    same!(push[0]["tracks"][1]["property"], "opacity");
    let mixed = transition(
        call(
            "asymmetric",
            json!({"insertion": "opacity", "removal": call("scale", json!({"scale": 0.5}))}),
        ),
        undef(),
    );
    same!(
        each_of(&mixed, |row29| json!([
            row29["trigger"]["phase"],
            row29["tracks"][0]["property"]
        ])),
        [["enter", "opacity"], ["exit", "transform"]]
    );
    let own = transition(
        call(
            "animation",
            json!({"transition": "opacity", "animation": call("linear", json!({"duration": 1}))}),
        ),
        undef(),
    );
    same!(own[0]["timing"]["durationMs"], 1000);
    says(
        &reason(
            json!({"platform": "iOS", "motion": "transition", "transition": "symbolEffect", "spec": "default"}),
            undef(),
        ),
        &["without a number"],
    );
    says(
        &reason(
            json!({"platform": "iOS", "motion": "transition", "transition": "opacity"}),
            undef(),
        ),
        &["no animation of its own"],
    );
}

#[test]
fn the_types_of_swiftuis_transitions_are_their_functions() {
    fn made(value: impl Js) -> V {
        animations(
            json!({"platform": "macOS", "motion": "transition", "transition": value, "spec": "default"}),
            undef(),
        )
    }
    let edge = json!({"edge": ".bottom"});
    for row30 in list(&json!([
        ["OpacityTransition", "opacity"],
        ["SlideTransition", "slide"],
        ["MoveTransition", "move", edge],
        ["PushTransition", "push", edge]
    ])) {
        check(
            &made(call(&row30[0], sent(&row30[2]))),
            &made(call(&row30[1], sent(&row30[2]))),
            word(&row30[0]),
        );
    }
    same!(made(call("IdentityTransition", undef())), []);
    let sides = json!({"insertion": "opacity", "removal": call("OffsetTransition", json!({"offset": {"width": 0, "height": 10}}))});
    same!(
        made(call("AsymmetricTransition", &sides)),
        made(call(
            "asymmetric",
            with(
                sides.clone(),
                json!({"removal": call("offset", json!({"y": 10}))})
            )
        ))
    );
}

#[test]
fn a_value_function_makes_a_transform() {
    fn moved(input: impl Js) -> V {
        json!({"platform": "iOS", "motion": "animate", "input": input, "values": {"from": 0, "to": 1}, "spec": call("CABasicAnimation", json!({"duration": 1, "valueFunction": "CAValueFunctionName.rotateX"}))})
    }
    same!(values(&animations(moved("transform"), undef())[0]["tracks"][0])[1], [1, [{"rotate3d": {"x": 1, "y": 0, "z": 0, "degrees": 180. / PI}}]]);
    says(
        &reason(moved("opacity"), undef()),
        &["values of a transform only"],
    );
}

#[test]
fn a_transition_of_the_application_starts_and_ends_as_its_body_drew() {
    fn combined(transitions: impl Js) -> V {
        call("combined", json!({"transitions": transitions}))
    }
    let ends = json!({"willAppear": combined(json!([call("offset", json!({"offset": [-20, 0]})), call("opacity", json!({"opacity": 0.25}))])), "didDisappear": combined(json!([call("scale", json!({"scale": 0.5}))]))});
    let found = animations(
        json!({"platform": "iOS", "motion": "transition", "transition": call("Transition", &ends), "spec": "default"}),
        undef(),
    );
    same!(
        each_of(&found, |row31| json!([
            row31["trigger"]["phase"],
            row31["tracks"][0]["property"]
        ])),
        [
            ["enter", "transform"],
            ["enter", "opacity"],
            ["exit", "transform"]
        ]
    );
    same!(
        found[1]["tracks"][0]["keyframes"][0]["value"]["value"],
        0.25
    );
    says(
        &reason(
            json!({"platform": "iOS", "motion": "transition", "transition": call("Transition", json!({"willAppear": "opacity"})), "spec": "default"}),
            undef(),
        ),
        &["not known"],
    );
}

#[test]
fn uikit_fits_a_spring_to_a_duration_or_keeps_the_length_of_its_own() {
    fn timing(type_: impl Js, given: impl Js) -> V {
        timing_of("iOS", call(&type_, &given))["timing"].clone()
    }
    fn animator(given: impl Js) -> V {
        let given = json!(given);
        timing(
            "UIViewPropertyAnimator",
            with(json!({"duration": 1}), given.clone()),
        )
    }
    // Read from the CASpringAnimation that UIKit of iOS 18 makes.
    close(
        animator(json!({"dampingRatio": 0.5})),
        json!({"easing": {"kind": "spring", "mass": 1, "stiffness": 161.7195025042, "damping": 12.7168983052}}),
        undef(),
    );
    close(
        animator(
            json!({"timingParameters": call("UISpringTimingParameters", json!({"dampingRatio": 0.5}))}),
        ),
        animator(json!({"dampingRatio": 0.5})),
        undef(),
    );
    close(
        animator(
            json!({"timingParameters": call("UISpringTimingParameters", json!({"duration": 0.5, "bounce": 0.3}))}),
        ),
        json!({"easing": {"kind": "spring", "mass": 1, "stiffness": 157.9136704174, "damping": 17.592918860}}),
        undef(),
    );
    close(
        animator(json!({"timingParameters": call("UISpringTimingParameters", undef())})),
        json!({"easing": {"kind": "spring", "mass": 3, "stiffness": 1000, "damping": 500}}),
        undef(),
    );
    let cubic = call(
        "UICubicTimingParameters",
        json!({"controlPoint1": {"x": 0.1, "y": 0.2}, "controlPoint2": {"x": 0.3, "y": 1}}),
    );
    same!(animator(json!({"timingParameters": cubic})), {"durationMs": 1000, "easing": {"kind": "cubicBezier", "points": [0.1, 0.2, 0.3, 1]}});
    // Read from SwiftUI's Spring: a ratio above 1 is taken as 1.
    close(
        &timing(
            "Spring",
            json!({"settlingDuration": 0.5, "dampingRatio": 1.5}),
        )["easing"],
        json!({"kind": "spring", "mass": 1, "stiffness": 341.0236977, "damping": 36.9336539}),
        undef(),
    );
    // The way there and back is one repetition, and three of them were read from the layer.
    let inner = call("UIView.animate", json!({"withDuration": 1}));
    same!(
        timing(
            "UIView.modifyAnimations",
            json!({"animation": inner, "withRepeatCount": 3, "autoreverses": true})
        )["iterations"],
        6
    );
    let repeat = timing(
        "UIView.animate",
        json!({"withDuration": 1, "options": [".repeat", ".autoreverse", ".curveLinear"]}),
    );
    same!(repeat, {"durationMs": 1000, "iterations": "infinite", "direction": "alternate"});
    same!(timing("UIView.beginAnimations", undef())["durationMs"], 200);
    // A `Spring` is exact by itself and moves in steps inside `spring`.
    assert!(!known(
        &timing("interpolatingSpring", json!({"spring": "bouncy"}))["easing"]["stepMs"]
    ));
    close(
        timing("spring", json!({"spring": "bouncy"})),
        timing("bouncy", undef()),
        undef(),
    );
}

#[test]
fn the_content_that_comes_is_stacked_by_the_z_index_of_its_transform() {
    fn content(given: impl Js, more: impl Js) -> V {
        let more = json!(more);
        animations(
            with(
                json!({"platform": "Compose", "motion": "widget", "type": "AnimatedContent", "arguments": given}),
                more.clone(),
            ),
            undef(),
        )
    }
    fn orders(all: impl Js) -> V {
        let all = json!(all);
        flat(&each_of(&all, |row32| {
            let tracks = or(&row32["tracks"], &json!([])).clone();
            each_of(
                &keep(&tracks, |row33| row33["property"] == "zIndex"),
                |row34| {
                    json!([
                        row32["trigger"]["phase"],
                        row34["keyframes"][0]["value"]["value"]
                    ])
                },
            )
        }))
    }
    same!(orders(content(json!({}), undef())), []);
    same!(
        orders(content(
            json!({"targetContentZIndex": -1}),
            json!({"initialContentZIndex": 0})
        )),
        [["enter", -1], ["exit", 0]]
    );
    same!(
        orders(content(
            json!({"targetContentZIndex": 2}),
            json!({"initialContentZIndex": 2})
        )),
        []
    );
    let made35 = convert_motion(
        json!([{"from": from(), "platform": "Compose", "motion": "widget", "type": "AnimatedContent", "arguments": {"targetContentZIndex": 1}}]),
        json!({"target": "card"}),
    );
    says(
        &made35["unresolved"][0]["reason"],
        &["`initialContentZIndex`"],
    );
}

#[test]
fn a_tooltip_of_material_3_fades_and_scales_from_0_8_as_it_shows_and() {
    let all = animations(
        json!({"platform": "Compose", "motion": "widget", "type": "TooltipBox", "arguments": {"state": "state"}}),
        undef(),
    );
    let scales = keep(&all, |row36| row36["tracks"][0]["property"] == "transform");
    same!(
        each_of(&scales, |row37| row37["trigger"]["phase"].clone()),
        ["enter", "exit"]
    );
    same!(
        each_of(&scales, |row38| each_of(
            &row38["tracks"][0]["keyframes"],
            |row39| or(&row39["value"]["operations"][0]["scale"]["x"], &NULL).clone()
        )),
        [[0.8, null], [null, 0.8]]
    );
    assert!(
        list(&all)
            .iter()
            .any(|row40| row40["tracks"][0]["property"] == "opacity")
    );
}

#[test]
fn a_shared_element_is_shared_unless_a_config_of_the_application() {
    fn fact(state: impl Js, more: impl Js) -> V {
        let more = json!(more);
        with(
            json!({"platform": "Compose", "motion": "shared", "type": "sharedBounds", "matched": "other", "arguments": {"sharedContentState": state}}),
            more.clone(),
        )
    }
    fn remembered(config: impl Js) -> V {
        let config = json!(config);
        call(
            "rememberSharedContentState",
            with(
                json!({"key": "a"}),
                if truthy(&config) {
                    json!({"config": config})
                } else {
                    json!({})
                },
            ),
        )
    }
    fn moves(state: impl Js, more: impl Js) -> bool {
        list(&animations(fact(&state, &more), undef()))
            .iter()
            .any(|row41| truthy(&row41["geometry"]))
    }
    assert!(moves(remembered(undef()), undef()));
    assert!(moves(
        remembered(call(
            "SharedContentConfig",
            json!({"deferredTransitionBehavior": "DeferredTransitionBehavior.Static"})
        )),
        undef()
    ));
    assert!(moves(
        remembered("SharedTransitionDefaults.SharedContentConfig"),
        undef()
    ));
    same!(
        animations(
            fact(remembered(undef()), json!({"enabled": false})),
            undef()
        ),
        []
    );
    let own = remembered(call("MySharedContentConfig", undef()));
    assert!(moves(&own, json!({"enabled": true})));
    let made42 = convert_motion(
        json!([with(json!({"from": from()}), fact(&own, undef()))]),
        json!({"target": "card"}),
    );
    says(
        &made42["unresolved"][0]["reason"],
        &["the adapter gives it as `enabled`"],
    );
}

#[test]
fn shared_elements_and_moved_items_change_their_box() {
    fn all(platform: impl Js, type_: impl Js, given: impl Js, more: impl Js) -> V {
        let more = json!(more);
        animations(
            with(
                json!({"platform": platform, "motion": "shared", "type": type_, "arguments": given, "matched": "other"}),
                more.clone(),
            ),
            undef(),
        )
    }
    fn shared(given: V) -> V {
        find(
            &all(
                &given[0],
                &given[1],
                &given[2],
                given.get(3).unwrap_or(&undef()),
            ),
            |row43| truthy(&row43["geometry"]),
        )
    }
    let hero = shared(json!(["Flutter", "Hero", {"tag": "a"}]));
    // An application with Material heroes bends their way; a linear one says so.
    same!(hero["geometry"], {"changes": "both", "matched": "other", "path": {"curve": {"kind": "circleArc"}, "points": "facingCorners"}, "keepsPlace": true});
    same!(shared(json!(["Flutter", "Hero", {"createRectTween": "RectTween"}]))["geometry"], {"changes": "both", "matched": "other", "keepsPlace": true});
    same!(
        json!([
            hero["timing"]["durationMs"],
            hero["timing"]["easing"]["points"]
        ]),
        [300, [0.4, 0, 0.2, 1]]
    );
    same!(shared(json!(["iOS", "matchedGeometryEffect", {"id": 1, "properties": ".position"}, {"spec": "smooth"}]))["geometry"], {"changes": "position", "matched": "other"});
    same!(shared(json!(["iOS", "matchedGeometryEffect", {"id": 1}, {"spec": "smooth"}]))["geometry"], {"changes": "both", "matched": "other", "keepsPlace": true});
    same!(
        shared(json!(["Compose", "sharedElement", {"boundsTransform": call("tween", undef())}]))["timing"]
            ["durationMs"],
        300
    );
    same!(
        shared(json!(["Compose", "sharedElement", {}]))["timing"]["easing"]["stiffness"],
        400
    );
    fn bounds(given: impl Js) -> V {
        shared(json!(["Compose", "sharedBounds", given]))["geometry"].clone()
    }
    let wide = json!({"changes": "both", "matched": "other", "scaled": {"fit": "width", "x": 0.5, "y": 0.5}, "keepsPlace": true, "clipsFading": true});
    same!(bounds(json!({})), wide);
    same!(
        bounds(json!({"resizeMode": "SharedTransitionDefaults.ResizeMode"})),
        wide
    );
    let covering = call(
        "ResizeMode.scaleToBounds",
        json!({"contentScale": "ContentScale.Crop", "alignment": "Alignment.TopStart"}),
    );
    same!(
        bounds(json!({"resizeMode": covering})),
        with(
            wide.clone(),
            json!({"scaled": {"fit": "cover", "x": 0, "y": 0}, "clip": true})
        )
    );
    // While it moves it is painted over the screen, and there it can be cut by a shape.
    fn above(given: impl Js) -> V {
        find(&all("Compose", "sharedElement", &given, undef()), |row44| {
            row44["tracks"][0]["property"] == "topLayer"
        })
    }
    same!(
        each_of(
            &above(json!({"zIndexInOverlay": 2}))["tracks"],
            |row45| json!([row45["property"], row45["keyframes"][0]["value"]["value"]])
        ),
        [["topLayer", "painted"], ["zIndex", 2]]
    );
    assert!(!known(&above(json!({}))["timing"]["fill"]));
    assert!(!known(&above(
        json!({"renderInOverlayDuringTransition": false})
    )));
    fn cut(clip_shape: impl Js, more: impl Js) -> V {
        let more = json!(more);
        shared(json!(["Compose", "sharedElement", with(json!({"clipInOverlayDuringTransition": call("OverlayClip", json!({"clipShape": clip_shape}))}), more.clone())]))["geometry"].clone()
    }
    same!(
        cut("CircleShape", undef())["clipRadii"],
        vec![percent(50); 4]
    );
    assert!(!known(
        &cut(
            "CircleShape",
            json!({"renderInOverlayDuringTransition": false})
        )["clip"]
    ));
    same!(
        json!([
            cut("RectangleShape", undef())["clip"],
            cut("RectangleShape", undef())["clipRadii"]
        ]),
        [true, undef()]
    );
    let corners = object(
        &list(&json!(["topStart", "topEnd", "bottomEnd", "bottomStart"]))
            .iter()
            .enumerate()
            .map(|(value, name)| {
                let value = value as f64;
                json!([name, {"value": value, "unit": "dp"}])
            })
            .collect::<V>(),
    );
    same!(
        each_of(
            &cut(
                json!({"shape": "RoundedCornerShape", "corners": corners}),
                undef()
            )["clipRadii"],
            |row46| row46["value"].clone()
        ),
        [0, 1, 2, 3]
    );
    // An element in another one takes its cut, unless it has one itself.
    fn nested(given: impl Js) -> V {
        find(&animations(json!({"platform": "Compose", "motion": "shared", "type": "sharedElement", "matched": "other", "cutBy": "frame", "arguments": given}), undef()), |row47| truthy(&row47["geometry"]))["geometry"].clone()
    }
    same!(
        json!([
            nested(json!({}))["clipWithin"],
            cut("CircleShape", undef())["clipWithin"]
        ]),
        ["frame", undef()]
    );
    assert!(!known(
        &nested(
            json!({"clipInOverlayDuringTransition": call("OverlayClip", json!({"clipShape": "CircleShape"}))})
        )["clipWithin"]
    ));
    assert!(!known(
        &nested(json!({"renderInOverlayDuringTransition": false}))["clipWithin"]
    ));
    let made48 = animations(
        json!({"platform": "Compose", "motion": "widget", "type": "renderInSharedTransitionScopeOverlay", "arguments": {"zIndexInOverlay": 1}}),
        undef(),
    );
    same!(
        json!([
            size(&made48[0]["tracks"]),
            made48[0]["timing"]["easing"]["stiffness"]
        ]),
        [2, 400]
    );
    // Within the shared elements a node can have its final place or size from the start.
    fn kept(type_: impl Js, given: impl Js, more: impl Js) -> V {
        let more = json!(more);
        animations(with(json!({"platform": "Compose", "motion": "widget", "type": type_, "arguments": given}), more.clone()), undef())[0].clone()
    }
    let made49 = each_of(
        &json!(["skipToLookaheadSize", "skipToLookaheadPosition"]),
        |type_| kept(type_, json!({}), json!({"spec": call("tween", undef())})),
    );
    same!(json!([made49[0]["geometry"], made49[0]["timing"]["durationMs"], made49[0]["timing"]["fill"]]), [{"changes": "size", "holds": true}, 300, undef()]);
    same!(json!([made49[1]["geometry"], kept("skipToLookaheadPosition", json!({}), undef())["timing"]["easing"]["stiffness"]]), [{"changes": "position", "holds": true}, 400]);
    let off = json!({"platform": "Compose", "motion": "widget", "type": "skipToLookaheadSize", "arguments": {"enabled": false}});
    let off = motion(off, undef());
    says(&off["unresolved"][0]["reason"], &["final place or size"]);
    fn bounded(given: impl Js, more: impl Js) -> V {
        kept("animateBounds", &given, &more)["geometry"].clone()
    }
    same!(bounded(json!({}), json!({"carrier": "list"})), {"changes": "both", "movesWith": "list"});
    same!(bounded(json!({"animateMotionFrameOfReference": true}), json!({"carrier": "list"})), {"changes": "both"});
    let item = animations(
        json!({"platform": "Compose", "motion": "widget", "type": "animateItem", "arguments": {}}),
        undef(),
    );
    same!(
        each_of(&item, |row50| or(
            &row50["geometry"]["changes"],
            &row50["trigger"]["phase"]
        )
        .clone()),
        ["enter", "exit", "position"]
    );
    let made51 = animations(
        json!({"platform": "Flutter", "motion": "change", "box": "size", "spec": call("ExpansionTile", undef()), "backwards": false}),
        undef(),
    );
    same!(json!([made51[0]["geometry"], made51[0]["timing"]["durationMs"]]), [{"changes": "size"}, 200]);
}

#[test]
fn the_mark_under_a_tab_stretches_on_its_way_unless_it_is_as_wide_as() {
    fn mark(type_: impl Js, given: impl Js) -> V {
        animations(
            json!({"platform": "Flutter", "motion": "widget", "type": type_, "arguments": given}),
            undef(),
        )[0]
        .clone()
    }
    let stretched = json!({"changes": "both", "path": {"curve": {"kind": "stretch"}}});
    let one = mark("TabBar", json!({}));
    same!(json!([one["trigger"], one["geometry"], one["timing"]["durationMs"], one["timing"]["easing"]]), [{"kind": "change"}, stretched, 300, {"kind": "cubicBezier", "points": [0.25, 0.1, 0.25, 1]}]);
    same!(mark("TabBar.secondary", json!({}))["geometry"], {"changes": "both"});
    same!(mark("TabBar", json!({"indicatorSize": "TabBarIndicatorSize.tab"}))["geometry"], {"changes": "both"});
    same!(
        mark(
            "TabBar.secondary",
            json!({"indicatorAnimation": "TabIndicatorAnimation.elastic", "animationDuration": 500})
        )["geometry"],
        stretched
    );
    same!(mark("TabBar", json!({"indicatorAnimation": "TabIndicatorAnimation.linear"}))["geometry"], {"changes": "both"});
}

#[test]
fn a_veil_is_a_node_that_covers_the_content_or_its_parent() {
    fn veil(type_: impl Js, given: impl Js) -> V {
        motion(
            json!({"platform": "Compose", "motion": "transition", "transition": call(&type_, &given)}),
            undef(),
        )
    }
    let made52 = veil("unveilIn", json!({}));
    same!(
        json!([
            made52["animations"][0]["target"],
            each_of(&made52["parts"], |row53| json!([
                row53["id"],
                row53["place"]
            ]))
        ]),
        ["card/veil-inside", [["card/veil-inside", "inside"]]]
    );
    same!(
        each_of(&made52["parts"][0]["style"], |row54| row54["property"]
            .clone()),
        ["position", "top", "right", "bottom", "left"]
    );
    let both = veil(
        "plus",
        json!({"transitions": [call("veilOut", json!({"targetColor": "#ff0000", "matchParentSize": true})), call("fadeOut", undef())]}),
    );
    same!(
        json!([
            each_of(&both["animations"], |row55| row55["target"].clone()),
            both["parts"][0]["place"]
        ]),
        [["card/veil-after", "card"], "after"]
    );
    same!(
        values(&both["animations"][0]["tracks"][0]),
        [[0, "#ff000000"], [1, "#ff0000"]]
    );
    same!(
        motion(
            json!({"platform": "Compose", "motion": "transition", "transition": call("fadeIn", undef())}),
            undef()
        )["parts"],
        []
    );
}

#[test]
fn a_press_grows_a_circle_of_ink_under_the_content_of_a_control() {
    fn press(type_: impl Js, given: impl Js, more: impl Js) -> V {
        let given = json!(given);
        let more = json!(more);
        with(
            json!({"platform": "Flutter", "motion": "widget", "type": type_, "arguments": with(json!({"color": "#0000ff"}), given.clone())}),
            more.clone(),
        )
    }
    let made56 = motion(
        press(
            "InkRipple",
            json!({"containedInkWell": true, "borderRadius": 8}),
            json!({"press": {"at": [0, 0]}}),
        ),
        undef(),
    );
    same!(
        each_of(&made56["animations"], |row57| json!([
            row57["trigger"]["kind"],
            row57["target"],
            row57["timing"]["durationMs"]
        ])),
        [
            ["gesture", "card/splash", 225],
            ["gesture", "card/splash", 375]
        ]
    );
    let style = object(&each_of(&made56["parts"][0]["style"], |row58| {
        json!([row58["property"], row58["value"]["value"]])
    }));
    same!(
        json!([
            size(&made56["parts"]),
            made56["parts"][0]["place"],
            style["borderRadius"],
            style["opacity"],
            style["background"]
        ]),
        [1, "under", 8, 0, "#0000ff"]
    );
    same!(
        animations(press("NoSplash", json!({}), undef()), undef()),
        []
    );
    says(
        &reason(press("InkRipple", json!({"radius": 20}), undef()), undef()),
        &["known only in playback"],
    );
    says(
        &reason(
            press("InkRipple", json!({}), json!({"press": {"at": [0, 0]}})),
            undef(),
        ),
        &["follows from the size of the control"],
    );
    says(
        &reason(
            json!({"platform": "Flutter", "motion": "widget", "type": "Checkbox", "arguments": {"reactionColor": "#0000ff"}}),
            undef(),
        ),
        &["which one runs"],
    );
}

#[test]
fn sparkling_ink_is_a_soft_circle_and_its_glitter_which_fade_at() {
    fn press(given: impl Js, more: impl Js) -> V {
        let given = json!(given);
        let more = preset(more, json!({"press": {"at": [-18, -6]}}));
        with(
            json!({"platform": "Flutter", "motion": "widget", "type": "InkSparkle", "arguments": with(json!({"color": "#3366cc99"}), given.clone())}),
            more.clone(),
        )
    }
    let made59 = motion(press(json!({"borderRadius": 8}), undef()), undef());
    same!(
        each_of(&made59["parts"], |row60| json!([
            row60["id"],
            row60["place"]
        ])),
        [["card/splash", "under"], ["card/splash-glitter", "under"]]
    );
    same!(
        each_of(&made59["animations"], |row61| row61["timing"]["durationMs"]
            .clone()),
        [617, 617]
    );
    fn offsets(given62: impl Js) -> V {
        let given62 = json!(given62);

        each_of(&given62["keyframes"], |row63| {
            json!((num(&row63["offset"]) * 1000.).round() / 1000.)
        })
    }
    same!(
        each_of(&made59["animations"], |row64| offsets(&row64["tracks"][1])),
        [[0, 0.13, 0.4, 1], [0, 0.144, 0.444, 1]]
    );
    let paints = each_of(&made59["animations"], |row65| {
        each_of(&row65["tracks"][0]["keyframes"], |row66| {
            row66["value"]["layers"][0]["paint"].clone()
        })
    });
    let made67 = paints[1].clone();
    same!(
        each_of(&json!([made67[0], made67[1], made67[2]]), |row68| {
            row68["center"]["x"]["offset"]["value"].clone()
        }),
        [-18, 0, 0]
    );
    // The circle ends at 2.3 times half the diagonal, whatever the size of the control.
    close(
        each_of(&json!([made67[0], made67[1], made67[2]]), |row69| {
            row69["radius"].clone()
        }),
        each_of(&json!([0, 0.5, 1]), |grown| {
            percent((230. * std::f64::consts::FRAC_1_SQRT_2) * num(grown))
        }),
        undef(),
    );
    same!(
        each_of(&json!([made67[0], made67[1], made67[2]]), |row70| {
            row70["glitter"]["phase"].clone()
        }),
        [1337, 1337.5, 1338]
    );
    same!(
        json!([
            paints[0][0]["color"],
            paints[0][0]["glitter"],
            made67[0]["color"]
        ]),
        ["#3366cc99", undef(), undef()]
    );
    // The two parts of the curve run along the whole curve, whose slope has no step between them.
    let made72 = each_of(
        &made59["animations"][0]["tracks"][0]["keyframes"],
        |row71| row71["easing"]["points"].clone(),
    );
    fn slope(given73: impl Js, width: impl Js, height: impl Js) -> f64 {
        let given73 = json!(given73);

        let width = json!(width);
        let height = json!(height);
        (num(&given73[1]) * num(&height)) / (num(&given73[0]) * num(&width))
    }
    let made75 = each_of(
        &slice(&made59["animations"][0]["tracks"][0]["keyframes"], 1, None),
        |row74| row74["offset"].clone(),
    );
    close(
        slope(
            json!([1. - num(&made72[0][2]), 1. - num(&made72[0][3])]),
            &made75[0],
            0.5,
        ),
        slope(&made72[1], num(&made75[1]) - num(&made75[0]), 0.5),
        undef(),
    );
    let fixed = motion(
        press(json!({"radius": 20, "turbulenceSeed": 5}), undef()),
        undef(),
    )["animations"][1]["tracks"][0]["keyframes"][2]["value"]["layers"][0]["paint"]
        .clone();
    close(
        json!([
            fixed["radius"],
            fixed["glitter"]["thickness"],
            fixed["glitter"]["phase"]
        ]),
        json!([px(46), px(2.3), 6]),
        undef(),
    );
    says(
        &reason(press(json!({}), json!({})), undef()),
        &["known only in playback"],
    );
    says(
        &reason(press(json!({"containedInkWell": false}), undef()), undef()),
        &["does not cut off"],
    );
    same!(
        size(
            &motion(
                press(
                    json!({"customBorder": call("StadiumBorder", undef())}),
                    undef()
                ),
                undef()
            )["animations"]
        ),
        0
    );
}

#[test]
fn the_items_of_a_menu_have_their_turns_one_after_the_other() {
    fn turn(index: impl Js, count: impl Js) -> V {
        let made76 = animations(
            json!({"platform": "Flutter", "motion": "widget", "type": "SubmenuButton.item", "arguments": {"index": index, "count": count}}),
            undef(),
        );
        each_of(
            &json!([
                made76[0]["timing"]["easing"]["start"],
                made76[0]["timing"]["easing"]["end"],
                made76[1]["timing"]["easing"]["easing"]["start"]
            ]),
            |share| json!((num(share) * 1000.).round() / 1000.),
        )
    }
    same!(
        json!([turn(0, 1), turn(1, 3), turn(2, 3)]),
        [[0, 0.5, 0], [0.25, 0.75, 0.167], [0.5, 1, 0.333]]
    );
    says(
        &reason(
            json!({"platform": "Flutter", "motion": "widget", "type": "MenuAnchor.item", "arguments": {"index": 1}}),
            undef(),
        ),
        &["not known: count"],
    );
}

#[test]
fn a_box_takes_the_way_its_spec_or_its_change_names() {
    fn path(platform: impl Js, more: impl Js) -> V {
        let more = json!(more);
        animations(
            with(
                json!({"platform": platform, "motion": "change", "box": "both"}),
                more.clone(),
            ),
            undef(),
        )[0]["geometry"]["path"]
            .clone()
    }
    fn arc(given: impl Js) -> V {
        call("ArcAnimationSpec", &given)
    }
    same!(path("Compose", json!({"spec": arc(json!({"mode": "ArcMode.ArcAbove"}))})), {"curve": {"kind": "quarterEllipse", "bend": "above"}});
    same!(path("Compose", json!({"spec": arc(json!({}))})), {"curve": {"kind": "quarterEllipse", "bend": "below"}});
    assert!(!known(&path(
        "Compose",
        json!({"spec": arc(json!({"mode": "ArcMode.ArcLinear"}))})
    )));
    let made77 = animations(
        json!({"platform": "Compose", "motion": "change", "box": "size", "spec": arc(json!({"durationMillis": 500, "delayMillis": 20, "easing": "LinearEasing"}))}),
        undef(),
    );
    same!(json!([made77[0]["geometry"], made77[0]["timing"]["durationMs"], made77[0]["timing"]["delayMs"]]), [{"changes": "size"}, 500, 20]);
    says(
        &reason(
            json!({"platform": "Compose", "motion": "change", "inputs": ["Modifier.alpha"], "spec": arc(json!({}))}),
            undef(),
        ),
        &["moves along an arc"],
    );
    fn flutter(type_: impl Js) -> V {
        path(
            "Flutter",
            json!({"path": call(&type_, undef()), "spec": call("ImplicitlyAnimatedWidget", json!({"duration": 100}))}),
        )
    }
    same!(flutter("MaterialRectCenterArcTween"), {"curve": {"kind": "circleArc"}, "points": "center"});
    fn android(way: impl Js) -> V {
        json!({"platform": "Android", "motion": "change", "box": "both", "path": way, "spec": call("animation", json!({"duration": 300}))})
    }
    same!(path("Android", android(call("arcMotion", json!({"minimumHorizontalAngle": 15})))), {"curve": {"kind": "limitedArc", "minAcross": 15, "minDown": 0, "max": 70}});
    close(
        path(
            "Android",
            android(call(
                "patternPathMotion",
                json!({"patternPathData": "M10 10 L10 30 Q20 30 30 10"}),
            )),
        ),
        json!({"curve": {"kind": "pattern", "segments": [[0, 1. / 3., 0, 2. / 3., 0, 1], [1. / 3., 1, 2. / 3., 2. / 3., 1, 0]]}}),
        undef(),
    );
    for row78 in list(&json!([
        ["M0 0 L10 0 L0 0", "end where it starts"],
        ["M0 0 A5 5 0 0 1 10 0", "no form in the model"],
        ["L", ""]
    ])) {
        let way = call("patternPathMotion", json!({"patternPathData": row78[0]}));
        let reason = reason(android(way), undef());
        assert!(!word(&reason).is_empty(), "{}", row78[0]);
        says(&reason, &[word(&row78[1])]);
    }
    says(
        &reason(android("pathMotion"), undef()),
        &["builds the transition itself"],
    );
}

/// The number that a keyframe of `track` has at `time`, on the straight way between two.
fn number_at(given79: impl Js, time: impl Js) -> V {
    let given79 = json!(given79);

    let time = json!(time);
    fn read(given80: impl Js) -> V {
        let given80 = json!(given80);

        or(
            &given80["value"]["operations"][0]["scale"]["x"],
            &given80["value"]["value"],
        )
        .clone()
    }
    let share = (num(&time) / num(&given79["timing"]["durationMs"])).min(1.);
    let next = list(&given79["tracks"][0]["keyframes"])
        .iter()
        .position(|frame| num(&frame["offset"]) >= share)
        .expect("a keyframe after the time")
        .max(1);
    let made81 = json!([
        given79["tracks"][0]["keyframes"][next - 1],
        given79["tracks"][0]["keyframes"][next]
    ]);
    json!(
        num(&read(&made81[0]))
            + (((num(&read(&made81[1])) - num(&read(&made81[0])))
                * (share - num(&made81[0]["offset"])))
                / (num(&made81[1]["offset"]) - num(&made81[0]["offset"])))
    )
}
#[test]
fn a_bar_over_a_pulled_list_has_the_sizes_of_flutters_own() {
    let made82 = read("fixtures/native-motion/samples.json")["flutter"]["pulledBars"].clone();
    let spring = "BouncingScrollPhysics.rubberBandSpring";
    let parts = |type_: V, role: V, given: V, pull: V, more: V| {
        animations(
            with(
                json!({"platform": "Flutter", "motion": "widget", "type": type_, "role": role, "arguments": given, "spec": call("BouncingScrollSimulation", json!({"position": -num(&pull), "velocity": 0, "leadingExtent": 0, "trailingExtent": 1000, "spring": spring}))}),
                more.clone(),
            ),
            undef(),
        )
    };
    // Flutter ends the movement at once when it is less than a device pixel from its end.
    fn moving(samples: impl Js) -> V {
        let samples = json!(samples);
        keep(&slice(&samples, 1, None), |row83| {
            num(&row83[0]) > num(&samples[0][0])
        })
    }
    fn same(animation: impl Js, samples: impl Js, column: impl Js, within: impl Js) -> V {
        let animation = json!(animation);
        let column = json!(column);
        let within = json!(within);
        json!(
            for (index, sample) in list(&moving(&samples)).iter().enumerate() {
                let index = index as f64;
                let actual = number_at(&animation, index * 20.);
                assert!(
                    (num(&actual) - num(&sample[num(&column) as usize])).abs() < num(&within),
                    "{} at {}: {}, not {}",
                    say(&animation["tracks"][0]["property"]),
                    index * 20.,
                    say(&actual),
                    say(&sample[num(&column) as usize])
                );
            }
        )
    }
    let stretch_modes = json!([
        "StretchMode.zoomBackground",
        "StretchMode.blurBackground",
        "StretchMode.fadeTitle"
    ]);
    for row84 in list(&made82["space"]) {
        let extent = row84["samples"][0][0].clone();
        let made85 = parts(
            json!("SliverAppBar"),
            json!("bar"),
            json!({"stretch": true}),
            row84["pull"].clone(),
            json!({"extent": extent}),
        );
        same(&made85[0], &row84["samples"], 0, 0.11);
        let made86 = parts(
            json!("FlexibleSpaceBar"),
            json!("background"),
            json!({"stretchModes": stretch_modes}),
            row84["pull"].clone(),
            json!({"extent": extent}),
        );
        same(&made86[0], &row84["samples"], 1, 0.11);
        same(&made86[1], &row84["samples"], 2, 0.05);
        assert!(word(&made86[1]["target"]).ends_with("blur"));
        let made87 = parts(
            json!("FlexibleSpaceBar"),
            json!("title"),
            json!({"stretchModes": stretch_modes}),
            row84["pull"].clone(),
            json!({}),
        );
        same(&made87[0], &row84["samples"], 3, 0.0025);
        same!(
            size(&parts(
                json!("FlexibleSpaceBar"),
                json!("background"),
                json!({}),
                row84["pull"].clone(),
                json!({"extent": extent})
            )),
            1
        );
        same!(
            size(&parts(
                json!("FlexibleSpaceBar"),
                json!("title"),
                json!({}),
                row84["pull"].clone(),
                json!({})
            )),
            0
        );
    }
    for row88 in list(&made82["title"]) {
        let made89 = row88["samples"].clone();
        let sizes =
            json!({"container": {"width": made89[0][3]}, "content": {"width": made89[0][2]}});
        same(
            &parts(
                json!("CupertinoSliverNavigationBar"),
                json!("bar"),
                json!({"stretch": true}),
                row88["pull"].clone(),
                json!({"extent": made89[0][0]}),
            )[0],
            &row88["samples"],
            0,
            0.11,
        );
        let made90 = parts(
            json!("CupertinoSliverNavigationBar"),
            json!("title"),
            json!({"stretch": true}),
            row88["pull"].clone(),
            json!({"extent": made89[0][4], "sizes": sizes}),
        );
        if num(&made89[0][2]) < num(&made89[0][3]) {
            same(&made90[0], &row88["samples"], 1, 0.0005);
        } else {
            same!(
                cat(&[
                    json!([made90[0]]),
                    keep(
                        &each_of(&row88["samples"], |row91| row91[1].clone()),
                        |scale| !equal(scale, &json!(1))
                    )
                ]),
                [undef()]
            );
        }
        same!(
            size(&parts(
                json!("CupertinoSliverNavigationBar"),
                json!("bar"),
                json!({}),
                row88["pull"].clone(),
                json!({"extent": made89[0][0]})
            )),
            0
        );
    }
}

#[test]
fn a_stretch_of_flutter_follows_the_strength_that_the_application() {
    let made92 = animations(
        json!({"platform": "Flutter", "motion": "animate", "input": "widgets.StretchEffect.stretchStrength", "axis": "Axis.vertical", "values": {"from": 0, "to": -0.5}, "spec": {"type": "ImplicitlyAnimatedWidget", "arguments": {"duration": 200}}}),
        undef(),
    );
    same!(made92[0]["tracks"][0]["property"], "filter");
    same!(each_of(&made92[0]["tracks"][0]["keyframes"], |row93| row93["value"]["operations"].clone()), [[{"kind": "edgeStretch", "x": 0, "y": 0}], [{"kind": "edgeStretch", "x": 0, "y": -0.5}]]);
}

#[test]
fn a_simulation_is_where_flutters_own_class_is_at_each_tenth_of_a() {
    let made94 = read("fixtures/native-motion/samples.json")["flutter"].clone();
    let spring = call(
        "SpringDescription",
        json!({"mass": 0.5, "stiffness": 100, "ratio": 1.1}),
    );
    fn places(type_: &str, given: V) -> impl Fn(f64) -> f64 {
        let made95 = animations(
            json!({"platform": "Flutter", "motion": "animate", "input": "widgets.Positioned.top", "unit": "dp", "spec": call(type_, &given)}),
            undef(),
        );
        let frames = each_of(&made95[0]["tracks"][0]["keyframes"], |row96| {
            json!([
                num(&row96["offset"]) * num(&made95[0]["timing"]["durationMs"]),
                row96["value"]["value"]
            ])
        });
        move |time| {
            let frames = list(&frames);
            let next = frames.iter().position(|frame| num(&frame[0]) > time);
            let Some(next) = next else {
                return num(&frames[frames.len() - 1][1]);
            };
            let [[t0, from], [t1, to]] =
                [next - 1, next].map(|at| [0, 1].map(|part| num(&frames[at][part])));
            from + (to - from) * (time - t0) / (t1 - t0)
        }
    }
    fn same(at: impl Fn(f64) -> f64, samples: &V) {
        for (tenth, row97) in (0_u32..).zip(list(samples)) {
            let (actual, place) = (at(f64::from(tenth) * 100.), num(&row97[0]));
            assert!((actual - place).abs() < 0.06, "{actual}, not {place}");
        }
    }
    for row98 in list(&made94["bouncing"]) {
        same(
            places(
                "BouncingScrollSimulation",
                json!({"position": row98["position"], "velocity": row98["velocity"], "leadingExtent": 0, "trailingExtent": 1000, "spring": spring}),
            ),
            &row98["samples"],
        );
    }
    for row99 in list(&made94["clamped"]) {
        same(
            places(
                "ClampedSimulation",
                json!({"simulation": call("FrictionSimulation", &row99["friction"]), "xMin": row99["xMin"], "xMax": row99["xMax"], "dxMin": row99["dxMin"], "dxMax": row99["dxMax"]}),
            ),
            &row99["samples"],
        );
    }
    // A steady loss of speed besides the drag (ScrollDecelerationRate.fast): Flutter's content stops
    // at 557.0052 (BouncingScrollPhysics.fast in fixtures/native-motion/flutter-physics.json).
    let tolerance = json!({"velocity": 20, "distance": 1, "frame": 0.016});
    let steady = |constant_deceleration: u32| {
        let given = json!({"position": 100, "velocity": 2000, "leadingExtent": 0, "trailingExtent": 1000, "spring": spring, "constantDeceleration": constant_deceleration, "tolerance": tolerance});
        places("BouncingScrollSimulation", given)(5000.)
    };
    let (fast, plain) = (steady(1400), steady(0));
    assert!((fast - 557.0052).abs() < 0.06, "{fast}, not 557.0052");
    assert!(
        (plain - 557.0052).abs() > 100.,
        "without the steady loss the content goes further"
    );
}

#[test]
fn a_scroll_indicator_fades_and_a_cursor_blinks_as_their_platform() {
    fn mark(platform: impl Js, type_: impl Js, given: impl Js, more: impl Js) -> V {
        let more = json!(more);
        animations(with(json!({"platform": platform, "motion": "widget", "type": type_, "arguments": given}), more.clone()), undef())[0].clone()
    }
    let bar = mark(
        "Flutter",
        "CupertinoScrollbar",
        json!({"thumbColor": "#00000080", "trackColor": "#ff0000"}),
        undef(),
    );
    same!(json!([bar["trigger"], bar["timing"]["delayMs"], bar["timing"]["durationMs"]]), [{"kind": "gesture"}, 1200, 250]);
    same!(bar["tracks"], [{"property": "scrollbarColor", "keyframes": [{"offset": 0, "value": {"kind": "scrollbarColor", "thumb": "#00000080", "track": "#ff0000"}}, {"offset": 1, "value": {"kind": "scrollbarColor", "thumb": "#00000000", "track": "#ff000000"}}]}]);
    let compose = mark(
        "Compose",
        "nonInteractiveScrollbar",
        json!({"thumbColor": "#123456", "fadeDelayMillis": 700}),
        undef(),
    );
    same!(
        json!([
            compose["timing"]["delayMs"],
            compose["timing"]["durationMs"],
            compose["timing"]["fill"]
        ]),
        [700, 250, "both"]
    );
    let android = mark(
        "Android",
        "scrollbars",
        json!({"scrollbarThumbVertical": "#123456"}),
        undef(),
    );
    same!(
        json!([
            android["timing"]["delayMs"],
            android["timing"]["durationMs"],
            android["timing"]["easing"],
            android["timing"]["fill"]
        ]),
        [750, 250, undef(), "both"]
    );
    // The share of the cursor's opacity just after each change that Flutter's own cursor made.
    let made100 = read("fixtures/native-motion/samples.json")["flutter"]["blinking"].clone();
    for row101 in list(&json!([
        [false, made100["jumps"]],
        [true, made100["fades"]]
    ])) {
        let cursor = mark(
            "Flutter",
            "EditableText",
            json!({"cursorColor": "#0088ff", "cursorOpacityAnimates": row101[0]}),
            undef(),
        );
        same!(
            json!([
                cursor["trigger"],
                cursor["timing"]["durationMs"],
                cursor["timing"]["iterations"]
            ]),
            [undef(), 1000, "infinite"]
        );
        let frames = cursor["tracks"][0]["keyframes"].clone();
        for row102 in list(&row101[1]) {
            // The second round of the measurement starts a frame of it late.
            let within = ((num(&row102[0]) + 0.5) % 1000.) / 1000.;
            let made104 = find_last(&frames, |row103| num(&row103["offset"]) <= within);
            assert!(
                ((opacity_of(word(&made104["value"]["value"])) / 255.) - num(&row102[1])).abs()
                    < 0.005,
                "{} ms: {}, not {}",
                say(&row102[0]),
                say(&made104["value"]["value"]),
                say(&row102[1])
            );
        }
    }
    says(
        &reason(
            json!({"platform": "Flutter", "motion": "widget", "type": "TextField", "arguments": {"cursorColor": "#0088ff"}}),
            undef(),
        ),
        &["platform decides"],
    );
    says(
        &reason(
            json!({"platform": "Flutter", "motion": "widget", "type": "Scrollbar", "arguments": {}}),
            undef(),
        ),
        &["not known: thumbColor"],
    );
}

#[test]
fn the_way_back_has_its_own_length_and_reads_its_curve_from_the_end() {
    fn change(spec: impl Js, backwards: impl Js) -> V {
        json!({"platform": "Flutter", "motion": "change", "box": "size", "spec": spec, "backwards": backwards})
    }
    says(
        &reason(change(call("ExpansionTile", undef()), undef()), undef()),
        &["does not say which one runs"],
    );
    fn back(spec: impl Js) -> V {
        animations(change(&spec, true), undef())[0]["timing"].clone()
    }
    // easeIn from its end to its start is the curve turned around: it ends slowly.
    same!(back(call("ExpansionTile", undef()))["easing"], {"kind": "flipped", "easing": {"kind": "cubicBezier", "points": [0.42, 0, 1, 1]}});
    same!(back(call("RawTooltip", undef()))["durationMs"], 75);
    same!(back(call("PopupMenuButton", undef()))["easing"], {"kind": "flipped", "easing": {"kind": "interval", "start": 0, "end": 2. / 3., "easing": {"kind": "linear"}}});
    // A hero returns along the curve it came by, unless it names another one.
    let made105 = animations(
        json!({"platform": "Flutter", "motion": "shared", "type": "Hero", "arguments": {}, "matched": "other", "backwards": true}),
        undef(),
    );
    same!(made105[1]["timing"]["easing"], {"kind": "cubicBezier", "points": [0.4, 0, 0.2, 1]});
    let made106 = animations(
        json!({"platform": "Flutter", "motion": "widget", "type": "AnimatedCrossFade", "arguments": {"duration": 100, "reverseDuration": 50, "firstCurve": "Curves.easeIn"}, "backwards": true}),
        undef(),
    );
    same!(
        json!([
            made106[0]["timing"]["durationMs"],
            made106[0]["timing"]["easing"]["kind"],
            made106[1]["timing"]["easing"]
        ]),
        [50, "flipped", undef()]
    );
}

#[test]
fn flutter_widgets_animate_their_content() {
    fn widget(type_: impl Js, given: impl Js) -> V {
        animations(
            json!({"platform": "Flutter", "motion": "widget", "type": type_, "arguments": given}),
            undef(),
        )
    }
    let image = widget("FadeInImage", json!({}));
    same!(
        each_of(&image, |row107| json!([
            row107["trigger"]["phase"],
            or(&row107["timing"]["delayMs"], &json!(0)).clone(),
            row107["timing"]["durationMs"]
        ])),
        [["enter", 300, 700], ["exit", 0, 300]]
    );
    let made108 = widget(
        "AnimatedSwitcher",
        json!({"duration": 200, "switchOutCurve": "Curves.easeIn"}),
    );
    same!(made108[1]["timing"]["durationMs"], 200);
    same!(made108[1]["timing"]["easing"]["kind"], "flipped");
    let cross = widget("AnimatedCrossFade", json!({"duration": 100}));
    same!(cross[2]["geometry"], {"changes": "size", "anchor": {"x": 0.5, "y": 0}, "clip": true});
    // api.flutter.dev AnimatedCrossFade.alignment: "How the child should be aligned while the size is animating."
    fn anchor_of(type_: impl Js, alignment: impl Js) -> V {
        from_end(
            &widget(&type_, json!({"duration": 100, "alignment": alignment})),
            1,
        )["geometry"]["anchor"]
            .clone()
    }
    for type_ in list(&json!(["AnimatedCrossFade", "AnimatedSize"])) {
        same!(anchor_of(type_, "Alignment.bottomRight"), {"x": 1, "y": 1});
        // An alignment counts from the center: -1 is the left or the top edge.
        same!(anchor_of(type_, json!({"type": "Alignment", "arguments": {"x": 0.5, "y": -1}})), {"x": 0.75, "y": 0});
        same!(anchor_of(type_, json!({"type": "AlignmentDirectional", "arguments": {"start": 1, "y": 0}})), {"x": 1, "y": 0.5});
    }
}

#[test]
fn an_edge_of_android_glows_before_version_12() {
    fn glow(more: impl Js) -> V {
        let more = json!(more);
        with(
            json!({"platform": "Compose", "motion": "widget", "type": "OverscrollConfiguration", "arguments": {"glowColor": "#ff000080", "drawPadding": {"top": 8}}, "impact": {"side": "top", "velocity": 2000}}),
            more.clone(),
        )
    }
    says(
        &reason(glow(undef()), undef()),
        &["does not say which one runs"],
    );
    says(
        &reason(
            glow(json!({"apiLevel": 30, "impact": {"side": "top", "pulled": 0.2}})),
            undef(),
        ),
        &["known only in playback"],
    );
    says(
        &reason(glow(json!({"apiLevel": 30, "impact": undef()})), undef()),
        &["known only in playback"],
    );
    let made109 = motion(glow(json!({"apiLevel": 30})), undef());
    let styled = object(&each_of(&made109["parts"][0]["style"], |row110| {
        json!([row110["property"], row110["value"]["value"]])
    }));
    // EdgeEffect gives the color an opacity of its own and pads the glow away from the edge.
    same!(
        json!([styled["background"], styled["top"], styled["left"]]),
        ["#ff0000", 8, 0]
    );
    assert!((num(&styled["maxHeight"]) - (120. * (1. - (PI / 6.).cos()))).abs() < 1e-9);
    same!(made109["animations"][0]["timing"]["durationMs"], 640.15);
    let made113 = each_of(&made109["animations"][0]["tracks"], |row111| {
        each_of(&row111["keyframes"], |row112| {
            or(
                &row112["value"]["operations"][0]["scale"]["y"],
                &row112["value"]["value"],
            )
            .clone()
        })
    });
    same!(
        json!([
            made113[0],
            each_of(&made113[1], |one| json!((num(one) * 1e9).round() / 1e9))
        ]),
        [[0, 1, 0], [0.09, 0.12, 0]]
    );
    fn view(velocity: impl Js) -> V {
        animations(json!({"platform": "Android", "motion": "widget", "type": "EdgeEffect", "arguments": {}, "apiLevel": 30, "impact": {"side": "bottom", "velocity": velocity}}), undef())[0]["tracks"][1]["keyframes"][1]["value"]["value"].clone()
    }
    same!(each_of(&json!([1000, -9000]), |v| view(v)), [0.09, 0.15]);
}

/// The strengths of the stretch at the edge of Android, by the time in seconds.
fn stretches(impact: impl Js, more: impl Js) -> V {
    let more = json!(more);
    let made114 = animations(
        with(
            json!({"platform": "Compose", "motion": "widget", "type": "overscroll", "arguments": {}, "apiLevel": 34, "impact": impact}),
            more.clone(),
        ),
        undef(),
    );
    let rest = slice(&made114, 1, None);
    same!(size(&rest), 0);
    let made115 = made114[0].clone();
    same!(made115["tracks"][0]["property"], "filter");
    each_of(
        &made115["tracks"][0]["keyframes"],
        |row116| json!({"kind": row116["value"]["operations"][0]["kind"], "x": row116["value"]["operations"][0]["x"], "y": row116["value"]["operations"][0]["y"], "time": (num(&row116["offset"]) * num(&made115["timing"]["durationMs"])) / 1000.}),
    )
}
#[test]
fn an_edge_of_android_stretches_the_content_since_version_12() {
    let length = 2000.0_f64;
    for row117 in list(
        &json!([[{"velocity": 4000}, [0, (4000. * 13.) / length]], [{"velocity": -20000}, [0, (20000. * 13.) / length]], [{"pulled": 0.4, "velocity": 900}, [0.4, 0]]]),
    ) {
        let found = stretches(
            with(json!({"side": "top", "length": length}), row117[0].clone()),
            undef(),
        );
        // The reference is a function of the time, so it stays in the host.
        let reference = json!({"$export": "adapters/native-map/rust.mts#stretchReference"});
        let start = json!([row117[1][0], row117[1][1], length]);
        let mut steps = vec![json!(["$call", ["reference", reference, start]])];
        let times = list(&found).iter().map(|row118| &row118["time"]);
        steps.extend(times.map(|time| json!(["$call", [null, {"$ref": "reference"}, [time]]])));
        let expected = batch(steps);
        for (row118, expected) in list(&found).iter().zip(&expected[1..]) {
            same!(row118["x"], 0);
            let (y, expected) = (num(&row118["y"]), num(&expected["value"]));
            assert!(
                (y - expected).abs() < 3e-4,
                "{} at {}: {y}, not {expected}",
                row117[0],
                row118["time"]
            );
        }
    }
    let one = |side: V| {
        stretches(
            json!({"side": side, "length": length, "velocity": 4000}),
            undef(),
        )[2]
        .clone()
    };
    assert!(
        num(&one(json!("bottom"))["y"]) < 0.
            && num(&one(json!("left"))["x"]) > 0.
            && num(&one(json!("right"))["x"]) < 0.
            && equal(&one(json!("right"))["y"], &json!(0))
    );
    same!(
        stretches(
            json!({"side": "bottom", "length": length, "velocity": 4000}),
            json!({"platform": "Android", "type": "EdgeEffect"})
        ),
        stretches(
            json!({"side": "bottom", "length": length, "velocity": 4000}),
            undef()
        )
    );
    says(
        &reason(
            json!({"platform": "Compose", "motion": "widget", "type": "overscroll", "arguments": {}, "apiLevel": 34, "impact": {"side": "top", "velocity": 1}}),
            undef(),
        ),
        &["length of the scroller"],
    );
}

#[test]
fn compose_draws_the_overscroll_effect_that_the_scroller_has() {
    fn drawn(overscroll_effect: impl Js) -> V {
        let made119 = convert_motion(
            json!([{"from": from(), "platform": "Compose", "motion": "widget", "type": "overscroll", "arguments": {"overscrollEffect": overscroll_effect}, "apiLevel": 34, "impact": {"side": "top", "velocity": 4000, "length": 2000}}]),
            json!({"target": "list"}),
        );
        or(
            &made119["unresolved"][0]["reason"],
            &json!(size(&made119["animations"])),
        )
        .clone()
    }
    let chosen = json!({"type": "rememberOverscrollEffect"});
    same!(
        each_of(
            &json!([undef(), chosen, {"type": "ScrollableDefaults.overscrollEffect"}, {"type": "OverscrollFactory.createOverscrollEffect"}]),
            |v| drawn(v)
        ),
        [1, 1, 1, 1]
    );
    same!(
        drawn(json!({"type": "withoutEventHandling", "arguments": {"overscrollEffect": chosen}})),
        1
    );
    same!(
        each_of(
            &json!([null, {"type": "withoutVisualEffect", "arguments": {"overscrollEffect": chosen}}]),
            |v| drawn(v)
        ),
        [0, 0]
    );
    says(
        &drawn(json!({"type": "MyEffect"})),
        &["builds the transition itself"],
    );
}

#[test]
fn a_glow_of_flutter_comes_at_the_ends_that_its_indicator_shows() {
    fn sides(given: impl Js) -> V {
        let given = json!(given);
        each_of(&json!(["leading", "trailing"]), |side| {
            let made = convert_motion(
                json!([{"from": from(), "platform": "Flutter", "motion": "widget", "type": "GlowingOverscrollIndicator", "arguments": with(json!({"color": "#ff0000"}), given.clone()), "impact": {"side": side, "velocity": 2000}}]),
                json!({"target": "list"}),
            );
            or(
                &json!(joined_by(
                    &each_of(&made["parts"], |row120| json!(
                        word(&row120["id"]).replacen("list/", "", 1)
                    )),
                    ","
                )),
                &json!(""),
            )
            .clone()
        })
    }
    same!(
        sides(json!({"axisDirection": "AxisDirection.down"})),
        ["glow-top", "glow-bottom"]
    );
    same!(
        sides(json!({"axisDirection": "AxisDirection.left"})),
        ["glow-right", "glow-left"]
    );
    same!(
        sides(json!({"axisDirection": "AxisDirection.down", "showLeading": false})),
        ["", "glow-bottom"]
    );
    same!(
        sides(json!({"axisDirection": "AxisDirection.down", "showTrailing": false})),
        ["glow-top", ""]
    );
}

#[test]
fn flutter_builders_convert_where_they_return_a_transition_of_the() {
    fn switcher(transition_builder: impl Js) -> V {
        json!([{"from": from(), "platform": "Flutter", "motion": "widget", "type": "AnimatedSwitcher", "arguments": {"duration": 200, "transitionBuilder": transition_builder}}])
    }
    fn reason(built: impl Js) -> V {
        convert_motion(switcher(&built), json!({"target": "card"}))["unresolved"][0]["reason"]
            .clone()
    }
    fn fade(opacity: impl Js, child: impl Js) -> V {
        let child = preset(child, "child");
        json!({"type": "FadeTransition", "arguments": {"opacity": opacity, "child": child}})
    }
    assert!(!known(&reason(fade("animation", undef()))));
    let decided = reason(json!({"type": "MyOwnTransition", "arguments": {}}));
    begins(&decided, "The builder of the application decides");
    says(&decided, &["MyOwnTransition"]);
    let decided = reason(fade(
        "animation",
        json!({"type": "Padding", "arguments": {}}),
    ));
    begins(&decided, "The builder of the application decides");
    says(&decided, &["Padding"]);
    begins(
        &reason(fade(json!({"type": "MyTween", "arguments": {}}), undef())),
        "The builder of the application decides",
    );
    begins(
        &reason(fade(
            json!({"type": "Tween", "arguments": {"begin": 0, "end": 0.5}}),
            undef(),
        )),
        "The built transition does not leave",
    );
    begins(
        &reason(json!({"type": "SlideTransition", "arguments": {"position": "animation"}})),
        "The built transition does not leave",
    );
}

#[test]
fn android_animation_resources_combine_as_sets() {
    fn effect(type_: impl Js, given: impl Js, children: impl Js) -> V {
        json!({"platform": "Android", "motion": "effect", "type": type_, "arguments": given, "children": children})
    }
    let set = effect(
        "set",
        json!({"duration": 300, "interpolator": "@android:anim/linear_interpolator", "startOffset": 50}),
        json!([{"type": "alpha", "arguments": {"fromAlpha": 0, "toAlpha": 1, "startOffset": 10}}, {"type": "translate", "arguments": {"fromYDelta": "50%", "toYDelta": 0}}, {"type": "rotate", "arguments": {"fromDegrees": 0, "toDegrees": 90, "pivotX": "0%", "pivotY": "0%"}}]),
    );
    let made121 = animations(&set, undef());
    same!(
        json!([
            made121[0]["timing"]["delayMs"],
            made121[0]["timing"]["durationMs"],
            made121[0]["timing"]["fill"]
        ]),
        [60, 300, "backwards"]
    );
    same!(values(&made121[0]["tracks"][0]), [[0, 0], [1, 1]]);
    same!(values(&made121[1]["tracks"][0])[0], [0, [{"translate": {"x": px(0), "y": percent(50)}}]]);
    // The corner goes to the origin, turns there, and goes back.
    let back = json!({"translate": {"x": percent(-50), "y": percent(-50)}});
    same!(made121[2]["tracks"][0]["keyframes"][1]["value"]["operations"], [{"translate": {"x": percent(50), "y": percent(50)}}, {"rotate": {"degrees": 90}}, back]);
    same!(
        made121[2]["tracks"][0]["keyframes"][1]["composition"],
        "add"
    );
    let made123 = flat(&each_of(
        &animations(
            effect(
                "translate",
                json!({"fromXDelta": "25%p", "toXDelta": 0, "fromYDelta": "-100%p", "toYDelta": 0, "duration": 100}),
                undef(),
            ),
            undef(),
        ),
        |row122| json!([0, values(&row122["tracks"][0])[0]]),
    ));
    let still = json!({"translate": {"x": percent(0), "y": percent(0)}});
    same!(made123[1], [0, [{"translateInContainer": {"x": 25, "y": -100}}, still]]);
    says(
        &reason(
            effect(
                "scale",
                json!({"fromXScale": "50%p", "toXScale": 1, "fromYScale": 1, "toYScale": 1, "duration": 100}),
                undef(),
            ),
            undef(),
        ),
        &["share of the parent"],
    );
    same!(animations(effect("alpha", json!({"fromAlpha": 0, "toAlpha": 1, "duration": 100}), undef()), undef())[0]["timing"]["easing"], {"kind": "halfCosine"});
}

#[test]
fn what_the_documentation_leaves_open_is_a_reason_not_a_guess() {
    fn spec(platform: impl Js, value: impl Js) -> V {
        let platform = json!(platform);
        reason(
            json!({"platform": platform, "motion": "animate", "input": (if platform == "WinUI" { "Opacity" } else { "opacity" }), "values": {"from": 0, "to": 1}, "spec": value}),
            undef(),
        )
    }
    says(
        &spec(
            "WinUI",
            call(
                "DoubleAnimation",
                json!({"Duration": "0:0:1", "EasingFunction": call("BounceEase", undef())}),
            ),
        ),
        &["in words"],
    );
    says(
        &spec("Compose", call("splineBasedDecay", undef())),
        &["speed at the start"],
    );
    says(
        &spec("WinUI", call("DoubleAnimation", json!({}))),
        &["automatic"],
    );
    says(
        &spec(
            "iOS",
            call(
                "UIView.animateWithDamping",
                json!({"withDuration": 1, "usingSpringWithDamping": 0.5, "initialSpringVelocity": 3}),
            ),
        ),
        &["positive start speed"],
    );
    says(
        &spec("iOS", call("repeatForever", json!({"animation": "bouncy"}))),
        &["one repetition of a spring"],
    );
    says(
        &spec("iOS", call("easeIn", json!({"duration": 1, "wobble": 2}))),
        &["does not read an argument: wobble"],
    );
    says(&spec("iOS", "somethingElse"), &["not known: somethingElse"]);
}

fn widget(platform: impl Js, type_: impl Js, given: impl Js, more: impl Js, options: impl Js) -> V {
    let given = preset(given, json!({}));
    let more = preset(more, json!({}));
    let options = preset(options, json!({}));
    animations(
        with(
            json!({"platform": platform, "motion": "widget", "type": type_, "arguments": given}),
            more.clone(),
        ),
        &options,
    )
}
fn starts(given124: impl Js) -> V {
    let given124 = json!(given124);

    find(&given124["tracks"][0]["keyframes"], |row125| {
        known(&row125["value"])
    })["value"]
        .clone()
}
#[test]
fn compose_content_changes_with_its_published_defaults() {
    let made126 = widget("Compose", "AnimatedContent", undef(), undef(), undef());
    same!(
        each_of(
            &json!([made126[0], made126[1], made126[2]]),
            |row127| json!([
                or(&row127["timing"]["delayMs"], &json!(0)).clone(),
                row127["timing"]["durationMs"]
            ])
        ),
        [[90, 220], [90, 220], [0, 90]]
    );
    same!(starts(&made126[1])["operations"], [{"scale": {"x": 0.92, "y": 0.92}}]);
    same!(json!([made126[3]["geometry"], made126[3]["timing"]["easing"]["stiffness"]]), [{"changes": "size", "anchor": {"x": 0, "y": 0}, "clip": true}, 400]);
    same!(
        size(&widget(
            "Compose",
            "AnimatedContent",
            json!({"sizeAnimationSpec": null}),
            undef(),
            undef()
        )),
        3
    );
    let made128 = widget(
        "Compose",
        "animateFloatingActionButton",
        json!({"alignment": "BottomEnd"}),
        undef(),
        undef(),
    );
    close(
        each_of(&json!([made128[0], made128[1]]), |row129| {
            row129["timing"]["easing"]["stiffness"].clone()
        }),
        json!([3800, 1400]),
        undef(),
    );
    let made130 = widget(
        "Compose",
        "HorizontalSharedAxisNavigationTransitions.backwardTransform",
        undef(),
        undef(),
        undef(),
    );
    same!(
        starts(&made130[0])["operations"][0]["translate"]["x"],
        percent(-20)
    );
}

#[test]
fn flutter_pages_come_and_go_along_the_published_curves() {
    fn x(animation: impl Js) -> V {
        starts(&animation)["operations"][0]["translate"]["x"]["value"].clone()
    }
    let made131 = widget(
        "Flutter",
        "CupertinoPageTransition",
        undef(),
        undef(),
        undef(),
    );
    same!(
        json!([
            x(&made131[0]),
            x(&made131[1]),
            made131[0]["timing"]["durationMs"],
            made131[0]["timing"]["easing"]["kind"]
        ]),
        [100, 100, 500, "bezierPath"]
    );
    same!(
        x(&widget(
            "Flutter",
            "CupertinoPageTransition",
            json!({}),
            json!({}),
            json!({"direction": "rtl"})
        )[0]),
        -100
    );
    assert!(!known(
        &widget(
            "Flutter",
            "CupertinoPageTransition",
            json!({"linearTransition": true}),
            undef(),
            undef()
        )[0]["timing"]["easing"]
    ));
    let covered = widget(
        "Flutter",
        "CupertinoPageTransition.delegatedTransition",
        undef(),
        undef(),
        undef(),
    );
    close(
        each_of(&covered, |v| x(v)),
        json!([-100. / 3., -100. / 3.]),
        undef(),
    );
    let forwards = widget(
        "Flutter",
        "PredictiveBackPageTransitionsBuilder",
        undef(),
        undef(),
        undef(),
    );
    same!(
        each_of(&forwards, |row132| json!([
            row132["trigger"]["phase"],
            row132["timing"]["durationMs"]
        ])),
        [["enter", 450], ["enter", 450], ["exit", 450], ["exit", 450]]
    );
    same!(forwards[2]["timing"]["easing"]["end"], 0.25);
    // The card slides away, and then its place closes from 40% of the second part on.
    let made133 = widget("Flutter", "Dismissible", undef(), undef(), undef());
    same!(
        json!([
            x(&made133[0]),
            made133[0]["timing"]["durationMs"],
            made133[1]["timing"]["delayMs"],
            made133[1]["timing"]["easing"]["start"]
        ]),
        [100, 200, 200, 0.4]
    );
    says(
        &reason(
            json!({"platform": "Flutter", "motion": "widget", "type": "ZoomPageTransitionsBuilder", "arguments": {}}),
            undef(),
        ),
        &["not known: color"],
    );
    let under = find(
        &widget(
            "Flutter",
            "PredictiveBackFullscreenPageTransitionsBuilder",
            json!({"fallbackColor": "#112233"}),
            undef(),
            undef(),
        ),
        |row134| row134["target"] != "card",
    );
    same!(
        json!([
            under["target"],
            values(&under["tracks"][0]),
            under["timing"]["fill"]
        ]),
        [
            "card/veil-before",
            [[0, "#11223300"], [1, "#11223399"]],
            undef()
        ]
    );
}

#[test]
fn android_layouts_and_transitions_have_the_frameworks_defaults() {
    let layout = widget("Android", "animateLayoutChanges", undef(), undef(), undef());
    same!(
        each_of(&layout, |row135| json!([
            or(&row135["timing"]["delayMs"], &json!(0)).clone(),
            row135["timing"]["durationMs"],
            row135["timing"]["easing"]["kind"]
        ])),
        [
            [0, 300, "halfCosine"],
            [0, 300, "halfCosine"],
            [0, 300, "flipped"]
        ]
    );
    same!(
        each_of(
            &widget(
                "Android",
                "fade.fade_in",
                json!({"duration": 120}),
                undef(),
                undef()
            ),
            |row136| json!([row136["trigger"]["phase"], row136["timing"]["durationMs"]])
        ),
        [["enter", 120]]
    );
    same!(widget("Android", "changeBounds.resizeClip", undef(), undef(), undef())[0]["geometry"], {"changes": "both", "keepsPlace": true, "keepsContent": true, "clip": true});
    // Views are laid out once: those around a changing one, and its content, are at their last place.
    for row137 in list(&json!([
        ["both", true],
        ["size", true],
        ["position", undef()]
    ])) {
        let made138 = animations(
            json!({"platform": "Android", "motion": "change", "box": row137[0], "spec": call("animation", json!({"duration": 300}))}),
            undef(),
        );
        same!(
            json!([
                made138[0]["geometry"]["changes"],
                made138[0]["geometry"]["keepsPlace"],
                made138[0]["geometry"]["keepsContent"]
            ]),
            [row137[0], row137[1], row137[1]]
        );
    }
    assert!(!known(
        &widget(
            "Android",
            "exitFadeDuration",
            json!({"duration": 80}),
            undef(),
            undef()
        )[0]["timing"]["easing"]
    ));
}

#[test]
fn a_window_that_slides_away_has_its_edges_extended() {
    fn extend(given: impl Js, size: impl Js) -> V {
        json!({"platform": "Android", "motion": "effect", "type": "extend", "arguments": given, "size": size})
    }
    let made139 = animations(
        extend(
            json!({"fromExtendRight": "10%", "toExtendRight": "10%", "toExtendTop": 5, "fromExtendLeft": -3, "duration": 450}),
            json!({"width": 400, "height": 800}),
        ),
        undef(),
    );
    let sides = each_of(&made139[0]["tracks"][0]["keyframes"], |row140| {
        let lengths = without(&row140["value"]["operations"][0], &["kind"]);
        cat(&[
            json!([row140["value"]["operations"][0]["kind"]]),
            each_of(&json!(["top", "right", "bottom", "left"]), |side| {
                lengths[word(side)]["value"].clone()
            }),
        ])
    });
    // A compiled resource holds 10% as 0.10000002 (motion/prepare/android.rs).
    let tenth = num(&motion_fact(
        "plain",
        json!([{"prepare": "complex"}, {"value": 10, "scale": 0.01}]),
    )) * 400.;
    same!(
        json!([
            made139[0]["tracks"][0]["property"],
            made139[0]["timing"]["durationMs"],
            sides
        ]),
        [
            "filter",
            450,
            [
                ["edgeExtend", 0, tenth, 0, 0],
                ["edgeExtend", 5, tenth, 0, 0]
            ]
        ]
    );
    says(
        &reason(
            extend(json!({"toExtendLeft": "10%", "duration": 450}), undef()),
            undef(),
        ),
        &["size of the window"],
    );
}

#[test]
fn a_list_of_pictures_shows_each_for_its_own_time_once_or_again_and() {
    let pictures = each_of(
        &json!(["#ff0000", "#00ff00", "#0000ff"]),
        |value| json!({"kind": "color", "value": value}),
    );
    let list = |more: V, given: V| {
        with(
            json!({"platform": "Android", "motion": "pictures", "pictures": pictures, "spec": call("animation-list", with(json!({"durations": [50, 100, 50]}), given.clone()))}),
            more.clone(),
        )
    };
    let made142 = animations(list(json!({"asBackground": true}), undef()), undef());
    same!(json!([made142[0]["target"], made142[0]["timing"]]), ["card", {"durationMs": 200, "iterations": "infinite", "fill": "forwards"}]);
    same!(
        each_of(&made142[0]["tracks"][0]["keyframes"], |row143| json!([
            row143["offset"],
            row143["value"]["value"]
        ])),
        [
            [0, "#ff0000"],
            [0.25, "#00ff00"],
            [0.75, "#0000ff"],
            [1, "#0000ff"]
        ]
    );
    let made144 = motion(list(json!({}), json!({"oneshot": true})), undef());
    same!(json!([made144["animations"][0]["target"], made144["animations"][0]["timing"], made144["parts"][0]["place"]]), ["card/pictures", {"durationMs": 200, "fill": "forwards"}, "inside"]);
    says(
        &reason(list(json!({}), json!({"durations": [50]})), undef()),
        &["time of each picture"],
    );
}

#[test]
fn a_slide_crosses_its_container_as_the_compose_host_draws_it() {
    let made145 = read("fixtures/native-motion/samples.json")["compose"].clone();
    same!(size(&made145["slides"]), 16);
    for row146 in list(&made145["slides"]) {
        let across = ["Up", "Down"]
            .iter()
            .any(|way| word(&row146["towards"]).contains(way));
        let made147 = if across {
            json!(["height", "y"])
        } else {
            json!(["width", "x"])
        };
        let box_ = |length: V| json!({(word(&made147[0])): length});
        let moved = |type_: V, arguments_: V, sizes: V| {
            let made148 = animations(
                json!({"platform": "Compose", "motion": "transition", "transition": call(&type_, with(json!({"towards": row146["towards"], "contentAlignment": row146["contentAlignment"]}), arguments_.clone())), "sizes": sizes}),
                undef(),
            );
            let made150 = find(&made148[0]["tracks"][0]["keyframes"], |row149| {
                truthy(&row149["value"])
            })["value"]["operations"]
                .clone();
            let made151 = if truthy(&made150[1]) {
                with(made150[0].clone(), made150[1].clone())
            } else {
                with(
                    json!({"translateInContainer": {"x": 0, "y": 0}}),
                    made150[0].clone(),
                )
            };
            json!(
                (num(&made151["translateInContainer"][word(&made147[1])])
                    * num(&sizes["container"][word(&made147[0])])
                    + (num(&made151["translate"][word(&made147[1])]["value"])
                        * num(&sizes["content"][word(&made147[0])])))
                    / 100.
            )
        };
        // The container of an enter still has the size of the content before it. It takes the new
        // size at once or on the way, and its alignment moves the content too.
        let share = if row146["contentAlignment"] == "Center" {
            json!(0.5)
        } else {
            json!(0)
        };
        let made152 = json!([
            (if truthy(&row146["resizes"]) {
                row146["sizes"][0].clone()
            } else {
                row146["sizes"][1].clone()
            }),
            row146["sizes"][1]
        ]);
        let enters = moved(
            json!("slideIntoContainer"),
            json!({}),
            json!({"content": box_(row146["sizes"][1].clone()), "container": box_(row146["sizes"][1].clone()), "containerBefore": box_(row146["sizes"][0].clone())}),
        );
        check(
            &list(&json!([row146["comes"][0], row146["comes"][5]]))
                .iter()
                .enumerate()
                .map(|(i, place)| {
                    let i = i as f64;
                    json!(
                        num(place)
                            - (((num(&made152[0]) - num(&row146["sizes"][1])) * num(&share))
                                * num(&(if truthy(&json!(i)) {
                                    json!(0.5)
                                } else {
                                    json!(1)
                                })))
                    )
                })
                .collect::<V>(),
            &json!([enters, num(&enters) / 2.]),
            &format!(
                "{} {} {}",
                say(&row146["towards"]),
                say(&row146["contentAlignment"]),
                say(&row146["resizes"])
            ),
        );
        let exits = moved(
            json!("slideOutOfContainer"),
            json!({}),
            json!({"content": box_(row146["sizes"][0].clone()), "container": box_(made152[1].clone())}),
        );
        check(
            &json!(
                ((num(&row146["goes"][9]) - num(&row146["goes"][0]))
                    - (((num(&made152[1]) - num(&made152[0])) * num(&share)) * 0.9))
                    / 0.9
            ),
            &exits,
            &format!(
                "{} {} {}",
                say(&row146["towards"]),
                say(&row146["contentAlignment"]),
                say(&row146["resizes"])
            ),
        );
    }
}

#[test]
fn a_slide_goes_to_the_edge_of_its_container() {
    fn slide(given: impl Js, options: impl Js) -> V {
        widget("Android", "slide", &given, json!({}), &options)
    }
    fn end(given153: impl Js) -> V {
        let given153 = json!(given153);

        find(&given153["tracks"][0]["keyframes"], |row154| {
            truthy(&row154["value"])
        })["value"]["operations"][0]["translateInContainer"]
            .clone()
    }
    let made155 = slide(json!({}), undef());
    same!(
        each_of(&json!([made155[0], made155[1]]), |row156| json!([
            row156["trigger"]["phase"],
            row156["timing"]["durationMs"],
            row156["timing"]["easing"]["kind"]
        ])),
        [
            ["enter", 300, made155[0]["timing"]["easing"]["kind"]],
            ["exit", 300, made155[1]["timing"]["easing"]["kind"]]
        ]
    );
    same!(json!([end(&made155[0]), end(&made155[1])]), [{"x": 0, "y": 100}, {"x": 0, "y": 100}]);
    assert!(!equal(
        &made155[0]["timing"]["easing"],
        &made155[1]["timing"]["easing"]
    ));
    let both = slide(
        json!({"slideEdge": "start", "interpolator": "linear"}),
        undef(),
    );
    same!(
        each_of(&both, |one| json!([end(one)["x"], one["timing"]["easing"]])),
        [[-100, undef()], [-100, undef()]]
    );
    same!(
        end(&slide(json!({"slideEdge": "start"}), json!({"direction": "rtl"}))[0])["x"],
        100
    );
    same!(each_of(&json!(["top", "right"]), |slide_edge| end(&slide(json!({"slideEdge": slide_edge}), undef())[0])), [{"x": 0, "y": -100}, {"x": 100, "y": 0}]);
}

#[test]
fn a_place_in_the_parent_is_a_distance_from_where_layout_puts_the() {
    fn moved(platform: impl Js, input: impl Js, from: impl Js, to: impl Js, place: impl Js) -> V {
        json!({"platform": platform, "motion": "animate", "input": input, "values": {"from": from, "to": to}, "unit": "dp", "spec": call("animator", json!({"duration": 100})), "place": place})
    }
    let made157 = animations(
        moved("Android", "x", 30, 130, json!({"x": 30, "y": 8})),
        undef(),
    );
    same!(values(&made157[0]["tracks"][0]), [[0, [{"translate": {"x": {"value": 0, "unit": "dp"}, "y": px(0)}}]], [1, [{"translate": {"x": {"value": 100, "unit": "dp"}, "y": px(0)}}]]]);
    says(
        &reason(moved("Android", "y", 0, 10, undef()), undef()),
        &["where layout puts the node is not known"],
    );
}

#[test]
fn two_properties_follow_the_coordinates_of_a_path_at_one_speed() {
    fn follow(inputs: impl Js, path_data: impl Js, more: impl Js) -> V {
        let more = json!(more);
        with(
            json!({"platform": "Android", "motion": "animate", "inputs": inputs, "pathData": path_data, "unit": "px", "spec": call("animator", json!({"duration": 300}))}),
            more.clone(),
        )
    }
    fn amounts(given158: impl Js, axis: impl Js) -> V {
        let given158 = json!(given158);

        let axis = json!(axis);
        each_of(&given158["keyframes"], |row159| {
            json!([
                row159["offset"],
                row159["value"]["operations"][0]["translate"][word(&axis)]["value"]
            ])
        })
    }
    // A corner, whose first side is three quarters of the way.
    let made160 = animations(
        follow(
            json!(["translationX", "translationY"]),
            "M0 0L90 0L90 30",
            undef(),
        ),
        undef(),
    );
    close(
        json!([
            amounts(&made160[0]["tracks"][0], "x"),
            amounts(&made160[0]["tracks"][1], "y")
        ]),
        json!([[[0, 0], [0.75, 90], [1, 90]], [[0, 0], [0.75, 0], [1, 30]]]),
        undef(),
    );
    // The points of a quarter circle are on it, and those between them half a pixel off at most.
    let k = 100. * 0.5522847498;
    let made161 = animations(
        follow(
            json!(["x", "y"]),
            format!("M0 100C0 {} {} 0 100 0", 100. - k, 100. - k),
            json!({"place": {"x": 0, "y": 100}}),
        ),
        undef(),
    );
    let made162 = json!([
        amounts(&made161[0]["tracks"][0], "x"),
        amounts(&made161[0]["tracks"][1], "y")
    ]);
    assert!(size(&made162[0]) > 4.);
    fn radius(px_: impl Js, py: impl Js) -> f64 {
        let px_ = json!(px_);
        let py = json!(py);
        (num(&px_) - 100.).hypot(num(&py))
    }
    for (index, row163) in list(&made162[0]).iter().enumerate() {
        let index = index as f64;
        assert!((radius(&row163[1], &made162[1][(index) as usize][1]) - 100.).abs() < 0.05);
        assert!(
            (((-num(&made162[1][(index) as usize][1])).atan2(100. - num(&row163[1])) / (PI / 2.))
                - num(&row163[0]))
            .abs()
                < 0.002,
            "{}",
            say(&row163[0])
        );
        if truthy(&json!(index)) {
            assert!(
                radius(
                    (num(&row163[1]) + num(&made162[0][(index - 1.) as usize][1])) / 2.,
                    (num(&made162[1][(index) as usize][1])
                        + num(&made162[1][(index - 1.) as usize][1]))
                        / 2.
                ) > 99.45
            );
        }
    }
    says(
        &reason(
            follow(json!([undef(), undef()]), "M0 0L1 1", undef()),
            undef(),
        ),
        &["not known"],
    );
    says(
        &reason(follow(json!(["translationX"]), "M0 0", undef()), undef()),
        &["starts at a point"],
    );
}

#[test]
fn a_marquee_runs_its_content_and_a_copy_past_the_box() {
    fn marquee(platform: impl Js, given: impl Js, sizes: impl Js, options: impl Js) -> V {
        let platform = json!(platform);
        widget(
            &platform,
            if platform == "Compose" {
                "basicMarquee"
            } else {
                "marquee"
            },
            &given,
            json!({"sizes": sizes}),
            &options,
        )
    }
    fn shape(given164: impl Js) -> V {
        let given164 = json!(given164);

        json!([
            given164[0]["timing"],
            each_of(&given164[0]["tracks"][0]["keyframes"], |row165| json!([
                row165["offset"],
                row165["value"]["operations"][0]["translate"]["x"]["value"]
            ])),
            given164[0]["tracks"][2]["keyframes"][0]["value"]["value"]
        ])
    }
    fn wide(content: impl Js, container: impl Js) -> V {
        json!({"content": {"width": content}, "container": {"width": container}})
    }
    let sizes = wide(150, 90);
    // 150 and a third of 90 at 30 a second.
    same!(shape(marquee("Compose", json!({}), &sizes, undef())), [{"durationMs": 7200, "iterations": 3}, [[0, 0], [1. / 6., 0], [1, -180]], 180]);
    same!(shape(marquee("Android", json!({}), &sizes, undef())), [{"durationMs": 7200, "iterations": 3}, [[0, 0], [5. / 6., -180], [1, -180]], 180]);
    let made166 = shape(marquee(
        "Compose",
        json!({"animationMode": "MarqueeAnimationMode.WhileFocused", "iterations": "Int.MAX_VALUE", "spacing": call("MarqueeSpacing", json!({"spacing": 50}))}),
        &sizes,
        undef(),
    ));
    same!(
        json!([made166[0]["delayMs"], made166[0]["iterations"], made166[2]]),
        [-1200, "infinite", 200]
    );
    same!(
        shape(marquee(
            "Android",
            json!({"marqueeRepeatLimit": -1}),
            &sizes,
            undef()
        ))[0]["iterations"],
        "infinite"
    );
    same!(
        shape(marquee(
            "Compose",
            json!({}),
            &sizes,
            json!({"direction": "rtl"})
        ))[2],
        -180
    );
    same!(marquee("Compose", json!({}), wide(90, 90), undef()), []);
    same!(
        marquee("Compose", json!({"iterations": 0}), &sizes, undef()),
        []
    );
    says(
        &reason(
            json!({"platform": "Compose", "motion": "widget", "type": "basicMarquee", "arguments": {}}),
            undef(),
        ),
        &["size of the content and its container: content"],
    );
}

#[test]
fn a_smooth_curve_needs_numbers_and_points_that_go_forwards() {
    fn keyframes(input: impl Js, values: impl Js, frame: impl Js) -> V {
        let frame = json!(frame);
        json!({"platform": "Compose", "motion": "animate", "input": input, "unit": "px", "values": values, "spec": call("keyframesWithSpline", json!({"at": [with(json!({"at": 100}), frame.clone())]}))})
    }
    says(
        &reason(
            keyframes(
                "translationX",
                json!({"from": 0, "to": 1}),
                json!({"value": 1, "using": "EaseIn"}),
            ),
            undef(),
        ),
        &["curve of its own"],
    );
    says(
        &reason(
            keyframes("translationX", json!({"to": 1}), json!({"value": 1})),
            undef(),
        ),
        &["needs numbers"],
    );
    fn through(x1: impl Js, x2: impl Js) -> V {
        call(
            "ImplicitlyAnimatedWidget",
            json!({"duration": 100, "curve": call("CatmullRomCurve", json!({"controlPoints": [{"dx": x1, "dy": 0.5}, {"dx": x2, "dy": 0.5}]}))}),
        )
    }
    says(
        &reason(
            json!({"platform": "Flutter", "motion": "animate", "input": "opacity", "values": {"from": 0, "to": 1}, "spec": through(0.9, 0.1)}),
            undef(),
        ),
        &["back in time"],
    );
}
