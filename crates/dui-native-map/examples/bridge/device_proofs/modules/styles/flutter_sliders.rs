//! Resolved Flutter slider facts take the control path of the SDK calls that
//! the Flutter 3.50.4 host records. No raw SDK text reaches the model.
use super::*;

fn fact(path: &str, value: V) -> V {
    flutter_fact(path, value, path, "controls.dart", 8)
}
fn slider_fact(name: &str, item: V) -> V {
    fact(&format!("material.SliderThemeData.{name}"), item)
}
fn build(kind: &str, args: V, facts: Vec<V>) -> V {
    control(place("controls.dart", 8), kind, args, facts)
}
fn numbers<'a>(node: &'a V, key: &str) -> Option<&'a V> {
    node["control"]["numbers"]
        .get(key)
        .filter(|v| **v != undefined())
}
/// The slider of one class, with the names of its theme members.
#[derive(Clone, Copy)]
struct Family {
    range: bool,
    class: &'static str,
}
impl Family {
    fn member(self, key: &str) -> String {
        if self.range {
            format!("range{key}")
        } else {
            format!("{}{}", key[..1].to_lowercase(), &key[1..])
        }
    }
    fn args(self, enabled: V, shapes: &[(String, V)]) -> V {
        let first = if self.range {
            (
                "values",
                node("material.RangeValues", json!({"start":0.25,"end":0.75})),
            )
        } else {
            ("value", json!(0.5))
        };
        let mut args: Vec<(String, V)> = [first, ("divisions", json!(4)), ("onChanged", enabled)]
            .map(|(key, value)| (key.to_owned(), value))
            .into();
        args.extend_from_slice(shapes);
        object(args)
    }
    fn shape(self, kind: &str, args: V) -> V {
        node(kind.replace("{}", self.class), args)
    }
    fn shapes(self, radius: &V) -> Vec<(String, V)> {
        vec![
            (
                self.member("TrackShape"),
                self.shape("material.Rectangular{}TrackShape", json!({})),
            ),
            (
                self.member("ThumbShape"),
                self.shape(
                    "material.Round{}ThumbShape",
                    ordered! {"enabledThumbRadius": radius, "elevation": 2},
                ),
            ),
            (
                self.member("TickMarkShape"),
                self.shape(
                    "material.Round{}TickMarkShape",
                    json!({"tickMarkRadius":1.5}),
                ),
            ),
            (
                self.member("ValueIndicatorShape"),
                self.shape("material.Drop{}ValueIndicatorShape", json!({})),
            ),
            (
                "overlayShape".to_owned(),
                node(
                    "material.RoundSliderOverlayShape",
                    json!({"overlayRadius":18}),
                ),
            ),
        ]
    }
}

fn slider_shapes(range: bool) {
    let class = if range { "RangeSlider" } else { "Slider" };
    let family = Family { range, class };
    let kind = format!("material.{class}");
    let args = || family.args(json!(true), &[]);
    let thumb_shape = family.member("ThumbShape");
    let mut checks = Checks::default();
    for radius in [json!(0), json!(5.5), json!(14)] {
        let shapes = family.shapes(&radius);
        let data = object(
            shapes
                .iter()
                .map(|(name, v)| (name.clone(), json!({ "value": v })))
                .collect(),
        );
        let direct = shapes.iter().map(|(name, v)| slider_fact(name, v.clone()));
        checks.then(
            vec![
                build(&kind, family.args(json!(true), &shapes), vec![]),
                build(&kind, args(), direct.collect()),
                build(
                    &kind,
                    args(),
                    vec![fact("material.SliderTheme.data", data.clone())],
                ),
                build(
                    &kind,
                    args(),
                    vec![fact("material.ThemeData.sliderTheme", data)],
                ),
            ],
            move |r| {
                assert_eq!(r[1].get("control"), r[0].get("control"));
                for node in &r[2..] {
                    assert_eq!(node.get("control"), r[0].get("control"));
                    for (key, expected) in [
                        ("thumb-radius", &radius),
                        ("thumb-elevation", &json!(2)),
                        ("overlay-radius", &json!(18)),
                        ("tick-radius", &json!(1.5)),
                        ("track-rectangular", &json!(1)),
                        ("label-drop", &json!(1)),
                    ] {
                        assert_eq!(numbers(node, key), Some(expected), "{key}");
                    }
                }
            },
        );
    }
    let thumb = slider_fact(
        &thumb_shape,
        family.shape(
            "material.Round{}ThumbShape",
            ordered! {"enabledThumbRadius": dp(8), "disabledThumbRadius": dp(3)},
        ),
    );
    checks.then(
        vec![
            build(&kind, args(), vec![thumb.clone()]),
            build(&kind, family.args(V::Null, &[]), vec![thumb]),
            build(&kind, args(), vec![slider_fact(&thumb_shape, V::Null)]),
            build(&kind, args(), vec![]),
        ],
        |r| {
            assert_eq!(numbers(&r[0], "thumb-radius"), Some(&json!(8)));
            assert_eq!(numbers(&r[1], "thumb-radius"), Some(&json!(3)));
            assert_eq!(r[2].get("control"), r[3].get("control"));
        },
    );
    for wrong in [
        family.shape("notFlutter.Round{}ThumbShape", json!({})),
        node(
            if range {
                "material.RoundSliderThumbShape"
            } else {
                "material.RoundRangeSliderThumbShape"
            },
            json!({}),
        ),
        family.shape(
            "material.Round{}ThumbShape",
            json!({"enabledThumbRadius":{"value":12,"unit":"px"}}),
        ),
    ] {
        let invalid = slider_fact(&thumb_shape, wrong);
        checks.then(
            vec![
                build(&kind, args(), vec![invalid.clone()]),
                build(&kind, args(), vec![]),
            ],
            move |r| {
                assert_eq!(r[0].get("control"), r[1].get("control"));
                assert!(reports(&r[0], &invalid), "{}", r[0]);
            },
        );
    }
    checks.finish();
}
#[test]
fn slider_takes_the_correct_family_of_shapes() {
    slider_shapes(false);
}
#[test]
fn range_slider_takes_the_correct_family_of_shapes() {
    slider_shapes(true);
}

