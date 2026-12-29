//! Compose `PolygonShape` values convert where the API reference fixes their outline.
use super::*;

fn from() -> V {
    json!({"syntax": "inline", "text": "test", "location": {"file": "test", "line": 1, "column": 1, "start": 0, "end": 4}})
}
const S: &str = "androidx.compose.foundation.shape.";
fn api(path: impl Js, args: impl Js) -> V {
    let path = json!(path);
    let args = json!(args);
    with(
        json!({"api": format!("{S}{}", say(&path))}),
        (if truthy(&args) {
            json!({"args": args})
        } else {
            json!({})
        }),
    )
}
fn dp(value: impl Js) -> V {
    json!({"value": value, "unit": "dp"})
}
fn clipped(shape: impl Js, direction: impl Js, size: impl Js) -> V {
    let direction = preset(direction, "ltr");
    let size = json!(size);
    convert_in_theme(
        json!([with(
            json!({"platform": "Compose", "path": "androidx.compose.ui.draw.ClipKt.clip", "value": {"shape": shape}, "from": from(), "direction": direction}),
            (if truthy(&size) {
                json!({"size": size})
            } else {
                json!({})
            })
        )]),
        "Compose",
        "light",
    )
}
fn clip(result: impl Js) -> V {
    let result = json!(result);
    find_last(&result["style"], |item| item["property"] == "clipShape")["value"].clone()
}
fn reasons(result: impl Js) -> V {
    let result = json!(result);
    each_of(&result["unresolvedStyle"], |item| item["reason"].clone())
}
fn round(corners: impl Js) -> V {
    let corners = json!(corners);
    json!({"kind": "clipShape", "clips": [{"shape": {"inset": {"top": dp(0), "right": dp(0), "bottom": dp(0), "left": dp(0), "round": object(&each_of(&pairs(&corners), |row| json!([row[0], {"x": row[1], "y": row[1]}])))}}}]})
}
fn rounding(radius: impl Js, smoothing: impl Js) -> V {
    let smoothing = json!(smoothing);
    api(
        "CornerRounding.Companion.dp",
        with(
            json!({"radius": dp(&radius)}),
            (if truthy(&smoothing) {
                json!({"smoothing": {"value": smoothing}})
            } else {
                json!({})
            }),
        ),
    )
}
fn unrounded() -> V {
    api("CornerRounding.Companion.Unrounded", undef())
}
#[test]
fn a_polygonshape_rectangle_rounds_its_corners_with_circular_arcs() {
    // `rectangle(rounding)` fills the bounds with one rounding on every corner.
    same!(
        clip(clipped(
            api(
                "PolygonShape.Companion.rectangle",
                json!({"rounding": rounding(8, undef())})
            ),
            undef(),
            undef()
        )),
        round(
            json!({"topLeft": dp(8), "topRight": dp(8), "bottomRight": dp(8), "bottomLeft": dp(8)})
        )
    );
    // Start and end corners mirror in a right-to-left layout; unnamed corners are unrounded.
    let start = api(
        "PolygonShape.Companion.rectangle",
        json!({"topStartRounding": rounding(12, undef())}),
    );
    same!(
        clip(clipped(&start, "rtl", undef())),
        round(
            json!({"topLeft": dp(0), "topRight": dp(12), "bottomRight": dp(0), "bottomLeft": dp(0)})
        )
    );
    // Absolute corners do not mirror.
    let left = api(
        "PolygonShape.Companion.absoluteRectangle",
        json!({"topLeftRounding": rounding(6, undef())}),
    );
    same!(
        clip(clipped(&left, "rtl", undef())),
        round(
            json!({"topLeft": dp(6), "topRight": dp(0), "bottomRight": dp(0), "bottomLeft": dp(0)})
        )
    );
    // Unrounded corners only clip to the bounds.
    same!(
        clip(clipped(
            api(
                "PolygonShape.Companion.rectangle",
                json!({"rounding": unrounded()})
            ),
            undef(),
            undef()
        )),
        round(
            json!({"topLeft": dp(0), "topRight": dp(0), "bottomRight": dp(0), "bottomLeft": dp(0)})
        )
    );
}

