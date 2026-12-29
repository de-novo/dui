//! The outlines of composed SwiftUI shapes. fixtures/native-corners/swiftui-shapes.json holds what
//! SwiftUI's own `path(in:)` gives (scripts/platforms/swiftui-shapes.swift).
use super::*;

fn recorded() -> &'static V {
    read("fixtures/native-corners/swiftui-shapes.json")
}

fn from() -> V {
    json!({"syntax": "inline", "text": "test", "location": {"file": "test", "line": 1, "column": 1, "start": 0, "end": 4}})
}
const S: &str = "SwiftUICore.";
fn v(value: impl Js) -> V {
    json!({"value": value})
}
fn dp(value: impl Js) -> V {
    json!({"value": value, "unit": "dp"})
}
fn api(name: impl Js, args: impl Js) -> V {
    let name = json!(name);
    let args = json!(args);
    v(with(
        json!({"api": format!("{S}{}", say(&name))}),
        (if truthy(&args) {
            json!({"args": args})
        } else {
            json!({})
        }),
    ))
}
fn converted(path: impl Js, value: impl Js, more: impl Js) -> V {
    let path = json!(path);
    let more = json!(more);
    convert_element(json!([with(
        with(
            json!({"platform": "iOS", "path": format!("{S}{}", say(&path)), "value": value}),
            more.clone()
        ),
        json!({"from": from()})
    )]))
}
fn style_of(made: impl Js, property: impl Js) -> V {
    let made = json!(made);
    let property = json!(property);
    find(&made["style"], |entry| equal(&entry["property"], &property))["value"].clone()
}
fn on(self_: impl Js, name: impl Js, args: impl Js) -> V {
    let args = json!(args);
    api(&name, with(json!({"self": self_}), args.clone()))
}
fn inset(self_: impl Js, type_: impl Js, by: impl Js) -> V {
    let type_ = json!(type_);
    let by = json!(by);
    on(
        &self_,
        format!("{}.inset(by:)", say(&type_)),
        json!({"amount": dp(&by)}),
    )
}
fn anchor(name: impl Js) -> V {
    let name = json!(name);
    api(format!("UnitPoint.{}", say(&name)), undef())
}
fn degrees(value: impl Js) -> V {
    api("Angle.degrees(_:)", json!({"degrees": v(&value)}))
}
fn sides(width: impl Js, height: impl Js) -> V {
    v(json!({"width": dp(&width), "height": dp(&height)}))
}
fn rectangle() -> V {
    api("Rectangle.init()", undef())
}
fn circle() -> V {
    api("Circle.init()", undef())
}
fn ellipse() -> V {
    api("Ellipse.init()", undef())
}
fn capsule() -> V {
    api("Capsule.init(style:)", undef())
}
fn rounded(radius: impl Js, style: impl Js) -> V {
    let style = json!(style);
    api(
        "RoundedRectangle.init(cornerRadius:style:)",
        with(
            json!({"cornerRadius": dp(&radius)}),
            (if truthy(&style) {
                json!({"style": v(&style)})
            } else {
                json!({})
            }),
        ),
    )
}
fn round() -> V {
    rounded(10, "circular")
}
fn soft() -> V {
    rounded(10, undef())
}
fn uneven() -> V {
    api(
        "UnevenRoundedRectangle.init(topLeadingRadius:bottomLeadingRadius:bottomTrailingRadius:topTrailingRadius:style:)",
        json!({"topLeadingRadius": dp(10), "bottomLeadingRadius": dp(0), "bottomTrailingRadius": dp(20), "topTrailingRadius": dp(5), "style": v("circular")}),
    )
}
fn moved() -> V {
    on(
        rectangle(),
        "Shape.offset(x:y:)",
        json!({"x": dp(3), "y": dp(4)}),
    )
}
fn slanted() -> V {
    let mut made = api(
        "CGAffineTransform.init(a:b:c:d:tx:ty:)",
        json!({"a": v(1), "b": v(0.5), "c": v(0), "d": v(1), "tx": v(2), "ty": v(3)}),
    );
    made["value"]["api"] = json!("CoreFoundation.CGAffineTransform.init(a:b:c:d:tx:ty:)");
    made
}
fn small() -> V {
    on(
        capsule(),
        "Shape.size(width:height:)",
        json!({"width": dp(40), "height": dp(20)}),
    )
}
fn shapes() -> V {
    json!({"rectangle": rectangle(), "circle": circle(), "ellipse": ellipse(), "capsule": capsule(), "round capsule": api("Capsule.init(style:)", json!({"style": v("circular")})), "round corners": round(), "soft corners": soft(), "softer corners": rounded(25, undef()), "corners without room": rounded(40, undef()), "uneven corners": uneven(), "glass": api("DefaultGlassEffectShape.init()", undef()), "rectangle inset": inset(rectangle(), "Rectangle", 5), "circle inset": inset(circle(), "Circle", 5), "ellipse inset": inset(ellipse(), "Ellipse", 5), "capsule inset": inset(capsule(), "Capsule", 5), "round corners inset": inset(round(), "RoundedRectangle", 4), "round corners inset past the radius": inset(round(), "RoundedRectangle", 12), "round corners outset": inset(round(), "InsettableShape", -4), "soft corners inset": inset(soft(), "RoundedRectangle", 4), "uneven corners inset": inset(uneven(), "UnevenRoundedRectangle", 6), "uneven corners outset": inset(uneven(), "UnevenRoundedRectangle", -6), "inset twice": inset(inset(soft(), "RoundedRectangle", 2), "RoundedRectangle", 3), "offset": on(round(), "Shape.offset(x:y:)", json!({"x": dp(3), "y": dp(4)})), "offset by a size": on(round(), "Shape.offset(_:)", json!({"offset": sides(3, 4)})), "offset inset": inset(moved(), "OffsetShape", 5), "rotation": on(rectangle(), "Shape.rotation(_:anchor:)", json!({"angle": degrees(30)})), "rotation about a corner": on(rectangle(), "Shape.rotation(_:anchor:)", json!({"angle": degrees(30), "anchor": anchor("topLeading")})), "rotation inset": inset(on(rectangle(), "Shape.rotation(_:anchor:)", json!({"angle": degrees(90)})), "RotatedShape", 5), "scale": on(soft(), "Shape.scale(_:anchor:)", json!({"scale": v(0.5)})), "scale about a corner": on(rectangle(), "Shape.scale(x:y:anchor:)", json!({"x": v(0.5), "y": v(2), "anchor": anchor("topLeading")})), "transform": on(rectangle(), "Shape.transform(_:)", json!({"transform": slanted()})), "size": on(circle(), "Shape.size(_:)", json!({"size": sides(40, 20)})), "size in the middle": on(rectangle(), "Shape.size(width:height:anchor:)", json!({"width": dp(40), "height": dp(20), "anchor": anchor("center")})), "size at a corner": on(rectangle(), "Shape.size(_:anchor:)", json!({"size": sides(40, 20), "anchor": anchor("bottomTrailing")})), "scale of a size": on(small(), "Shape.scale(_:anchor:)", json!({"scale": v(2), "anchor": anchor("topLeading")}))})
}
fn names() -> V {
    json!({"move": ["x", "y"], "line": ["x", "y"], "cubic": ["x1", "y1", "x2", "y2", "x", "y"], "close": []})
}
fn segment(given2: impl Js) -> V {
    let given2 = json!(given2);
    let numbers = slice(&given2, 1, None);
    with(
        json!({"kind": given2[0]}),
        object(
            &list(&names()[word(&given2[0])])
                .iter()
                .enumerate()
                .map(|(at, name)| {
                    let at = at as f64;
                    json!([name, numbers[(at) as usize]])
                })
                .collect::<V>(),
        ),
    )
}
type Line = [[f64; 2]; 2];

