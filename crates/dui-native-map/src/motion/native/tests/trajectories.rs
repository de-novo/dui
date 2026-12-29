//! The zoom of a navigation, nested view animations and the values of widgets.
use super::outlines::zoom_effects;
use super::table::rule_of;
use super::*;
use serde_json::json as facts;

fn zoom(phase: &str, values: &F, more: F) -> Read<Vec<F>> {
    let rule = rule_of("ios", "transitions", "NavigationTransition.zoom")?.expect("zoom");
    let usual = rec! {
        "origin" => [0.4, 0.1],
        "size" => rec!{"width" => 390., "height" => 844.},
        "colorScheme" => "dark",
        "source" => source(),
    };
    with_cx(|c| zoom_effects(c, &rule, values, phase, &with(&usual, more)))
}
fn source() -> F {
    let place = json(r#"{"x":12,"y":25,"width":34,"height":55,"cornerRadius":8}"#);
    with(&rec! {"node" => handle(2.)}, place)
}
fn material() -> F {
    json(
        r##"{"dimmingColor":"#ff440040","dimmingVisualEffect":{"type":"UIBlurEffect","arguments":{"style":"regular"}}}"##,
    )
}

#[test]
fn both_contents_of_a_zoom_share_their_samples_and_the_source_view_stays() {
    for (phase, count) in [("enter", 18), ("exit", 91)] {
        let effects = zoom(phase, &material(), rec! {}).expect(phase);
        let [layers @ .., copy, screen] = &effects[..] else {
            panic!("five effects")
        };
        assert_eq!(layers.len(), 3);
        assert_eq!(copy.at("part").at("copyOf"), &handle(2.));
        assert!(
            effects
                .iter()
                .all(|effect| effect.at("timing") == screen.at("timing"))
        );
        let [copies, screens] = [copy, screen].map(|effect| effect.at("tracks").items());
        let shared = offsets(screens[0].at("keyframes"));
        assert_eq!(shared.len(), count);
        assert_eq!((shared[0], shared[count - 1]), (0., 1.));
        for track in copies[..2].iter().chain(&screens[..2]) {
            assert_eq!(offsets(track.at("keyframes"))[..count], shared);
        }
        for layer in layers {
            let tracks = layer.at("tracks").items();
            let ground = tracks
                .iter()
                .find(|track| track.string("property") == Some("background"));
            let end = ground
                .expect("background")
                .at("keyframes")
                .items()
                .last()
                .expect("end");
            assert_eq!(end.at("offset").number(), Some(1.));
            assert!(
                end.at("value")
                    .string("value")
                    .is_some_and(|v| v.ends_with("00"))
            );
        }
    }
}

#[test]
fn a_zoom_misses_its_geometry_before_its_materials() {
    let bare = rec! {"source" => rec!{}};
    refused(
        zoom("enter", &rec! {}, bare),
        "element that the screen grows from",
    );
    refused(zoom("enter", &rec! {}, rec! {}), "not known: shade");
    let scheme = rec! {"colorScheme" => F::Null};
    refused(zoom("enter", &material(), scheme), "colorScheme");
    let flat = rec! {
        "size" => rec!{"width" => 0., "height" => 844.},
        "source" => with(&source(), rec!{"width" => 0.}),
    };
    refused(zoom("enter", &rec! {}, flat), "finite numbers");
}

fn effect(kind: &str, arguments: serde_json::Value, children: &[F]) -> F {
    let head = fact(facts!({
        "from": {"text": kind, "location": {"line": 1}}, "trigger": {"kind": "load"},
        "platform": "Android", "motion": "effect", "type": kind, "arguments": arguments,
        "size": {"width": 40, "height": 60},
    }));
    let children = (!children.is_empty()).then(|| children.to_vec());
    with(&head, rec! {"children" => children})
}
fn alpha() -> F {
    effect(
        "alpha",
        facts!({"duration": 140, "fromAlpha": 0, "toAlpha": 1}),
        &[],
    )
}
fn cut(animation: &F, frame: usize, side: &str) -> F {
    let frame = &animation.at("tracks").items()[0].at("keyframes").items()[frame];
    frame.at("value").at("operations").items()[0]
        .at(side)
        .clone()
}

#[test]
fn nested_sets_add_delays_and_overwrite_the_duration_of_their_children() {
    let extend = facts!({"fromExtendRight": "25%", "toExtendBottom": "-5px"});
    let inner = effect(
        "set",
        facts!({"startOffset": 10}),
        &[alpha(), effect("extend", extend, &[])],
    );
    let outer = facts!({"startOffset": 40, "duration": 125, "fillAfter": false});
    let outer = effect("set", outer, &[inner]);
    let result = converted("screen", std::slice::from_ref(&outer));
    assert_eq!(result.at("unresolved"), &F::List(vec![]));
    let runs = result.at("animations").items();
    assert_eq!(runs.len(), 2);
    for run in runs {
        let timing = run.at("timing");
        assert_eq!(timing.at("delayMs").number(), Some(50.));
        assert_eq!(timing.at("durationMs").number(), Some(125.));
        assert_eq!(timing.string("fill"), Some("backwards"));
        assert_eq!(run.at("location"), outer.at("from").at("location"));
    }
    assert!(agrees(&cut(&runs[1], 0, "right"), &value::px(10.), 0.));
    assert!(agrees(&cut(&runs[1], 1, "bottom"), &value::px(0.), 0.));
}

#[test]
fn one_bad_child_refuses_its_set_and_not_the_next_motion() {
    let bad = effect("scale", facts!({"pivotX": "7dp"}), &[]);
    let set = effect("set", facts!({"duration": 90}), &[alpha(), bad]);
    let result = converted("screen", &[set.clone(), alpha()]);
    let [run] = result.at("animations").items() else {
        panic!("one animation")
    };
    assert_eq!(run.at("location"), alpha().at("from").at("location"));
    let reason = rec! {"reason" => "A motion value is not known: fromXScale"};
    assert_eq!(
        result.at("unresolved"),
        &F::List(vec![with(set.at("from"), reason)])
    );
}

#[test]
fn a_widget_tells_a_missing_timing_from_an_override() {
    let plan = |given: F| {
        let widget = rec! {"platform" => "Compose", "type" => "AnimatedContent"};
        super::super::widgets::plan_of(&with(&widget, given))
            .expect("widget")
            .values
    };
    let usual = plan(rec! {"arguments" => rec!{}});
    let name = usual.at("sizeAnimationSpec").string("type");
    assert_eq!(name, Some("AnimatedContentDefaults.SizeAnimationSpec"));
    for value in [F::Null, handle(1.), handle(2.)] {
        let given = rec! {"arguments" => rec!{"sizeAnimationSpec" => &value}};
        assert_eq!(plan(given).field("sizeAnimationSpec"), Some(&value));
    }
    let unset = plan(rec! {"arguments" => rec!{}, "unset" => ["sizeAnimationSpec"]});
    assert_eq!(unset.field("sizeAnimationSpec"), None);
}

#[test]
fn an_edge_that_is_no_number_and_a_list_keep_what_the_platform_reads() {
    let extend = facts!({"duration": 12, "fromExtendBottom": {}, "toExtendTop": [1]});
    let result = converted("screen", &[effect("extend", extend, &[])]);
    let run = &result.at("animations").items()[0];
    let from = cut(run, 0, "bottom").at("value").number();
    assert!(from.is_some_and(f64::is_nan), "{from:?}");
    assert_eq!(cut(run, 1, "top").at("value").number(), Some(1.));
}
