//! AppKit's own transitions, rows, pages, symbols and pictures against what the AppKit motion host
//! saw of them: scripts/platforms/appkit-motion.mjs records fixtures/native-motion/appkit-motion.json.
use super::*;

fn recorded() -> &'static V {
    read("fixtures/native-motion/appkit-motion.json")
}
fn gaps() -> &'static V {
    &read("rules/input/motion.v1.json")["gaps"]
}
fn from() -> V {
    json!({"syntax": "call", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn converted(given2: impl Js, platform: impl Js, target: impl Js) -> V {
    let given2 = json!(given2);

    let platform = preset(platform, "macOS");
    let target = preset(target, "card");
    let made3 = convert_motion(
        each_of(&given2["facts"], |fact| {
            with(
                with(json!({"from": from()}), fact.clone()),
                json!({"platform": platform}),
            )
        }),
        json!({"target": target}),
    );
    check(&made3["unresolved"], &json!([]), word(&given2["name"]));
    (if truthy(&given2["phase"]) && target == "card" {
        keep(&made3["animations"], |row4| {
            equal(&row4["trigger"]["phase"], &given2["phase"])
        })
    } else {
        made3["animations"].clone()
    })
}
fn alike() -> V {
    json!({"layers": "uikit-layers", "tracks": "swiftui-tracks", "contents": "swiftui-contents", "customs": "swiftui-customs", "glass": "swiftui-glass", "texts": "swiftui-texts", "scrolls": "swiftui-scrolls"})
}
#[test]
fn what_the_mac_shows_as_uikit_does_converts_alike() {
    for row5 in list(&pairs(&alike())) {
        let made6 = read(&format!("fixtures/native-motion/{}.json", word(&row5[1])));
        check(
            &recorded()["same"][word(&row5[0])],
            &json!(size(&made6["rows"])),
            word(&row5[0]),
        );
        // The glass and glyph proofs make the facts of the rows that have none.
        for row in list(&keep(&made6["rows"], |row7| truthy(&row7["facts"]))) {
            check(
                &converted(&row, undef(), undef()),
                &converted(&row, "iOS", undef()),
                word(&row["name"]),
            );
        }
    }
}

fn rest() -> V {
    json!({"opacity": 1, "brightness": 1, "cut": 0})
}
/// How far each value may be off. A picture finds a corner to a part of a point.
fn near() -> V {
    json!({"corners": 0.1, "opacity": 0.012, "brightness": 0.001, "cut": 0.1})
}
/// A timer of AppKit begins up to 10 ms before the clock of the layers and is up to three
/// pictures behind, and it moves views by whole and half points.
const EARLY: u32 = 10;
const LATE: u32 = 50;
fn off(shown: &V, time: f64, seen: &V, near: &V) -> Vec<String> {
    let away = |name: &str| {
        if name == "corners" {
            return apart(&seen["corners"], &shown["corners"]);
        }
        let value = match &seen[name] {
            V::Array(values) => &values[0],
            value => value,
        };
        (num(&shown[name]) - num(or(value, &rest()[name]))).abs()
    };
    let names = near.as_object().expect("tolerances").iter();
    let names = names.filter(|(name, _)| *name != "corners" || truthy(&seen["corners"]));
    names
        .filter(|(name, near)| away(name) > num(near))
        .map(|(name, _)| format!("{name} at {time}: {}, not {}", shown[name], seen[name]))
        .collect()
}
/// The farthest that a coordinate of one box is from that of the other.
fn apart(one: &V, other: &V) -> f64 {
    let gaps = list(&flat(one))
        .iter()
        .zip(list(&flat(other)))
        .map(|(one, other)| (num(one) - num(other)).abs())
        .collect::<Vec<_>>();
    gaps.into_iter().fold(0., f64::max)
}
#[test]
fn contents_of_a_layer_and_views_of_appkit_look_as_it_shows_them() {
    for row in list(&cat(&[
        recorded()["transitions"].clone(),
        keep(&recorded()["views"], |row9| {
            row9["facts"][0]["motion"] == "transition"
        }),
    ])) {
        let animations = converted(&row, undef(), undef());
        for row10 in list(&row["at"]) {
            let near = with(
                near(),
                json!({"corners": or(&row["tolerance"], &near()["corners"]).clone()}),
            );
            let (time, seen) = (num(&row10[0]), &row10[1]);
            let area = &row["facts"][0]["size"];
            let (near, times) = if truthy(&row["timer"]) {
                let lates = 0..=EARLY + LATE;
                let times = lates.map(|late| time + f64::from(EARLY) - f64::from(late));
                let wide = json!({"corners": 2, "opacity": 0.03});
                (with(near, wide), times.map(|at| at.max(0.)).collect())
            } else {
                (near, vec![time.max(0.)])
            };
            let shown = looks(&animations, area, times.iter().copied());
            let found = shown.iter().zip(&times);
            let found = found.map(|(shown, at)| off(shown, *at, seen, &near));
            let fewest = found.min_by_key(Vec::len).expect("a picture");
            check(&json!(fewest), &json!([]), word(&row["name"]));
            if !known(&row10[1]["zPosition"]) {
                continue;
            }
            let made11 = or(&row10[1]["shadow"], &json!([])).clone();
            let shadow = (if truthy(&row10[1]["shadow"]) {
                json!(format!(
                    "{}px {}px {}px 0px #000000{}",
                    say(&made11[0]),
                    say(&(if truthy(&json!(-num(&made11[1]))) {
                        json!(-num(&made11[1]))
                    } else {
                        json!(0)
                    })),
                    num(&made11[2]) * 2.,
                    format!("{:x}", (num(&made11[3]) * 255.).round() as u8)
                ))
            } else {
                row10[1]["shadow"].clone()
            });
            check(
                &shown_at(&animations, &row10[0], &row["facts"][0]["size"])["shadow"],
                &shadow,
                word(&row["name"]),
            );
            assert!(
                list(&animations).iter().any(|row12| list(&row12["tracks"])
                    .iter()
                    .any(|row13| row13["property"] == "zIndex")),
                "{}",
                say(&row["name"])
            );
        }
    }
}

#[test]
fn a_selection_that_floats_goes_to_the_chosen_item() {
    let made15 = keep(&recorded()["views"], |row14| {
        row14["facts"][0]["motion"] == "change"
    });
    let made16 = converted(&made15[0], undef(), undef());
    same!(made16[0]["geometry"], {"changes": "position"});
    for row17 in list(&made15[0]["at"]) {
        let made18 = made15[0]["facts"][0]["size"].clone();
        let left = 1. - progress_at(&made16[0], &row17[0]);
        let place = json!([
            (num(&made15[0]["from"][0]) * left) - (num(&made18["width"]) / 2.),
            (num(&made15[0]["from"][1]) * left) - (num(&made18["height"]) / 2.)
        ]);
        for (axis, value) in list(&place).iter().enumerate() {
            let corner = &row17[1]["corners"][0];
            let gap = num(&corner[axis]) - num(value);
            assert!(gap.abs() < 0.1, "{}: {corner}, not {place}", row17[0]);
        }
    }
}

/// AppKit puts the symbol on its own grid.
fn near_symbol() -> V {
    json!({"scale": 0.016, "opacity": 0.12, "degrees": 0.8, "x": 0.07, "y": 0.07})
}
#[test]
fn symbols_look_as_appkit_shows_them() {
    for row in list(&keep(&recorded()["symbols"], |row19| {
        !truthy(&row19["stays"])
    })) {
        // An image view of AppKit puts the old symbol where the new one begins, which is a speck here.
        let names = or(&row["only"], &keys(&near_symbol())).clone();
        let made20 = row["facts"][0].clone();
        let near = (if truthy(
            &(if truthy(&made20["layers"]) {
                made20["layers"].clone()
            } else {
                made20["runs"].clone()
            }),
        ) {
            undef()
        } else {
            object(&each_of(&names, |name| {
                json!([name, near_symbol()[word(&name)]])
            }))
        });
        check(
            &script(
                "symbol-looks.mts#symbolDifferences",
                json!([
                    &row,
                    converted(&row, "macOS", "symbol"),
                    json!({"first": -2, "last": 1, "near": near, "behind": 1}),
                ]),
            ),
            &json!([]),
            word(&row["name"]),
        );
    }
}

#[test]
fn nsimageview_leaves_a_symbol_scaled_when_the_effect_is_removed() {
    let made22 = keep(&recorded()["symbols"], |row21| truthy(&row21["stays"]));
    same!(converted(&made22[0], "macOS", "symbol"), []);
    for row23 in list(&made22[0]["at"]) {
        assert!(
            (num(&row23[1][0]["scale"]) - num(&made22[0]["stays"])).abs() < 0.005,
            "{}: {}",
            say(&row23[0]),
            say(&row23[1][0]["scale"])
        );
    }
}

#[test]
fn a_scroller_flashes_for_a_second_and_a_quarter() {
    let made24 = recorded()["clocks"].clone();
    let made25 = converted(&made24[0], undef(), undef());
    let timing = &made25[0]["timing"];
    let alpha = |frame: &V| {
        let digits = word(&frame["value"]["thumb"]).get(7..).unwrap_or_default();
        let digits = format!("{digits:f<2}");
        f64::from(u8::from_str_radix(&digits, 16).expect("an opacity")) / 255.
    };
    let seen = list(&made24[0]["at"]);
    let calls = (0..50).flat_map(|late| {
        seen.iter().map(move |row28| {
            let time = (num(&row28[0]) + f64::from(late)).min(num(&timing["durationMs"]));
            json!([{"$ref": "held0"}, {"$ref": "held1"}, time])
        })
    });
    let held = [&made25[0]["tracks"][0], timing];
    let shown = replayed("play-motion.between", &held, calls);
    let farthest = shown.chunks(seen.len()).map(|shown| {
        let gaps = shown.iter().zip(seen).map(|(at, row28)| {
            let [one, other] = [alpha(&at[0]), alpha(&at[1])];
            (one + (other - one) * num(&at[2]) - num(&row28[1]["opacity"])).abs()
        });
        gaps.fold(0., f64::max)
    });
    let best = farthest.fold(f64::INFINITY, f64::min);
    assert!(best < 0.06, "{best}");
}

#[test]
fn an_animated_image_shows_each_picture_for_its_time() {
    for row in list(&slice(&recorded()["clocks"], 1, None)) {
        let made29 = converted(&row, undef(), undef());
        let offsets = each_of(&made29[0]["tracks"][0]["keyframes"], |row30| {
            json!(num(&row30["offset"]) * num(&made29[0]["timing"]["durationMs"]))
        });
        let made31 = row["facts"][0]["spec"]["arguments"].clone();
        same!(
            made29[0]["timing"]["iterations"],
            (if truthy(&made31["loopCount"]) {
                made31["loopCount"].clone()
            } else {
                json!("infinite")
            })
        );
        for row33 in list(&keep(&row["at"], |row32| {
            row32[0].is_number() && num(&row32[0]) < size(&offsets) - 1.
        })) {
            let late = num(&row33[1])
                - (num(&offsets[(num(&row33[0]) + 1.) as usize])
                    - num(&offsets[num(&row33[0]) as usize]));
            assert!(
                late > -3. && late < 15.,
                "{}, picture {}: {} ms",
                say(&row["name"]),
                say(&row33[0]),
                say(&row33[1])
            );
        }
    }
}

/// A picture of the window server, in ms.
const PICTURE: f64 = 1000. / 120.;
/// The server widens the frame of a window to whole points on each side.
const NEAR_FRAME: f64 = 2.;
/// When a value that goes from 0 towards 1 first gets to each of the goals.
fn reached(values: impl Fn(Vec<f64>) -> Vec<f64>, goals: &[f64]) -> Vec<f64> {
    let whole = values((0..2000).map(f64::from).collect());
    let first = |goal: &f64| {
        let at = whole.iter().position(|value| value >= goal);
        at.expect("a time at which the value gets there") as f64
    };
    let mut ends: Vec<[f64; 2]> = goals
        .iter()
        .map(first)
        .map(|late| [(late - 1.).max(0.), late])
        .collect();
    for _ in 0..30 {
        let middles: Vec<_> = ends
            .iter()
            .map(|[early, late]| (early + late) / 2.)
            .collect();
        let values = values(middles.clone());
        for (index, end) in ends.iter_mut().enumerate() {
            end[usize::from(values[index] >= goals[index])] = middles[index];
        }
    }
    ends.into_iter().map(|[_, late]| late).collect()
}
#[test]
fn a_popover_grows_from_its_arrow_and_goes_back_as_the_window_server() {
    for row in list(&recorded()["popovers"]) {
        let name = word(&row["name"]);
        let [width, height] = [0, 1].map(|at| num(&row["frame"][at]));
        let area = json!({"width": width, "height": height});
        let corners_of = |[x, y, w, h]: [f64; 4]| {
            let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
            json!(corners.map(|[left, top]| [left - width / 2., top - height / 2.]))
        };
        for (phase, all) in row["at"].as_object().expect("phases") {
            let phased = with(row.clone(), json!({"phase": phase}));
            let animations = converted(phased, undef(), undef());
            let share = |opacity: &V| {
                let opacity = num(opacity);
                if phase == "enter" {
                    opacity
                } else {
                    1. - opacity
                }
            };
            // Near its end a value stays for many pictures, or comes by twice.
            let seen = keep(all, |row37| {
                let share = share(&row37[1]);
                share > 0. && share < 0.985
            });
            let seen = list(&seen);
            let goals: Vec<_> = seen.iter().map(|row38| share(&row38[1])).collect();
            let shares = |times| {
                let looks = looks(&animations, &area, times);
                looks.iter().map(|look| share(&look["opacity"])).collect()
            };
            let times = reached(shares, &goals);
            let shown = looks(&animations, &area, times.iter().copied());
            for ((row39, look), time) in seen.iter().zip(&shown).zip(&times) {
                let frame = corners_of([2, 3, 4, 5].map(|at| num(&row39[at])));
                let far = apart(&frame, &look["corners"]);
                assert!(far <= NEAR_FRAME, "{name}, {phase} at {time}: {far}");
            }
            // The clock of the host says when it asked, not when the server drew. The values tell that:
            // they lie whole pictures apart. At most one was drawn between two pictures.
            let counts = times.iter().map(|time| (time - times[0]) / PICTURE);
            let between: Vec<_> = counts
                .filter(|count| (count - count.round()).abs() > 0.02)
                .collect();
            assert!(
                seen.len() > 15 && between.len() <= 1,
                "{name}, {phase}: {between:?} of {}",
                seen.len()
            );
            if phase == "exit" {
                continue;
            }
            let pictures = (0..60).map(|count| f64::from(count) * PICTURE);
            let wide = looks(&animations, &area, pictures);
            let wide = wide.iter().map(|look| &look["corners"]);
            let widest = wide
                .map(|corners| num(&corners[1][0]) - num(&corners[0][0]))
                .fold(f64::NEG_INFINITY, f64::max);
            let past = widest - maximum(&each_of(all, |row42| row42[4].clone()));
            assert!(past.abs() <= NEAR_FRAME, "{name}: {past}");
        }
    }
}

#[test]
fn a_popover_without_the_side_of_its_arrow_is_asked_for_it() {
    let made43 = convert_motion(
        json!([{"from": from(), "platform": "macOS", "motion": "widget", "type": "NSPopover.animates", "arguments": {}}]),
        json!({"target": "card"}),
    );
    says(&made43["unresolved"][0]["reason"], &["anchor"]);
}

#[test]
fn appkits_own_facts_are_asked_for() {
    fn reason(fact: impl Js) -> V {
        let fact = json!(fact);
        convert_motion(
            json!([with(
                json!({"from": from(), "platform": "macOS", "motion": "transition"}),
                fact.clone()
            )]),
            json!({"target": "card"}),
        )["unresolved"][0]["reason"]
            .clone()
    }
    let push = json!({"type": "CATransition.push", "arguments": {"subtype": "fromTop"}});
    same!(
        reason(json!({"transition": push, "spec": {"type": "CAMediaTiming"}})),
        gaps()["flippedSide"]
    );
    says(
        &reason(json!({"transition": "NSPageController.TransitionStyle.stackBook"})),
        &["colorScheme"],
    );
}
