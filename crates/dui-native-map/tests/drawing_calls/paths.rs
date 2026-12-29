//! Paths computed from other paths, and clips to the outside of one.
use super::*;

fn square() -> V {
    json!({"segments":[{"op":"addRect","rect":{"left":10,"top":20,"right":50,"bottom":40}}]})
}
fn oval() -> V {
    json!({"segments":[{"op":"addOval","rect":{"left":30,"top":10,"right":70,"bottom":50}}]})
}
fn combined(operation: &str) -> V {
    json!({"combine":{"operation":operation,"first":square(),"second":oval()}})
}
fn painted(path: V, more: V) -> Vec<V> {
    let mut paint = json!({"color":[255,0,0,255]});
    for (key, value) in more.as_object().expect("fields") {
        paint[key] = value.clone()
    }
    draw(
        &[canvas("drawPath", json!({"path":path,"paint":paint}))],
        [60., 60.],
    )
}
fn clip(value: V) -> Vec<V> {
    draw(&[canvas("clipPath", value)], [60., 60.])
}
/// The operations, a fill with its blend.
fn blends(commands: &[V]) -> Vec<String> {
    commands
        .iter()
        .map(|c| {
            let op = c["op"].as_str().expect("an operation");
            c["paint"]["blend"]
                .as_str()
                .filter(|_| op == "fill")
                .map_or(op.into(), |blend| format!("fill:{blend}"))
        })
        .collect()
}

#[test]
fn a_combination_is_painted_from_its_operands_in_a_layer() {
    // A difference fills the first operand and removes the second in a layer.
    assert_eq!(
        blends(&painted(combined("difference"), json!({}))),
        [
            "save",
            "beginLayer",
            "fill:source-over",
            "fill:destination-out",
            "endLayer",
            "restore"
        ]
    );
    // The layer carries the paint's alpha; the operands are painted opaque inside it.
    let half = painted(combined("intersect"), json!({"alpha":0.5}));
    assert_eq!(half[1]["opacity"], 0.5);
    assert_eq!(
        blends(&half)[2..4],
        ["fill:source-over", "fill:destination-in"]
    );
    assert_eq!(half[2]["paint"]["opacity"], 1.);
    // xor is both differences.
    let xor = blends(&painted(combined("xor"), json!({})));
    assert_eq!(
        xor.iter().filter(|o| *o == "fill:destination-out").count(),
        2
    );
    assert_eq!(
        reason(&painted(combined("union"), json!({"style":"stroke"}))),
        "the stroke of a boolean path combination is not modeled"
    );
}

#[test]
fn computed_outlines_are_stroked_reversed_trimmed_and_cut() {
    let stroke = json!({"path":square(),"stroke":{"strokeWidth":3,"cap":"round"}});
    let outline = painted(json!({"strokeOutline":stroke}), json!({}));
    assert_eq!(outline[0]["op"], "stroke");
    assert_eq!(outline[0]["stroke"]["width"], 3.);
    assert_eq!(outline[0]["stroke"]["cap"], "round");
    let line = json!({"style":"stroke","strokeWidth":1});
    let reversed = painted(json!({"reverse":square()}), line.clone());
    same(
        &reversed[0]["path"]["segments"][0],
        json!({"kind":"move","x":10,"y":40}),
    );
    let trimmed = painted(
        json!({"trim":{"path":square(),"from":0,"to":0.25}}),
        line.clone(),
    );
    same(
        &trimmed[0]["path"]["segments"],
        json!([{"kind":"move","x":10,"y":20},{"kind":"line","x":40,"y":20}]),
    );
    // The lines of a path inside another are its stroke clipped to it.
    let cut = json!({"lineClip":{"path":square(),"by":oval(),"inside":true}});
    assert_eq!(
        ops(&painted(cut, line)),
        ["save", "clip", "stroke", "restore"]
    );
}

#[test]
fn a_clip_to_an_intersection_is_two_clips_and_to_a_union_it_is_reported() {
    assert_eq!(
        ops(&clip(json!({"path":combined("intersect")}))),
        ["clip", "clip"]
    );
    assert_eq!(
        ops(&clip(json!({"path":combined("union")}))),
        ["unsupported"]
    );
}

