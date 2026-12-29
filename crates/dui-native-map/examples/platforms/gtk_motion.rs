use super::*;

fn facts() -> &'static V {
    read("rules/controls/measured/gtk-motion.v1.json")
}
fn easings() -> V {
    json!({"linear": undef(), "ease-out-3": {"kind": "flipped", "easing": {"kind": "power", "exponent": 3}}})
}
fn animations_of(type_: impl Js, given: impl Js, backwards: impl Js) -> V {
    let backwards = preset(backwards, false);
    let made = native_motion(
        json!([{"platform": "GTK", "motion": "widget", "type": type_, "arguments": given, "backwards": backwards, "from": {"location": null}}]),
        json!({"target": "card"}),
    );
    same!(made["unresolved"], []);
    made["animations"].clone()
}
fn reason_of(type_: impl Js, given: impl Js) -> V {
    native_motion(json!([{"platform": "GTK", "motion": "widget", "type": type_, "arguments": given, "from": {"location": null}}]), json!({"target": "card"}))["unresolved"][0]["reason"].clone()
}
fn track(animation: impl Js, property: impl Js) -> V {
    let animation = json!(animation);
    let property = json!(property);
    find(&animation["tracks"], |one| {
        equal(&one["property"], &property)
    })
}
#[test]
fn a_revealer_resizes_and_fades_as_gtk_was_seen_to() {
    for row2 in list(&pairs(&facts()["revealer"])) {
        let (kind, way) = word(&row2[0]).rsplit_once("-").expect("type and way");
        let phase = (if way == "show" { "enter" } else { "exit" });
        let found = keep(
            &animations_of(
                "GtkRevealer",
                json!({"transition-type": kind, "transition-duration": 400}),
                undef(),
            ),
            |row4| row4["trigger"]["phase"] == phase,
        );
        let made6 = json!([
            find(&found, |row5| truthy(&row5["geometry"])),
            find(&found, |one| truthy(&track(&one, "opacity")))
        ]);
        check(
            &json!([truthy(&made6[0]), truthy(&made6[1])]),
            &json!([
                truthy(&or(&row2[1]["width"], &row2[1]["height"]).clone()),
                truthy(&row2[1]["opacity"])
            ]),
            word(&row2[0]),
        );
        for row7 in list(&found) {
            check(
                &json!([row7["timing"]["durationMs"], row7["timing"]["easing"]]),
                &json!([
                    400,
                    easings()[word(
                        &or(
                            &or(&row2[1]["width"], &row2[1]["height"]).clone(),
                            &row2[1]["opacity"]
                        )
                        .clone()["easing"]
                    )]
                ]),
                word(&row2[0]),
            );
        }
        if !truthy(&made6[0]) {
            continue;
        }
        let end = made6[0]["geometry"][(if way == "show" { "from" } else { "to" })].clone();
        check(
            &end,
            &json!({"width": (if truthy(&row2[1]["width"]) { json!(0) } else { json!(1) }), "height": (if truthy(&row2[1]["height"]) { json!(0) } else { json!(1) })}),
            word(&row2[0]),
        );
        fn held(move_: impl Js) -> V {
            let move_ = json!(move_);
            (if truthy(&move_) {
                json!({"start": 0, "end": 1})[word(&move_["held"])].clone()
            } else {
                json!(0.5)
            })
        }
        check(
            &made6[0]["geometry"]["anchor"],
            &json!({"x": held(&row2[1]["width"]), "y": held(&row2[1]["height"])}),
            word(&row2[0]),
        );
    }
}