/// The lines of a closed outline, its curves as short ones.
fn lines_of(segments: impl Js) -> Vec<Line> {
    let place = |point: &V| [num(&point["x"]), num(&point["y"])];
    let mut lines = Vec::new();
    for part in list(&subpaths(flatten_segments(&segments, 0.001))) {
        let start = place(&part["start"]);
        let mut from = start;
        for to in list(&part["parts"]).iter().map(place).chain([start]) {
            lines.push([from, to]);
            from = to;
        }
    }
    lines
}
fn distance([x, y]: [f64; 2], [[ax, ay], [bx, by]]: Line) -> f64 {
    let [dx, dy] = [bx - ax, by - ay];
    let long = dx * dx + dy * dy;
    let share = ((x - ax) * dx + (y - ay) * dy) / if long == 0. { 1. } else { long };
    let share = share.clamp(0., 1.);
    (x - ax - share * dx).hypot(y - ay - share * dy)
}
/// How far the points of one outline are from the lines of the other, at most.
fn farthest(one: &[Line], two: &[Line]) -> f64 {
    let nearest = |point| {
        let gaps = two.iter().map(|&line| distance(point, line));
        gaps.fold(f64::INFINITY, f64::min)
    };
    one.iter()
        .map(|line| nearest(line[0]))
        .fold(f64::NEG_INFINITY, f64::max)
}
fn near(segments: impl Js, expected: impl Js, name: impl Js) {
    let (one, two) = (lines_of(segments), lines_of(expected));
    let most = farthest(&one, &two).max(farthest(&two, &one));
    assert!(most < 0.02, "{}: {most} points apart", say(&json!(name)));
}
fn drawn_path(self_: impl Js, rect: impl Js, more: impl Js) -> V {
    let rect = preset(rect, v(json!({"x": 0, "y": 0, "width": 100, "height": 60})));
    style_of(
        converted(
            "Shape.path(in:)",
            json!({"self": self_, "rect": rect}),
            &more,
        ),
        "pathData",
    )["clips"][0]["shape"]["path"]["segments"]
        .clone()
}
fn percent(segments: impl Js, width: impl Js, height: impl Js) -> V {
    let segments = json!(segments);
    let width = json!(width);
    let height = json!(height);
    each_of(&segments, |row9| {
        let rest = without(&row9, &["kind"]);
        with(
            json!({"kind": row9["kind"]}),
            object(&each_of(&pairs(&rest), |row10| {
                json!([
                    row10[0],
                    (num(&row10[1]["value"]) / 100.)
                        * (if word(&row10[0]).starts_with("x") {
                            num(&width)
                        } else {
                            num(&height)
                        })
                ])
            })),
        )
    })
}
#[test]
fn path_in_of_every_shape_is_the_one_swiftui_gives() {
    same!(
        sorted(&each_of(&recorded()["cases"], |row11| row11["name"].clone())),
        sorted(&keys(&shapes()))
    );
    for row12 in list(&recorded()["cases"]) {
        let segments = drawn_path(
            &shapes()[word(&row12["name"])],
            undef(),
            json!({"direction": "ltr"}),
        );
        assert!(truthy(&segments), "{}", say(&row12["name"]));
        // A trimmed outline shows from where the path begins.
        let made13 = json!([segments[0], segment(&row12["path"][0])]);
        assert!(
            (num(&made13[0]["x"]) - num(&made13[1]["x"]))
                .hypot(num(&made13[0]["y"]) - num(&made13[1]["y"]))
                < 0.01,
            "{} starts elsewhere",
            say(&row12["name"])
        );
        near(
            &segments,
            each_of(&row12["path"], |v| segment(v)),
            &row12["name"],
        );
    }
}

