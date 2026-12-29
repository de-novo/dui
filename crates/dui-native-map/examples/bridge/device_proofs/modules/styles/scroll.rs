//! Flutter 3.50.4 wheel lenses and scrollbar thumbs, with every part and state.
use super::*;

pub(super) fn convert(facts: Vec<V>) -> V {
    call(
        "context-proof.convertCase",
        json!([{"platform":"Flutter","facts":facts}]),
    )
}
/// The value of one model property on the first row with this part.
pub(super) fn shown<'a>(rows: &'a V, key: &str, on: Option<&str>) -> Option<&'a V> {
    let row = rows.as_array().expect("rows").iter().find(|row| match on {
        Some(part) => row["on"] == part,
        None => absent(row, "on"),
    })?;
    let pair = items(row, "style").iter().find(|pair| pair[0] == key)?;
    pair[1].get("value").filter(|v| **v != undefined())
}
pub(super) fn open(rows: &V) -> bool {
    let rows = rows.as_array().expect("rows");
    rows.iter().any(|row| !items(row, "open").is_empty())
}
fn fact(owner: &str, member: &str, value: impl Into<V>) -> V {
    json!([format!("{owner}.{member}"), value.into()])
}
fn sized(owner: &str, member: &str, value: i32) -> V {
    json!([format!("{owner}.{member}"), value, {"unit":"dp"}])
}
const WHEELS: [&str; 3] = [
    "widgets.ListWheelScrollView",
    "widgets.ListWheelViewport",
    "rendering.RenderListWheelViewport",
];

#[test]
fn dimming_paints_the_wheel_center_through_the_magnifier_even_with_the_switch_off() {
    let mut checks = Checks::default();
    for kind in WHEELS {
        let magnification = fact(kind, "magnification", 1.6);
        let switch = |on: bool| fact(kind, "useMagnifier", on);
        let dim = |opacity: V| fact(kind, "overAndUnderCenterOpacity", opacity);
        for alpha in [json!(0), json!(0.5), json!(0.999)] {
            for facts in [
                vec![switch(false), dim(alpha.clone()), magnification.clone()],
                vec![magnification.clone(), dim(alpha.clone()), switch(false)],
                vec![dim(alpha.clone()), magnification.clone()],
            ] {
                let alpha = alpha.clone();
                checks.then(vec![convert(facts)], move |r| {
                    assert!(!open(&r[0]));
                    assert_eq!(shown(&r[0], "opacity", Some("offCenterItem")), Some(&alpha));
                    assert_eq!(
                        r[0][0]["style"],
                        json!([["lensMagnification",{"kind":"number","value":1.6}]])
                    );
                });
            }
        }
        checks.then(
            vec![
                convert(vec![switch(false), dim(json!(1))]),
                convert(vec![switch(false), dim(json!(1)), magnification.clone()]),
                convert(vec![magnification.clone()]),
                convert(vec![dim(json!(0.5))]),
                convert(vec![switch(true), dim(json!(1)), magnification.clone()]),
                convert(vec![dim(json!(0.5)), fact(kind, "magnification", 0)]),
            ],
            |r| {
                let lens = |row: &V| shown(row, "lensMagnification", None).cloned();
                assert_eq!(lens(&r[0]), Some(json!(1)));
                assert!(open(&r[1]));
                assert!(open(&r[2]));
                assert_eq!(lens(&r[3]), None);
                assert_eq!(lens(&r[4]), Some(json!(1.6)));
                assert!(open(&r[5]));
            },
        );
        for bad in [json!(-0.1), json!(1.01), V::Null, json!("0.5")] {
            checks.then(vec![convert(vec![magnification.clone(), dim(bad)])], |r| {
                assert!(open(&r[0]));
                assert_ne!(shown(&r[0], "lensMagnification", None), Some(&json!(1.6)));
            });
        }
    }
    let picker = "cupertino.CupertinoPicker";
    for more in [vec![], vec![fact(picker, "useMagnifier", false)]] {
        let facts = [vec![fact(picker, "magnification", 1.2)], more].concat();
        checks.then(vec![convert(facts)], |r| {
            assert_eq!(
                r[0],
                json!([{"style":[["lensMagnification",{"kind":"number","value":1.2}]]}])
            )
        });
    }
    checks.finish();
}