/// Which way a page goes from its place, or comes to it, on both axes.
fn seen_way(moves: impl Js, page: impl Js, end: impl Js) -> V {
    let moves = json!(moves);
    let page = json!(page);
    let end = json!(end);
    each_of(&json!(["x", "y"]), |axis| {
        let way = &moves[&format!("{} {}", say(&page), say(axis))][word(&end)];
        json!(sign(num(or(way, &json!(0)))))
    })
}
fn converted_way(animation: impl Js) -> V {
    let value = find(&track(&animation, "transform")["keyframes"], |frame| {
        truthy(&frame["value"])
    })["value"]
        .clone();
    let made8 = or(
        &value["operations"][0]["translate"],
        &json!({"x": {"value": 0}, "y": {"value": 0}}),
    )
    .clone();
    json!([
        sign(num(&made8["x"]["value"])),
        sign(num(&made8["y"]["value"]))
    ])
}
#[test]
fn the_pages_of_a_stack_move_as_gtk_was_seen_to_move_them() {
    for row9 in list(&pairs(&facts()["stack"])) {
        let (kind, way) = word(&row9[0]).rsplit_once("-").expect("type and way");
        if way == "size" {
            continue;
        }
        let found = animations_of("GtkStack", json!({"transition-type": kind}), way == "back");
        let made12 = each_of(&json!(["enter", "exit"]), |phase| {
            find(&found, |row11| equal(&row11["trigger"]["phase"], &phase))
        });
        let made13 = (if way == "back" {
            json!(["first", "second"])
        } else {
            json!(["second", "first"])
        });
        check(
            &converted_way(&made12[0]),
            &seen_way(&row9[1], &made13[0], "from"),
            word(&row9[0]),
        );
        check(
            &converted_way(&made12[1]),
            &seen_way(&row9[1], &made13[1], "to"),
            word(&row9[0]),
        );
        check(
            &json!(
                list(&json!([
                    track(&made12[0], "opacity"),
                    track(&made12[1], "opacity")
                ]))
                .iter()
                .all(truthy)
            ),
            &json!(truthy(&row9[1]["page"])),
            word(&row9[0]),
        );
        for row14 in list(&found) {
            check(
                &json!([row14["timing"]["durationMs"], row14["timing"]["easing"]]),
                &json!([
                    facts()["defaults"]["stack"],
                    easings()[word(&values(&row9[1])[0]["easing"])]
                ]),
                word(&row9[0]),
            );
        }
    }
}

#[test]
fn a_page_that_covers_or_uncovers_another_one_lies_above_it() {
    let made15 = json!([
        animations_of("GtkStack", json!({"transition-type": "over-up"}), undef()),
        animations_of(
            "GtkStack",
            json!({"transition-type": "GTK_STACK_TRANSITION_TYPE_UNDER_UP"}),
            undef()
        )
    ]);
    same!(
        each_of(&made15[0], |one| json!([
            one["trigger"]["phase"],
            truthy(&track(&one, "zIndex"))
        ])),
        [["enter", true], ["exit", false]]
    );
    // The page below stays until the one above has come.
    same!(
        each_of(&track(&made15[0][1], "opacity")["keyframes"], |row16| row16
            ["value"]["value"]
            .clone()),
        [1, 1]
    );
    same!(
        each_of(&made15[1], |one| json!([
            one["trigger"]["phase"],
            truthy(&track(&one, "zIndex"))
        ])),
        [["exit", true]]
    );
}

#[test]
fn a_stack_takes_the_size_of_its_new_page_slowly_only_where_gtk_does() {
    fn sized(given: impl Js) -> f64 {
        let given = json!(given);
        size(&keep(
            &animations_of(
                "GtkStack",
                with(json!({"transition-duration": 1000}), given.clone()),
                undef(),
            ),
            |row17| row17["trigger"]["kind"] == "change",
        ))
    }
    same!(sized(json!({"transition-type": "crossfade"})), 0);
    for type_ in list(&json!(["none", "crossfade", "slide_left"])) {
        check(
            &json!(sized(
                json!({"transition-type": type_, "interpolate-size": true})
            )),
            &(if truthy(&facts()["stack"][&format!("{}-size", say(&type_))]["width"]) {
                json!(1)
            } else {
                json!(0)
            }),
            word(&type_),
        );
    }
}

#[test]
fn a_turn_in_depth_and_an_unknown_name_are_named() {
    says(
        &reason_of("GtkRevealer", json!({"transition-type": "swing-down"})),
        &["perspective"],
    );
    says(
        &reason_of("GtkStack", json!({"transition-type": "rotate-left"})),
        &["perspective"],
    );
    says(
        &reason_of("GtkStack", json!({"transition-type": "wobble"})),
        &["not known: wobble"],
    );
}