#[test]
fn a_clip_to_a_composed_shape_is_its_outline_in_shares_of_the_box() {
    fn clips(shape: impl Js, more: impl Js) -> V {
        style_of(
            converted("View.clipShape(_:style:)", json!({"shape": shape}), &more),
            "clipShape",
        )["clips"]
            .clone()
    }
    let area = json!({"width": 100, "height": 60});
    for name in list(&json!([
        "capsule inset",
        "scale",
        "transform",
        "size at a corner"
    ])) {
        let expected = each_of(
            &find(&recorded()["cases"], |one| equal(&one["name"], &name))["path"],
            |v| segment(v),
        );
        near(
            percent(
                &clips(&shapes()[word(&name)], json!({"size": area}))[0]["shape"]["boxPath"]["segments"],
                100,
                60,
            ),
            &expected,
            &name,
        );
    }
    // The points follow from the laid-out size, so without it the shape stays open.
    assert!(!known(&clips(&shapes()["scale"], undef())));
    says(
        &converted(
            "View.clipShape(_:style:)",
            json!({"shape": shapes()["scale"]}),
            undef(),
        )["unresolvedStyle"][0]["reason"],
        &["laid-out size"],
    );
    let background = converted(
        "View.background(_:in:fillStyle:)",
        json!({"style": v(json!([255, 0, 0, 255])), "shape": shapes()["circle inset"]}),
        json!({"size": area}),
    );
    same!(size(&style_of(&background, "boxShape")["clips"]), 1);
}

#[test]
fn the_other_makers_of_a_composed_shape_say_the_same() {
    fn same(one: V, two: V) {
        let [one, two] = [one, two].map(|shape| drawn_path(shape, undef(), undef()));
        check(&one, &two, "another maker of the same shape");
    }
    let shape = soft();
    same(
        api(
            "OffsetShape.init(shape:offset:)",
            json!({"shape": shape, "offset": sides(3, 4)}),
        ),
        on(
            soft(),
            "Shape.offset(x:y:)",
            json!({"x": dp(3), "y": dp(4)}),
        ),
    );
    same(
        api(
            "RotatedShape.init(shape:angle:anchor:)",
            json!({"shape": shape, "angle": degrees(30)}),
        ),
        on(
            soft(),
            "Shape.rotation(_:anchor:)",
            json!({"angle": degrees(30)}),
        ),
    );
    same(
        api(
            "ScaledShape.init(shape:scale:anchor:)",
            json!({"shape": shape, "scale": v(json!({"width": v(0.5), "height": v(0.5)}))}),
        ),
        shapes()["scale"].clone(),
    );
    same(
        api(
            "TransformedShape.init(shape:transform:)",
            json!({"shape": rectangle(), "transform": slanted()}),
        ),
        shapes()["transform"].clone(),
    );
    same(api("AnyShape.init(_:)", json!({"shape": shape})), soft());
}