#[test]
fn a_polygonshape_pill_rounds_the_shorter_sides_completely() {
    let full = json!({"value": 9999, "unit": "dp"});
    same!(
        clip(clipped(
            api("PolygonShape.Companion.pill", undef()),
            undef(),
            undef()
        )),
        round(json!({"topLeft": full, "topRight": full, "bottomRight": full, "bottomLeft": full}))
    );
}

#[test]
fn literal_polygon_vertices_clip_in_layout_pixels() {
    fn px(value: impl Js) -> V {
        json!({"value": value, "unit": "px"})
    }
    let vertices = json!({"value": [{"x": 0, "y": 0}, {"x": 40, "y": 0}, {"x": 20, "y": 30}]});
    let shape = api(
        "PolygonShapeKt.PolygonShape",
        json!({"builder": api("PolygonShapeScope.polygon", json!({"vertices": vertices}))}),
    );
    same!(clip(clipped(&shape, undef(), undef())), {"kind": "clipShape", "clips": [{"shape": {"polygon": {"points": [{"x": px(0), "y": px(0)}, {"x": px(40), "y": px(0)}, {"x": px(20), "y": px(30)}]}}}]});
}

#[test]
fn smoothed_polygon_corners_stay_unresolved() {
    // Smoothing adds Bézier flanking curves that no model shape holds.
    let smooth = clipped(
        api(
            "PolygonShape.Companion.rectangle",
            json!({"rounding": rounding(8, 0.5)}),
        ),
        undef(),
        undef(),
    );
    assert!(!known(&clip(&smooth)));
    same!(size(&reasons(&smooth)), 1);
    let pill = clipped(
        api(
            "PolygonShape.Companion.pill",
            json!({"smoothing": {"value": 0.3}}),
        ),
        undef(),
        undef(),
    );
    assert!(!known(&clip(&pill)));
}

fn square() -> V {
    json!({"value": each_of(&json!([[0, 0], [40, 0], [40, 20], [0, 20]]), |row2| json!({"x": row2[0], "y": row2[1]}))})
}
fn polygon_clip(args: impl Js) -> V {
    let args = json!(args);
    clip(clipped(
        api(
            "PolygonShapeKt.PolygonShape",
            json!({"builder": api("PolygonShapeScope.polygon", with(json!({"vertices": square()}), args.clone()))}),
        ),
        undef(),
        undef(),
    ))
}
fn corners(value: impl Js) -> V {
    let value = json!(value);
    each_of(&value["clips"][0]["shape"]["path"]["segments"], |row3| {
        cat(&[
            json!([row3["kind"]]),
            (if row3["kind"] == "close" {
                json!([])
            } else {
                each_of(&json!([row3["x"], row3["y"]]), |n| {
                    json!((num(n) * 1000.).round() / 1000. + 0.)
                })
            }),
        ])
    })
}
#[test]
fn round_polygon_vertices_are_arcs_that_touch_both_sides() {
    same!(
        corners(polygon_clip(json!({"rounding": rounding(4, undef())}))),
        [
            ["move", 0, 4],
            ["cubic", 4, 0],
            ["line", 36, 0],
            ["cubic", 40, 4],
            ["line", 40, 16],
            ["cubic", 36, 20],
            ["line", 4, 20],
            ["cubic", 0, 16],
            ["close"]
        ]
    );
    let own =
        json!({"value": [rounding(4, undef()), unrounded(), unrounded(), rounding(16, undef())]});
    same!(
        slice(
            &corners(polygon_clip(json!({"perVertexRounding": own}))),
            0,
            Some(3)
        ),
        [["move", 0, 4], ["cubic", 4, 0], ["line", 40, 0]]
    );
    // Two arcs that together are longer than the side share it.
    same!(
        slice(
            &corners(polygon_clip(json!({"rounding": rounding(11, undef())}))),
            0,
            Some(3)
        ),
        [["move", 0, 10], ["cubic", 10, 0], ["line", 30, 0]]
    );
    // A list for other vertices stays open.
    assert!(!known(&polygon_clip(
        json!({"perVertexRounding": {"value": [rounding(4, undef())]}})
    )));
    assert!(!known(&polygon_clip(json!({"rounding": rounding(4, 0.5)}))));
}