#[test]
fn a_nearer_slider_theme_replaces_the_app_theme_and_the_widget_controls_its_year() {
    let args = || ordered! {"value": 0.25, "onChanged": true};
    let slider = "material.Slider";
    let app = fact(
        "material.ThemeData.sliderTheme",
        ordered! {
            "thumbShape": {
                let shape = node("material.RoundSliderThumbShape", json!({"enabledThumbRadius":8}));
                plain(shape)
            },
            "year2023": plain(false),
        },
    );
    let local = fact("material.SliderTheme.data", json!({ "trackGap": dp(4) }));
    let mut checks = Checks::default();
    for row in [[&app, &local], [&local, &app]] {
        checks.then(
            vec![
                build(slider, args(), row.map(V::clone).into()),
                build(
                    slider,
                    ordered! {"value": 0.25, "onChanged": true, "trackGap": 4},
                    vec![],
                ),
            ],
            |r| assert_eq!(r[0].get("control"), r[1].get("control")),
        );
    }
    checks.then(
        vec![build(
            slider,
            ordered! {"value": 0.25, "onChanged": true, "year2023": true},
            vec![app.clone()],
        )],
        |r| {
            assert_eq!(numbers(&r[0], "thumb-radius"), Some(&json!(8)));
            assert_eq!(numbers(&r[0], "year-2024"), None);
        },
    );
    checks.then(vec![hold("app", app)], |_| ());
    for (kind, family) in [(slider, "range-slider"), ("app.Slider", "slider")] {
        checks.then(
            vec![
                call_as(
                    "wrong",
                    "flutter.withFlutterStyles",
                    json!([{"platform":"flutter","type":kind,"facts":[reference("app")]}, family]),
                ),
                same(reference("wrong.facts.0"), reference("app")),
            ],
            |r| assert_eq!(r[1], true),
        );
    }
    checks.finish();
}

fn grouped_slider(name: &'static str) {
    let tree = recorded(name);
    let kind = tree["type"].as_str().expect("type");
    let inputs: Vec<V> = items(&tree, "facts")
        .iter()
        .map(|f| {
            let base = flutter_fact(name, f["value"].clone(), name, "controls.dart", 8);
            sourced(f, base)
        })
        .collect();
    let themed = |f: &V| {
        f["path"]
            .as_str()
            .expect("path")
            .starts_with("material.SliderThemeData.")
    };
    let theme: Vec<&V> = inputs.iter().filter(|f| themed(f)).collect();
    assert!(!theme.is_empty());
    let data = object(
        theme
            .iter()
            .map(|f| {
                let member = f["path"].as_str().and_then(|p| p.split('.').nth(2));
                (member.expect("member"), json!({"value":f["value"]}))
            })
            .collect(),
    );
    let grouped = with(
        &fact("material.SliderTheme.data", data),
        "from",
        theme[0]["from"].clone(),
    );
    let index = inputs.iter().position(themed).expect("first theme fact");
    let mut other: Vec<V> = inputs.iter().filter(|f| !themed(f)).cloned().collect();
    other.insert(index, grouped);
    let mut checks = Checks::default();
    checks.then(
        vec![
            build(kind, tree["arguments"].clone(), other),
            build(kind, tree["arguments"].clone(), inputs),
        ],
        move |r| {
            assert_eq!(r[0], r[1]);
            assert!(
                part(&r[0], "thumb")
                    .iter()
                    .any(|d| d["from"]["text"] == name)
            );
        },
    );
    checks.finish();
}
#[test]
fn slider_theme_retains_the_recorded_state_source_and_colors_when_grouped() {
    grouped_slider("slider_theme");
}
#[test]
fn slider_off_retains_the_recorded_state_source_and_colors_when_grouped() {
    grouped_slider("slider_off");
}