#[test]
fn a_shape_that_is_not_known_says_so() {
    for row14 in list(
        &json!([["View.clipShape(_:style:)", {}], ["View.background(_:in:fillStyle:)", {"style": v(json!([255, 0, 0, 255]))}]]),
    ) {
        let made15 = converted(
            &row14[0],
            with(
                row14[1].clone(),
                json!({"shape": api("SomeShape.init()", undef())}),
            ),
            undef(),
        );
        says(
            &made15["unresolvedStyle"][0]["reason"],
            &["Unknown SDK value SwiftUICore.SomeShape"],
        );
    }
}

#[test]
fn two_shapes_combine_in_one_path_or_in_two_clips_for_what_both_cover() {
    let area = json!({"width": 100, "height": 60});
    let left = on(
        rectangle(),
        "Shape.size(width:height:)",
        json!({"width": dp(60), "height": dp(60)}),
    );
    let clips = |name: V, other: V, more: V| {
        style_of(converted("View.clipShape(_:style:)", json!({"shape": on(&left, format!("Shape.{}(_:eoFill:)", say(&name)), with(json!({"other": other}), more.clone()))}), json!({"size": area})), "clipShape")["clips"].clone()
    };
    same!(size(&clips(json!("intersection"), circle(), undef())), 2);
    let made16 = clips(json!("union"), circle(), undef());
    assert!(!known(&made16[0]["shape"]["boxPath"]["fillRule"]));
    same!(
        size(&keep(
            &made16[0]["shape"]["boxPath"]["segments"],
            |row17| row17["kind"] == "move"
        )),
        2
    );
    let made18 = clips(json!("symmetricDifference"), circle(), undef());
    same!(made18[0]["shape"]["boxPath"]["fillRule"], "evenodd");
    // A path that runs the other way round is turned, so that nothing cancels out.
    fn line(x: impl Js, y: impl Js) -> V {
        json!({"op": "lineTo", "x": x, "y": y})
    }
    fn given(points: impl Js) -> V {
        let points = json!(points);
        api(
            "Path.path(in:)",
            json!({"path": v(json!({"segments": cat(&[json!([with(json!({"op": "moveTo"}), points[0].clone())]), each_of(&slice(&points, 1, None), |row19| line(&row19["x"], &row19["y"])), json!([{"op": "close"}])])}))}),
        )
    }
    let corners =
        json!([{"x": 40, "y": 0}, {"x": 40, "y": 60}, {"x": 100, "y": 60}, {"x": 100, "y": 0}]);
    let turn = |points: V| {
        let segments = percent(
            &clips(json!("union"), given(&points), undef())[0]["shape"]["boxPath"]["segments"],
            100,
            60,
        );
        each_of(&subpaths(&segments), |row20| {
            let points = cat(&[json!([row20["start"]]), row20["parts"].clone()]);
            let all = list(&points);
            let sum: f64 = (0..all.len())
                .map(|at| {
                    let (one, next) = (&all[at], &all[(at + 1) % all.len()]);
                    num(&one["x"]) * num(&next["y"]) - num(&next["x"]) * num(&one["y"])
                })
                .sum();
            json!(sign(sum))
        })
    };
    same!(
        json!([
            turn(corners.clone()),
            turn(json!([corners[3], corners[2], corners[1], corners[0]]))
        ]),
        [[1, 1], [1, 1]]
    );
    let made21 = clips(json!("subtracting"), circle(), undef());
    same!(made21[1]["shape"]["boxPath"]["fillRule"], "evenodd");
    same!(
        size(&keep(
            &made21[1]["shape"]["boxPath"]["segments"],
            |row22| row22["kind"] == "move"
        )),
        2
    );
    // An outline that crosses itself has two sides, so side by side would say something else.
    let bow = given(json!([corners[0], corners[2], corners[1], corners[3]]));
    assert!(!known(&clips(json!("union"), bow.clone(), undef())));
    same!(
        clips(
            json!("intersection"),
            bow.clone(),
            json!({"eoFill": v(true)})
        )[1]["shape"]["boxPath"]["fillRule"],
        "evenodd"
    );
}