/// ---- The outlines of the library itself, fixtures/compose-polygons.json ----
fn polygons() -> &'static V {
    &read("fixtures/compose-polygons.json")["polygons"]
}
fn share(value: impl Js, smoothing: impl Js) -> V {
    let smoothing = json!(smoothing);
    api(
        "CornerRounding.Companion.fraction",
        with(
            json!({"fraction": {"value": value}}),
            (if truthy(&smoothing) {
                json!({"smoothing": {"value": smoothing}})
            } else {
                json!({})
            }),
        ),
    )
}
fn call(name: impl Js, args: impl Js) -> V {
    let name = json!(name);
    let args = json!(args);
    api(
        format!("PolygonShape.Companion.{}", say(&name)),
        object(&each_of(&pairs(&args), |row5| {
            json!([
                row5[0],
                (if row5[1].is_number() {
                    json!({"value": row5[1]})
                } else {
                    row5[1].clone()
                })
            ])
        })),
    )
}
fn step(name: impl Js, args: impl Js) -> V {
    let name = json!(name);
    let args = preset(args, json!({}));
    api(format!("PolygonShapeTransformScope.{}", say(&name)), &args)
}
fn changed(shape: impl Js, block: impl Js) -> V {
    api(
        "PolygonShape.transform",
        json!({"receiver": shape, "block": {"value": block}}),
    )
}
fn five() -> V {
    call("regularPolygon", json!({"numVertices": 5}))
}
fn star() -> V {
    call(
        "star",
        json!({"numPoints": 5, "innerRadiusRatio": 0.6, "outerRounding": share(0.2, undef())}),
    )
}
fn material(name: impl Js, start_angle: impl Js) -> V {
    let name = json!(name);
    let start_angle = json!(start_angle);
    json!({"api": "androidx.compose.material3.MaterialShapesKt.toShape", "args": with(json!({"receiver": {"api": format!("androidx.compose.material3.MaterialShapes.Companion.{}", say(&name))}}), (if truthy(&start_angle) { json!({"startAngle": {"value": start_angle}}) } else { json!({}) }))})
}
fn both(value: impl Js) -> V {
    let value = json!(value);
    json!({"value": {"x": value[0], "y": value[1]}})
}
fn shapes() -> V {
    json!({"circle": call("circle", json!({})), "regularPolygon 5": five(), "regularPolygon 6 fraction 0.2": call("regularPolygon", json!({"numVertices": 6, "rounding": share(0.2, undef())})), "regularPolygon 3 dp 8": call("regularPolygon", json!({"numVertices": 3, "rounding": rounding(8, undef())})), "regularPolygon 4 dp 200": call("regularPolygon", json!({"numVertices": 4, "rounding": rounding(200, undef())})), "star 5": call("star", json!({"numPoints": 5})), "star 5 0.6 fraction 0.2": star(), "star 8 0.8 fraction 0.2 dp 4": call("star", json!({"numPoints": 8, "innerRadiusRatio": 0.8, "outerRounding": share(0.2, undef()), "innerRounding": rounding(4, undef())})), "pillStar 6": call("pillStar", json!({"numPoints": 6})), "pillStar 8 0.7 0.5 0 fraction 0.1": call("pillStar", json!({"numPoints": 8, "innerRadiusRatio": 0.7, "outerRounding": share(0.1, undef())})), "pillStar 5 0.5 0.2 0.05": call("pillStar", json!({"numPoints": 5, "vertexSpacing": 0.2, "startLocation": 0.05})), "regularPolygon 5 translate then scale": changed(five(), json!([step("translate", json!({"x": {"value": 10}, "y": {"value": 0}})), step("scale", json!({"scaleX": {"value": 0.5}, "scaleY": {"value": 0.5}}))])), "regularPolygon 5 rotate 30": changed(five(), json!([step("rotate", json!({"degrees": {"value": 30}}))])), "regularPolygon 5 scale 0.5 2": changed(five(), json!([step("scale", json!({"scaleX": {"value": 0.5}, "scaleY": {"value": 2}}))])), "regularPolygon 5 scale 0.5 0.5 pivot 10 20": changed(five(), json!([step("scale", json!({"scaleX": {"value": 0.5}, "scaleY": {"value": 0.5}, "pivot": both(json!([10, 20]))}))])), "regularPolygon 5 scaleToFit": changed(five(), json!([step("scaleToFit", undef())])), "regularPolygon 5 scaleToFit Crop TopStart": changed(five(), json!([step("scaleToFit", json!({"contentScale": {"api": "androidx.compose.ui.layout.ContentScale.Companion.Crop"}, "alignment": {"api": "androidx.compose.ui.Alignment.Companion.TopStart"}}))])), "regularPolygon 5 scaleToFit FillBounds": changed(five(), json!([step("scaleToFit", json!({"contentScale": {"api": "androidx.compose.ui.layout.ContentScale.Companion.FillBounds"}}))])), "star 5 0.6 fraction 0.2 scaleToFit": changed(star(), json!([step("scaleToFit", undef())])), "Arrow toShape": material("Arrow", undef()), "Arrow toShape 90": material("Arrow", 90), "Arrow toShape 30": material("Arrow", 30), "Heart toShape 200": material("Heart", 200)})
}
/// Points along an outline of [x1, y1, x2, y2, x, y] curves and [x, y] lines.
fn along(segments: impl Js) -> Vec<[f64; 2]> {
    let segments = json!(segments);
    let mut points: Vec<[f64; 2]> = Vec::new();
    let [mut x, mut y] = [0., 0.];
    for numbers in list(&segments) {
        let all: Vec<f64> = list(numbers).iter().map(num).collect();
        let end = [all[all.len() - 2], all[all.len() - 1]];
        let [x1, y1, x2, y2] = match all[..] {
            [x1, y1, x2, y2, _, _] => [x1, y1, x2, y2],
            _ => [x, y, end[0], end[1]],
        };
        if points.is_empty() {
            points.push(end);
        } else {
            for step in 0..=64 {
                let t = f64::from(step) / 64.;
                let (a, b) = ((1. - t).powi(3), 3. * (1. - t).powi(2) * t);
                let (c, d) = (3. * (1. - t) * t * t, t.powi(3));
                points.push([
                    a * x + b * x1 + c * x2 + d * end[0],
                    a * y + b * y1 + c * y2 + d * end[1],
                ]);
            }
        }
        [x, y] = end;
    }
    points
}
/// How far the points of one outline lie from the other at most.
fn apart(one: &[[f64; 2]], other: &[[f64; 2]]) -> f64 {
    let nearest = |[x, y]: [f64; 2]| {
        let next = other.iter().cycle().skip(1);
        let gaps = other.iter().zip(next).map(|(&[ax, ay], &[bx, by])| {
            let [dx, dy] = [bx - ax, by - ay];
            let long = dx * dx + dy * dy;
            let share = ((x - ax) * dx + (y - ay) * dy) / if long == 0. { 1. } else { long };
            let t = share.clamp(0., 1.);
            (ax + t * dx - x).hypot(ay + t * dy - y)
        });
        gaps.fold(f64::INFINITY, f64::min)
    };
    one.iter().map(|&point| nearest(point)).fold(0., f64::max)
}
fn own_path(shape: &V, [width, height]: [f64; 2]) -> Vec<[f64; 2]> {
    if truthy(&shape["circle"]) {
        let radius = width.min(height) / 2.;
        let turns = (0..720).map(|at| f64::from(at) * PI / 360.);
        return turns
            .map(|turn| {
                let (down, across) = turn.sin_cos();
                [width / 2. + radius * across, height / 2. + radius * down]
            })
            .collect();
    }
    fn across(given14: impl Js, side: impl Js) -> V {
        let given14 = json!(given14);

        let side = json!(side);
        (if given14["unit"] == "percent" {
            json!((num(&given14["value"]) * num(&side)) / 100.)
        } else {
            given14["value"].clone()
        })
    }
    let names = json!([["x1", "y1"], ["x2", "y2"], ["x", "y"]]);
    along(each_of(
        &keep(&shape["boxPath"]["segments"], |row15| {
            row15["kind"] != "close"
        }),
        |segment| {
            flat(&each_of(
                &keep(&names, |row16| truthy(&segment[word(&row16[0])])),
                |row17| {
                    json!([
                        across(&segment[word(&row17[0])], width),
                        across(&segment[word(&row17[1])], height)
                    ])
                },
            ))
        },
    ))
}
#[test]
fn the_outline_of_name_is_that_of_the_library() {
    for row20 in list(&pairs(&shapes())) {
        for row21 in list(&pairs(&polygons()[word(&row20[0])])) {
            let (width, height) = row21[0]
                .as_str()
                .and_then(|size| size.split_once('x'))
                .expect("a size");
            let box_ = [width, height].map(|side| side.parse::<f64>().expect("a side"));
            let result = clipped(
                &row20[1],
                "ltr",
                json!({"width": box_[0], "height": box_[1]}),
            );
            let shape = clip(&result)["clips"][0]["shape"].clone();
            assert!(known(&shape), "{}: {}", say(&row20[0]), reasons(&result));
            let own = own_path(&shape, box_);
            let library = along(each_of(
                &keep(&row21[1], |segment| size(&segment) > 2.),
                |segment| {
                    slice(
                        &segment,
                        (num(&(if segment[0] == "Cubic" {
                            json!(-6)
                        } else {
                            json!(-2)
                        }))) as isize,
                        None,
                    )
                },
            ));
            let gaps = [apart(&own, &library), apart(&library, &own)];
            assert!(
                gaps.iter().all(|gap| *gap < 0.05),
                "{} {}: {gaps:?}",
                say(&row20[0]),
                say(&row21[0])
            );
        }
    }
}