#[test]
fn wheel_bounds_reject_impossible_geometry_without_discarding_signed_offsets() {
    let mut checks = Checks::default();
    for kind in WHEELS {
        let view = |x: f64| vec![convert(vec![fact(kind, "perspective", num(x))])];
        for n in [0.000001, 0.003, 0.01] {
            checks.then(view(n), move |r| {
                assert_eq!(
                    r[0],
                    json!([{"style":[["wheelPerspective",{"kind":"number","value":n}]]}])
                )
            });
        }
        for bad in [0.0, -1.0, 0.010001, 1.5] {
            checks.then(view(bad), |r| {
                assert!(open(&r[0]));
                assert_eq!(shown(&r[0], "wheelPerspective", None), None);
            });
        }
    }
    for kind in WHEELS.into_iter().chain(["cupertino.CupertinoPicker"]) {
        let extent = |v: i32| {
            vec![convert(vec![
                sized(kind, "itemExtent", v),
                fact(kind, "offAxisFraction", -0.3),
            ])]
        };
        checks.then(extent(32), |r| {
            assert_eq!(shown(&r[0], "height", Some("item")), Some(&json!(32)))
        });
        for n in [0, -1] {
            checks.then(extent(n), |r| {
                assert!(open(&r[0]));
                assert_eq!(shown(&r[0], "wheelOffAxis", None), Some(&json!(-0.3)));
            });
        }
    }
    checks.finish();
}

#[test]
fn the_orientation_of_the_actual_scrollbar_selects_both_thumb_axes() {
    let mut checks = Checks::default();
    for owner in [
        "widgets.RawScrollbar",
        "material.Scrollbar",
        "widgets.ScrollbarPainter",
    ] {
        let thickness = sized(owner, "thickness", 8);
        checks.then(vec![convert(vec![thickness.clone()])], |r| {
            assert!(open(&r[0]))
        });
        for edge in ["left", "right", "top", "bottom"] {
            let (across, along) = if edge == "left" || edge == "right" {
                ("width", "minHeight")
            } else {
                ("height", "minWidth")
            };
            let facts = vec![
                thickness.clone(),
                fact(owner, "scrollbarOrientation", edge),
                sized("widgets.RawScrollbar", "minThumbLength", 22),
            ];
            checks.then(vec![convert(facts)], move |r| {
                let side = shown(&r[0], "scrollbarPlacement", None);
                assert_eq!(side, Some(&json!(edge)));
                assert_eq!(shown(&r[0], across, Some("thumb")), Some(&json!(8)));
                assert_eq!(shown(&r[0], along, Some("thumb")), Some(&json!(22)));
                assert!(!open(&r[0]));
            });
        }
    }
    checks.finish();
}

#[test]
fn scrollbar_aliases_keep_their_thumb_state_and_axis_when_the_painter_supplies_the_side() {
    let mut checks = Checks::default();
    for (owner, member, property, state) in [
        ("widgets.ScrollbarPainter", "minLength", "minWidth", None),
        (
            "material.ScrollbarThemeData",
            "minThumbLength",
            "minWidth",
            None,
        ),
        ("material.ScrollbarThemeData", "thickness", "height", None),
        (
            "widgets.ScrollbarPainter",
            "minOverscrollLength",
            "minWidth",
            Some("overscrolled"),
        ),
        (
            "widgets.RawScrollbar",
            "minOverscrollLength",
            "minWidth",
            Some("overscrolled"),
        ),
        (
            "cupertino.CupertinoScrollbar",
            "thicknessWhileDragging",
            "height",
            Some("dragged"),
        ),
    ] {
        let size = sized(owner, member, 8);
        let side = fact("widgets.ScrollbarPainter", "scrollbarOrientation", "top");
        let mut thumb =
            json!({"on":"thumb","style":[[property,{"kind":"length","value":8,"unit":"dp"}]]});
        if let Some(state) = state {
            thumb["state"] = json!(state);
        }
        let expected = json!([
            {"style":[["scrollbarPlacement",{"kind":"keyword","value":"top"}]]},
            thumb
        ]);
        checks.then(
            vec![
                convert(vec![side.clone(), size.clone()]),
                convert(vec![size.clone(), side]),
                convert(vec![size]),
            ],
            move |r| {
                assert_eq!(r[0], expected, "{owner}.{member}");
                assert_eq!(r[1], expected, "{owner}.{member}");
                assert!(open(&r[2]), "{owner}.{member}");
            },
        );
    }
    checks.finish();
}