/// ImageRenderer, macOS 26.5: `UnevenRoundedRectangle(topLeadingRadius: 30).offset(x: 20)` from
/// right to left is the whole picture mirrored, while `Rectangle().offset(x: 20)` moves right.
#[test]
fn a_shape_with_a_leading_side_is_mirrored_as_a_whole() {
    fn box_(self_: impl Js, direction: impl Js) -> V {
        let lines = lines_of(drawn_path(&self_, undef(), json!({"direction": direction})));
        let across = || lines.iter().flatten().map(|point| point[0]);
        let ends = [
            across().fold(f64::INFINITY, f64::min),
            across().fold(f64::NEG_INFINITY, f64::max),
        ];
        json!(ends.map(|x| (x + 0.5).floor()))
    }
    let made25 = each_of(&json!([rectangle(), uneven()]), |shape| {
        on(&shape, "Shape.offset(x:y:)", json!({"x": dp(20)}))
    });
    same!(
        json!([box_(&made25[0], "ltr"), box_(&made25[0], "rtl")]),
        [[20, 120], [20, 120]]
    );
    same!(
        json!([box_(&made25[1], "ltr"), box_(&made25[1], "rtl")]),
        [[20, 120], [-20, 80]]
    );
    assert!(!known(&drawn_path(&made25[1], undef(), undef())));
}

#[test]
fn a_path_that_the_code_of_the_app_returned_is_drawn_as_it_is() {
    let line = v(
        json!({"segments": [{"op": "moveTo", "x": 10, "y": 10}, {"op": "lineTo", "x": 60, "y": 10}]}),
    );
    same!(drawn_path(api("Shape.path(in:)", json!({"path": line})), undef(), undef()), [{"kind": "move", "x": 10, "y": 10}, {"kind": "line", "x": 60, "y": 10}]);
}

#[test]
fn a_trimmed_shape_is_the_part_of_its_path_between_two_shares_of_its() {
    let half = drawn_path(
        on(
            rectangle(),
            "Shape.trim(from:to:)",
            json!({"startFraction": v(0), "endFraction": v(0.5)}),
        ),
        undef(),
        undef(),
    );
    same!(
        each_of(&half, |row26| json!([row26["x"], row26["y"]])),
        [[0, 0], [100, 0], [100, 60]]
    );
}

/// ImageRenderer, macOS 26.5: `.buttonBorder` clips to a capsule by itself and in a button, and to
/// the shape that `buttonBorderShape(_:)` sets around it.
#[test]
fn the_border_shape_of_a_button_comes_from_around_it() {
    fn clip(button_border_shape: impl Js) -> V {
        converted(
            "View.clipShape(_:style:)",
            json!({"shape": v(json!({"api": "SwiftUI.Shape.buttonBorder"}))}),
            json!({"environment": {"buttonBorderShape": button_border_shape}}),
        )
    }
    same!(style_of(clip(NULL), "borderTopLeftRadius")["value"], 9999);
    same!(
        style_of(clip(&rounded(8, undef())["value"]), "borderTopLeftRadius")["value"],
        8
    );
    says(
        &clip(undef())["unresolvedStyle"][0]["reason"],
        &["buttonBorderShape"],
    );
    // `ButtonBorderShape.roundedRectangle` has corners of 7 points on macOS at every control size.
    let shape = v(json!({"api": "SwiftUI.ButtonBorderShape.roundedRectangle"}));
    let made = convert_element(
        json!([{"platform": "macOS", "path": format!("{S}View.clipShape(_:style:)"), "value": {"shape": shape}, "from": from()}]),
    );
    same!(style_of(&made, "borderTopLeftRadius")["value"], 7);
}

/// ImageRenderer, macOS 26.5: the same pictures as `RoundedRectangle(cornerRadius: radius - distance)`
/// for the smallest distance to the container's edges, and as `Rectangle` without a container shape.
#[test]
fn a_container_relative_shape_follows_the_shape_of_its_container() {
    fn radius(container_shape: impl Js) -> V {
        let made = converted(
            "View.clipShape(_:style:)",
            json!({"shape": api("ContainerRelativeShape.init()", undef())}),
            json!({"environment": {"containerShape": container_shape}}),
        );
        or(
            &style_of(&made, "borderTopLeftRadius")["value"],
            &made["unresolvedStyle"][0]["reason"],
        )
        .clone()
    }
    same!(
        radius(json!({"cornerRadius": dp(24), "distance": dp(5)})),
        19
    );
    same!(
        radius(json!({"cornerRadius": dp(24), "distance": dp(30)})),
        0
    );
    same!(radius(NULL), 0);
    says(&radius(undef()), &["containerShape"]);
}