#[test]
fn a_polygon_in_the_smaller_side_needs_the_laid_out_size() {
    assert!(!known(&clip(clipped(five(), undef(), undef()))));
    says(
        &reasons(clipped(five(), undef(), undef()))[0],
        &["the laid-out size"],
    );
}

#[test]
fn the_background_and_the_border_of_a_named_shape_follow_its_outline() {
    fn style(path: impl Js, value: impl Js, size: impl Js) -> V {
        let size = json!(size);
        let result = convert_in_theme(
            json!([with(
                json!({"platform": "Compose", "path": path, "value": value, "from": from(), "direction": "ltr"}),
                (if truthy(&size) {
                    json!({"size": size})
                } else {
                    json!({})
                })
            )]),
            "Compose",
            "light",
        );
        same!(result["unresolvedStyle"], []);
        result["style"].clone()
    }
    let color = json!({"value": [1, 2, 3, 255]});
    let background = style(
        "androidx.compose.foundation.BackgroundKt.background",
        json!({"color": color, "shape": material("Heart", undef())}),
        undef(),
    );
    same!(
        sorted(&each_of(&background, |row23| row23["property"].clone())),
        ["background", "boxShape"]
    );
    same!(
        size(
            &find(&background, |row24| row24["property"] == "boxShape")["value"]["clips"][0]["shape"]
                ["boxPath"]["segments"]
        ),
        14
    );
    let rounded = style(
        "androidx.compose.foundation.BackgroundKt.background",
        json!({"color": color, "shape": {"value": "CircleShape"}}),
        undef(),
    );
    assert!(
        list(&rounded)
            .iter()
            .all(|row25| row25["property"] != "boxShape")
    );
}