/// How often a path of lines winds around a point (a ray to the right, y down).
fn winding(path: &V, [px, py]: [f64; 2]) -> i32 {
    let mut wind = 0;
    let mut edge = |[x0, y0]: [f64; 2], [x1, y1]: [f64; 2]| {
        let side = (x1 - x0) * (py - y0) - (px - x0) * (y1 - y0);
        if y0 <= py && y1 > py && side > 0. {
            wind += 1
        }
        if y0 > py && y1 <= py && side < 0. {
            wind -= 1
        }
    };
    let (mut start, mut last) = ([0.; 2], [0.; 2]);
    for s in array(&path["segments"]) {
        match s["kind"].as_str().expect("a kind") {
            "move" => {
                edge(last, start);
                start = point(s);
                last = start;
            }
            "line" => {
                edge(last, point(s));
                last = point(s);
            }
            "close" => {
                edge(last, start);
                last = start;
            }
            kind => panic!("{kind} is no line"),
        }
    }
    edge(last, start);
    wind
}
fn inside(clips: &[&V], at: [f64; 2]) -> bool {
    clips.iter().all(|clip| {
        let w = winding(&clip["path"], at);
        if clip["fillRule"] == "evenodd" {
            w % 2 != 0
        } else {
            w != 0
        }
    })
}
fn outside(more: &[V], data: &str, rule: &str, size: [f64; 2]) -> Vec<V> {
    let path = json!({"data":data,"fillType":rule});
    let clip = canvas("clipPath", json!({"path":path,"op":"difference"}));
    draw(&[more, &[clip]].concat(), size)
}

#[test]
fn an_inverse_clip_keeps_exactly_where_the_path_winds_0_times() {
    // Wound twice in its middle: (40, 40) is wound twice, (20, 20) once.
    let twice = "M10 10L70 10L70 70L10 70ZM30 30L50 30L50 50L30 50Z";
    let nonzero = outside(&[], twice, "nonzero", [100., 100.]);
    let clips = of(&nonzero, "clip");
    assert_eq!(clips.len(), nonzero.len());
    for (at, expected) in [
        ([5., 5.], true),
        ([95., 50.], true),
        ([20., 20.], false),
        ([40., 40.], false),
    ] {
        assert_eq!(inside(&clips, at), expected, "{at:?}")
    }
    let evenodd = outside(&[], twice, "evenodd", [100., 100.]);
    let clips = of(&evenodd, "clip");
    assert_eq!((evenodd.len(), clips.len()), (1, 1));
    assert!(inside(&clips, [40., 40.]));
    assert!(!inside(&clips, [20., 20.]));
}

#[test]
fn the_rectangle_covers_the_drawing_in_the_space_of_the_clip() {
    let moved = [
        canvas("translate", json!({"x":50,"y":0})),
        canvas("scale", json!({"x":2})),
    ];
    let commands = outside(&moved, "M0 0L10 0L10 10Z", "evenodd", [100., 100.]);
    // The drawing's corner (100, 100) is (25, 50) under the transform.
    let clips = of(&commands, "clip");
    assert_eq!(clips.len(), 1);
    assert!(inside(&clips, [24., 49.]));
    let flat = [canvas("scale", json!({"x":0}))];
    let commands = outside(&flat, "M0 0L1 0L1 1Z", "nonzero", [10., 10.]);
    assert_eq!(of(&commands, "clip").len(), 0);
    assert_eq!(
        of(&commands, "unsupported")[0]["reason"],
        "an inverse clip under a transform without an inverse"
    );
}

#[test]
fn the_outside_of_a_union_is_both_outsides_and_other_combinations_are_reported() {
    // A square winds at most 5 times, so its outside is 5 clips each way around.
    let square = json!({"data":"M0 0L1 0L1 1L0 1Z"});
    let combined = |operation| {
        clip(json!({"op":"difference",
            "path":{"combine":{"operation":operation,"first":square,"second":square}}}))
    };
    assert_eq!(ops(&combined("union")), ["clip"; 20]);
    assert_eq!(ops(&combined("xor")), ["unsupported"]);
}