/// The SDK probe in .github/pr-evidence/apple-path-inputs uses these same
/// arguments. A call contributes both declarations at the call site.
#[test]
fn a_bezier_dash_changes_both_properties_in_source_order_and_an() {
    for row27 in list(&json!([
        ["macOS", "AppKit.NSBezierPath."],
        ["iOS", "UIKit.UIBezierPath."]
    ])) {
        let call = |pattern: V, count: V, phase: V, text: V| json!({"platform": row27[0], "path": format!("{}setLineDash(_:count:phase:)", say(&row27[1])), "value": {"pattern": dp(&pattern), "count": v(&count), "phase": dp(&phase)}, "from": with(from(), json!({"text": text}))});
        let first = call(json!([3, 4, 9]), json!(2), json!(6), json!("prefix"));
        let second = call(json!([2, 5, 3]), json!(3), json!(-1), json!("odd"));
        let off = call(json!([]), json!(0), json!(0), json!("clear"));
        let width = with(
            with(
                json!({"platform": row27[0], "path": format!("{}lineWidth", say(&row27[1]))}),
                dp(3),
            ),
            json!({"from": from()}),
        );
        let cases = json!([
            [[first, width, second], second, [2, 5, 3], -1],
            [[second, width, first], first, [3, 4], 6],
            [[first, width, off], off, [], 0],
            [[first, width], first, [3, 4], 6]
        ]);
        for row28 in list(&cases) {
            let converted = convert_element(&row28[0]);
            same!(converted["unresolvedStyle"], []);
            let last = |name: V| {
                find_last(&converted["style"], |row29| {
                    equal(&row29["property"], &name)
                })
            };
            let array = last(json!("strokeDashArray"));
            same!(array["from"]["text"], row28[1]["from"]["text"]);
            same!(
                last(json!("strokeDashOffset"))["from"]["text"],
                row28[1]["from"]["text"]
            );
            same!(last(json!("strokeDashOffset"))["value"]["value"], row28[3]);
            same!(last(json!("strokeWidth"))["value"]["value"], 3);
            if truthy(&json!(size(&row28[2]))) {
                same!(array["value"]["dashes"], each_of(&row28[2], |v| dp(v)));
            } else {
                same!(array["value"], {"kind": "keyword", "value": "none"});
            }
        }
        let writes = convert_native_styles(json!([first, second]));
        same!(size(&writes), 4);
        for (index, write) in list(&writes).iter().enumerate() {
            let index = index as f64;
            same!(
                write["style"]["from"],
                (if index < 2. {
                    first["from"].clone()
                } else {
                    second["from"].clone()
                })
            );
        }
        same!(
            each_of(&convert_element(json!([width]))["style"], |s| s["property"]
                .clone()),
            ["strokeWidth"]
        );
        for mut bad in [
            call(json!([3]), json!(2), json!(1), json!("short")),
            call(json!([1, -1]), json!(2), json!(0), json!("negative")),
            call(json!([1]), json!(1), json!(0), json!("missing")),
        ] {
            if bad["from"]["text"] == "missing" {
                bad["value"] = without(&bad["value"], &["phase"]);
            }
            let result = convert_element(json!([bad]));
            assert!(truthy(&json!(size(&result["unresolvedStyle"]))));
            assert!(
                list(&result["style"])
                    .iter()
                    .all(|row30| row30["value"]["kind"] == "unresolved")
            );
        }
    }
}

#[test]
fn trim_fractions_and_a_concrete_path_have_independent_provenance_and() {
    let shape = json!({"platform": "iOS", "path": format!("{S}Path.init(ellipseIn:)"), "value": {"rect": v(json!({"x": 3, "y": 4, "width": 40, "height": 32}))}, "from": from()});
    let trim = json!({"platform": "iOS", "path": format!("{S}Path.trimmedPath(from:to:)"), "value": {"from": v(0.25), "to": v(0.75)}, "from": with(from(), json!({"text": "trim"}))});
    for facts in list(&json!([[shape, trim], [trim, shape]])) {
        let result = convert_element(&facts);
        same!(result["unresolvedStyle"], []);
        same!(style_of(&result, "pathTrimStart")["value"], 0.25);
        same!(style_of(&result, "pathTrimEnd")["value"], 0.75);
        same!(
            style_of(&result, "pathData")["clips"][0]["shape"]["path"]["segments"][0]["x"],
            43
        );
        for style in list(&result["style"]) {
            same!(
                style["from"]["text"],
                (if style["property"] == "pathData" {
                    "test"
                } else {
                    "trim"
                })
            );
        }
    }
    same!(
        each_of(&convert_element(json!([shape]))["style"], |s| s["property"]
            .clone()),
        ["pathData"]
    );
    for value in list(&json!([{}, {"from": v(0.2)}, {"to": v(0.7)}, {"from": dp(0), "to": v(1)}])) {
        assert!(truthy(&json!(size(
            &convert_element(json!([with(trim.clone(), json!({"value": value}))]))["unresolvedStyle"]
        ))));
    }
}

