//! The pages of Flutter's page routes: which transition the route takes from its theme and the
//! platform, how long it runs each way, and how the page below follows the route above it.
use super::*;
#[path = "../flutter-records/routes.rs"]
mod recording;

fn from() -> V {
    json!({"syntax": "modifier", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn convert(fact: impl Js) -> V {
    let fact = json!(fact);
    convert_motion(
        json!([with(
            json!({"from": from(), "platform": "Flutter"}),
            fact.clone()
        )]),
        json!({"target": "card"}),
    )
}
fn route(fact: impl Js) -> V {
    let fact = json!(fact);
    convert(with(json!({"motion": "route"}), fact.clone()))
}
fn widget(type_: impl Js, given: impl Js) -> V {
    let given = preset(given, json!({}));
    convert(json!({"motion": "widget", "type": type_, "arguments": given}))["animations"].clone()
}
fn lengths(given: impl Js) -> V {
    let given = json!(given);

    each_of(&given["animations"], |row2| {
        json!([row2["trigger"]["phase"], row2["timing"]["durationMs"]])
    })
}
/// The phases with their lengths, each once.
fn distinct(motion: &V) -> Vec<String> {
    let rows = lengths(motion);
    let mut rows: Vec<_> = list(&rows).iter().map(|row| joined_by(row, ",")).collect();
    rows.sort();
    rows.dedup();
    rows
}
#[test]
fn a_material_page_on_android_fades_forwards_as_its_themes_default() {
    let pushed =
        route(json!({"type": "MaterialPageRoute", "side": "pushed", "targetPlatform": "android"}));
    same!(pushed["unresolved"], []);
    same!(
        pushed["animations"],
        widget(
            "FadeForwardsPageTransitionsBuilder",
            json!({"duration": 450})
        )
    );
}

#[test]
fn a_route_that_overrides_its_lengths_runs_each_way_for_its_own() {
    let pushed = route(
        json!({"type": "MaterialPageRoute", "side": "pushed", "targetPlatform": "android", "arguments": {"transitionDuration": 600, "reverseTransitionDuration": 200}}),
    );
    same!(distinct(&pushed), ["enter,600", "exit,200"]);
}

#[test]
fn the_themes_builders_replace_the_defaults_and_a_platform_it_leaves() {
    let page_transitions_theme = json!({"builders": {"android": {"type": "ZoomPageTransitionsBuilder", "arguments": {"backgroundColor": "#00ff00"}}}});
    let zoomed = route(
        json!({"type": "MaterialPageRoute", "side": "pushed", "targetPlatform": "android", "pageTransitionsTheme": page_transitions_theme}),
    );
    same!(
        zoomed["animations"],
        widget(
            "ZoomPageTransitionsBuilder",
            json!({"backgroundColor": "#00ff00", "duration": 300})
        )
    );
    // On macOS the route takes its length from the Cupertino builder and its picture from the zoom.
    let mac = route(
        json!({"type": "MaterialPageRoute", "side": "pushed", "targetPlatform": "macOS", "pageTransitionsTheme": {"builders": {"linux": "ZoomPageTransitionsBuilder"}}}),
    );
    says(&mac["unresolved"][0]["reason"], &["color"]);
    let ios = route(
        json!({"type": "MaterialPageRoute", "side": "pushed", "targetPlatform": "iOS", "pageTransitionsTheme": {"builders": {}}}),
    );
    same!(
        ios["animations"],
        widget("CupertinoPageTransition", json!({"duration": 500}))
    );
}

#[test]
fn a_cupertino_page_always_slides_for_500_ms_and_a_full_screen_dialog() {
    same!(
        route(json!({"type": "CupertinoPageRoute", "side": "pushed", "targetPlatform": "android"}))
            ["animations"],
        widget("CupertinoPageTransition", json!({"duration": 500}))
    );
    same!(
        route(
            json!({"type": "CupertinoPageRoute", "side": "pushed", "targetPlatform": "android", "fullscreenDialog": true})
        )["animations"],
        widget(
            "CupertinoFullscreenDialogTransition",
            json!({"duration": 500})
        )
    );
}

#[test]
fn the_page_below_follows_the_route_above_by_its_own_builder_or_the() {
    fn below(type_: impl Js, next: impl Js) -> V {
        route(json!({"type": type_, "side": "below", "targetPlatform": "android", "next": next}))["animations"].clone()
    }
    same!(
        below("MaterialPageRoute", json!({"type": "MaterialPageRoute"})),
        widget(
            "FadeForwardsPageTransitionsBuilder.delegatedTransition",
            json!({"duration": 450})
        )
    );
    same!(
        below("MaterialPageRoute", json!({"type": "CupertinoPageRoute"})),
        widget(
            "CupertinoPageTransition.delegatedTransition",
            json!({"duration": 500})
        )
    );
    same!(
        below("CupertinoPageRoute", json!({"type": "MaterialPageRoute"})),
        widget(
            "FadeForwardsPageTransitionsBuilder.delegatedTransition",
            json!({"duration": 450})
        )
    );
    same!(
        below(
            "MaterialPageRoute",
            json!({"type": "MaterialPageRoute", "fullscreenDialog": true})
        ),
        []
    );
}

#[test]
fn the_page_below_goes_as_long_as_the_route_above_comes_and_comes() {
    let below = route(
        json!({"type": "MaterialPageRoute", "side": "below", "targetPlatform": "android", "next": {"type": "MaterialPageRoute", "arguments": {"transitionDuration": 600, "reverseTransitionDuration": 200}}}),
    );
    same!(distinct(&below), ["enter,200", "exit,600"]);
}

#[test]
fn a_route_without_its_platform_or_of_a_class_of_the_application() {
    says(
        &route(json!({"type": "MaterialPageRoute", "side": "pushed"}))["unresolved"][0]["reason"],
        &["platform the application runs on"],
    );
    says(
        &route(json!({"type": "MyRoute", "side": "pushed", "targetPlatform": "android"}))["unresolved"]
            [0]["reason"],
        &["no motion rule"],
    );
    says(
        &route(json!({"type": "MaterialPageRoute", "side": "below", "targetPlatform": "android"}))
            ["unresolved"][0]["reason"],
        &["route above"],
    );
}

#[test]
fn the_recorded_pages_of_flutters_routes_are_converted_as_they_are() {
    let recorded = read("fixtures/native-motion/flutter-routes.json");
    let mut taken = with(
        recorded["taken"].clone(),
        json!({"stepMs":recorded["stepMs"],"width":recorded["width"]}),
    );
    let rows = recording::rows(&taken, |fact| Ok(convert(fact))).expect("route conversion");
    same!(rows, recorded["rows"]);
    for (plain, expected) in [
        (json!({}), "plain push: no frames"),
        (json!({"push":[{}]}), "plain push frame 0: no top page"),
        (
            json!({"push":[{"top":{"x":null}},{"top":null}]}),
            "plain push frame 1: no top page",
        ),
    ] {
        taken["plain"] = plain;
        assert_eq!(
            recording::rows(&taken, |_| panic!("invalid input should not convert"))
                .expect_err("missing frames"),
            expected
        );
    }
}

#[test]
fn offline_motion_checks_the_recorded_route_and_rejects_an_empty_target() {
    use std::process::{Command, Stdio};
    let row = &read("fixtures/native-motion/flutter-routes.json")["rows"][0];
    let fact = with(
        json!({"from": from(), "platform": "Flutter"}),
        row["facts"][0].clone(),
    );
    let run = |target: &str| {
        let mut child = Command::new("node")
            .current_dir(root())
            .args(["adapters/native-map/offline-styles.mts", "--motion"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("motion converter");
        serde_json::to_writer(
            child.stdin.take().expect("stdin"),
            &json!({"target":target,"facts":[fact]}),
        )
        .expect("write recorded fact");
        child.wait_with_output().expect("motion result")
    };
    let output = run("card");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: V = serde_json::from_slice(&output.stdout).expect("motion JSON");
    same!(result["animations"], row["animations"]);
    same!(result["unresolved"], []);
    let invalid = run("");
    assert!(!invalid.status.success());
    let error = String::from_utf8_lossy(&invalid.stderr);
    assert!(error.contains("data/target"), "{error}");
}