#[test]
fn an_appkit_path_needs_a_known_axis_and_keeps_the_sdk_winding_and() {
    fn fact(name: impl Js, value: impl Js) -> V {
        let name = json!(name);
        json!({"platform": "macOS", "path": format!("AppKit.NSBezierPath.{}", say(&name)), "value": value, "from": from()})
    }
    let path = fact(
        "init(rect:)",
        json!({"rect": v(json!({"x": 3, "y": 4, "width": 40, "height": 32}))}),
    );
    assert!(truthy(&json!(size(
        &convert_element(json!([path]))["unresolvedStyle"]
    ))));
    fn key(name: impl Js) -> V {
        let name = json!(name);
        json!({"api": format!("AppKit.NSBezierPath.{}", say(&name))})
    }
    let result = convert_element(json!([
        with(path.clone(), json!({"yAxis": "down"})),
        fact("windingRule", key("WindingRule.evenOdd")),
        fact("lineJoinStyle", key("LineJoinStyle.bevel")),
        fact("lineCapStyle", key("LineCapStyle.square")),
        fact("miterLimit", 6)
    ]));
    same!(result["unresolvedStyle"], []);
    same!(style_of(&result, "fillRule")["value"], "evenodd");
    same!(style_of(&result, "strokeLineCap")["value"], "square");
    same!(style_of(&result, "strokeLineJoin")["value"], "bevel");
    same!(style_of(&result, "strokeMiterlimit")["value"], 6);
    same!(
        size(&style_of(&result, "pathData")["clips"][0]["shape"]["path"]["segments"]),
        5
    );
}

fn context_call(platform: impl Js, filter: impl Js, extra: impl Js) -> V {
    let extra = preset(extra, json!({}));
    json!({"platform": platform, "path": format!("{S}GraphicsContext.addFilter(_:options:)"), "value": with(json!({"filter": filter}), extra.clone()), "from": with(from(), json!({"text": "context.addFilter"}))})
}
#[test]
fn a_context_filter_belongs_to_its_drawing_call_with_the_same_meaning() {
    for row31 in list(&json!([
        ["iOS", "GraphicsContext.Filter."],
        ["macOS", "GraphicsContext."]
    ])) {
        let opacity = json!({"platform": row31[0], "path": format!("{S}GraphicsContext.opacity"), "value": 0.75, "from": from()});
        for row32 in list(
            &json!([["alphaThreshold(min:max:color:)", {"min": v(0.25)}, [{"kind": "alphaThreshold", "min": 0.25, "max": 1, "color": "#000000ff"}]], ["contrast(_:)", {"amount": v(1.25)}, [{"kind": "contrast", "amount": 1.25}]], ["saturation(_:)", {"amount": v(1.25)}, [{"kind": "saturate", "amount": 1.25}]], ["brightness(_:)", {"amount": v(-0.25)}, [{"kind": "brightness", "amount": 0.666667}, {"kind": "contrast", "amount": 1.5}]], ["grayscale(_:)", {"amount": v(0.25)}, [{"kind": "grayscale", "amount": 0.25}]], ["colorInvert(_:)", {}, [{"kind": "invert", "amount": 1}]], ["hueRotation(_:)", {"angle": degrees(-15)}, [{"kind": "hueRotate", "degrees": -15}]], ["blur(radius:options:)", {"radius": dp(3), "options": v(json!([]))}, [{"kind": "blur", "radius": dp(3)}]]]),
        ) {
            let filter = api(format!("{}{}", say(&row31[1]), say(&row32[0])), &row32[1]);
            for supplied in list(&json!([{}, {"options": v(json!([]))}])) {
                let owner = context_call(&row31[0], &filter, &supplied);
                let result = convert_element(json!([opacity, owner]));
                same!(result["unresolvedStyle"], []);
                same!(style_of(&result, "filter"), {"kind": "filters", "operations": row32[2]});
                same!(
                    find(&result["style"], |s| s["property"] == "filter")["from"]["text"],
                    owner["from"]["text"]
                );
                same!(
                    style_of(&result, "opacity"),
                    style_of(convert_element(json!([opacity])), "opacity")
                );
            }
            let detached = json!({"platform": row31[0], "path": format!("{S}{}{}", say(&row31[1]), say(&row32[0])), "value": row32[1], "from": from()});
            assert!(!known(
                &style_of(convert_element(json!([opacity, detached])), "filter")["operations"]
            ));
        }
        assert!(!known(&style_of(
            convert_element(json!([opacity])),
            "filter"
        )));
    }
}

/// Context filters run last-added first. Until a single declaration can
/// represent the stack, keep both sources unresolved in either order.
#[test]
fn repeated_addfilter_calls_cannot_overwrite_one_another() {
    fn call(name: impl Js) -> V {
        let name = json!(name);
        with(
            context_call(
                "iOS",
                api(
                    format!("GraphicsContext.Filter.{}(_:)", say(&name)),
                    json!({"amount": v(0.3)}),
                ),
                undef(),
            ),
            json!({"from": with(from(), json!({"text": name}))}),
        )
    }
    let a = call("contrast");
    let b = call("brightness");
    for facts in list(&json!([[a, b], [b, a]])) {
        let result = convert_element(&facts);
        same!(size(&result["style"]), 0);
        same!(
            each_of(&result["unresolvedStyle"], |s| s["text"].clone()),
            each_of(&facts, |f| f["from"]["text"].clone())
        );
        same!(
            style_of(convert_element(slice(&facts, 1, None)), "filter")["kind"],
            "filters"
        );
    }
}

#[test]
fn context_options_filter_options_and_constructor_identity_cannot_be() {
    fn make(name: impl Js, args: impl Js) -> V {
        let name = json!(name);
        api(format!("GraphicsContext.Filter.{}", say(&name)), &args)
    }
    fn cast(extra: impl Js) -> V {
        let extra = json!(extra);
        make(
            "shadow(color:radius:x:y:blendMode:options:)",
            with(
                json!({"color": v(json!([20, 30, 40, 128])), "radius": dp(3), "y": dp(-2)}),
                extra.clone(),
            ),
        )
    }
    let good = cast(
        json!({"blendMode": api("GraphicsContext.BlendMode.normal", undef()), "options": v(json!([]))}),
    );
    fn owner(filter: impl Js, extra: impl Js) -> V {
        context_call("iOS", &filter, &extra)
    }
    let result = convert_element(json!([owner(&good, undef())]));
    same!(result["unresolvedStyle"], []);
    same!(style_of(&result, "filter")["operations"], [{"kind": "dropShadow", "x": dp(0), "y": dp(-2), "blur": dp(6), "color": "#141e2880"}]);
    for invalid in list(&json!([
        with(owner(&good, undef()), json!({"value": {}})),
        owner(&good, json!({"options": v(json!(["linearColor"]))})),
        owner(&good, json!({"options": dp(json!([]))})),
        owner(&good, json!({"options": v(NULL)})),
        owner(&good, json!({"extra": v(true)})),
        owner(
            v(json!({"amount": v(0.25), "sdkType": "contextContrast"})),
            undef()
        ),
        owner(v(json!({"amount": v(0.25)})), undef()),
        owner(api("Angle.degrees(_:)", json!({"degrees": v(45)})), undef()),
        owner(make("contrast(_:)", json!({})), undef()),
        owner(make("contrast(_:)", json!({"amount": dp(1)})), undef()),
        owner(make("grayscale(_:)", json!({"amount": v(1.01)})), undef()),
        owner(
            make(
                "blur(radius:options:)",
                json!({"radius": dp(2), "options": v(json!(["opaque"]))})
            ),
            undef()
        ),
        owner(cast(json!({"options": v(json!(["shadowAbove"]))})), undef()),
        owner(
            cast(json!({"blendMode": api("GraphicsContext.BlendMode.multiply", undef())})),
            undef()
        )
    ])) {
        let rejected = convert_element(json!([invalid]));
        assert!(
            truthy(&json!(size(&rejected["unresolvedStyle"]))),
            "{}",
            invalid.clone().to_string()
        );
        assert!(!known(&style_of(&rejected, "filter")["operations"]));
    }
}

#[test]
fn appkit_context_assignments_retain_independent_sources_and() {
    fn set(name: impl Js, value: impl Js) -> V {
        let name = json!(name);
        let value = json!(value);
        json!({"platform": "macOS", "path": format!("AppKit.NSGraphicsContext.{}", say(&name)), "value": {"api": format!("AppKit.{}", say(&value))}, "from": with(from(), json!({"text": name}))})
    }
    let composite = set("compositingOperation", "NSCompositingOperation.sourceAtop");
    let sampling = set("imageInterpolation", "NSImageInterpolation.high");
    for row33 in list(&json!([
        [composite, "blendMode", "source-atop", sampling],
        [sampling, "imageSampling", "high-quality", composite]
    ])) {
        let result = convert_element(json!([row33[3], row33[0]]));
        same!(result["unresolvedStyle"], []);
        same!(style_of(&result, &row33[1]), {"kind": "keyword", "value": row33[2]});
        same!(
            find(&result["style"], |s| equal(&s["property"], &row33[1]))["from"]["text"],
            row33[0]["from"]["text"]
        );
        assert!(!known(&style_of(
            convert_element(json!([row33[3]])),
            &row33[1]
        )));
        for bad in list(
            &json!([row33[3]["value"], {"api": format!("{}Unknown", say(&row33[0]["value"]["api"]))}, 123, null]),
        ) {
            let rejected = convert_element(json!([with(row33[0].clone(), json!({"value": bad}))]));
            assert!(truthy(&json!(size(&rejected["unresolvedStyle"]))));
            assert!(!equal(
                &style_of(&rejected, &row33[1])["kind"],
                &json!("keyword")
            ));
        }
    }
}
