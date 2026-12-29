//! Android's application tints fill individual drawables. The look supplies their coverage.
use super::*;

fn bar(kind: &str, scheme: &str, track: &str, height: Value) -> SourceModel {
    let mut parts = vec![
        said("track", &[], json!([color("background", track)])),
        said(
            "active-track",
            &[],
            json!([color("background", "#804020ff")]),
        ),
    ];
    if kind == "progress-bar" {
        parts.push(said(
            "secondary-track",
            &[],
            json!([color("background", "#10406080")]),
        ));
    }
    let control = json!({"kind": kind, "look": "android-views", "scheme": scheme,
        "numbers": {"value": 40, "maximum": 100, "secondary": 60}, "parts": parts});
    let mut model = model(control, &[], json!([height]));
    expand(&mut model, ColorScheme::Light).expect("the control is drawn");
    validate(&model).expect("a valid bar");
    model
}

fn fit() -> Value {
    app("height", json!({"kind": "keyword", "value": "fit"}))
}

#[test]
fn the_theme_fades_the_remaining_and_secondary_tracks_only() {
    for (scheme, opaque, half) in [
        ("light", "#129aef42", "#10406021"),
        ("dark", "#129aef4d", "#10406027"),
    ] {
        for kind in ["progress-bar", "slider"] {
            let model = bar(kind, scheme, "#129aefff", fit());
            assert_eq!(paint(part(root(&model), "track")), opaque);
            assert_eq!(paint(part(root(&model), "fill")), "#804020ff");
            if kind == "progress-bar" {
                assert_eq!(paint(part(root(&model), "secondary")), half);
            }
            let clear = bar(kind, scheme, "#129aef00", fit());
            assert_eq!(paint(part(root(&clear), "track")), "#129aef00");
        }
    }
    let other = slider(
        &[],
        json!([said(
            "track",
            &[],
            json!([color("background", "#129aefff")])
        )]),
    );
    assert_eq!(paint(part(root(&other), "inactive")), "#129aefff");
}

#[test]
fn a_pressed_track_takes_the_matching_tint_before_applying_the_looks_alpha() {
    let parts = json!([
        said("track", &[], json!([color("background", "#123456")])),
        said(
            "track",
            &["pressed"],
            json!([color("background", "#34567880")])
        ),
    ]);
    for (states, expected) in [(vec![], "#12345642"), (vec!["pressed"], "#34567821")] {
        let control = json!({"kind": "slider", "look": "android-views",
            "scheme": "light", "state": states, "parts": parts});
        let model = drawn(control, &[]);
        assert_eq!(paint(part(root(&model), "track")), expected);
    }
}

#[test]
fn a_bar_that_wraps_its_content_reserves_the_views_measured_height() {
    for (kind, height) in [("progress-bar", 16.0), ("slider", 18.0)] {
        let natural = bar(kind, "light", "#129aefff", fit());
        assert_eq!(length(root(&natural), P::MinHeight), height);
        let small = bar(kind, "light", "#129aefff", dp("height", 10.0));
        assert_eq!(length(root(&small), P::Height), 10.0);
        assert!(
            !root(&small)
                .style
                .iter()
                .any(|d| d.property == P::MinHeight)
        );
    }
}

#[test]
fn a_multiple_choice_indicator_takes_the_tint_without_tinting_the_label() {
    let mark = said("mark", &[], json!([color("contentTintColor", "#102030ff")]));
    for checked in [true, false] {
        let states = if checked { vec!["checked"] } else { vec![] };
        let row = drawn(
            json!({"kind":"list-row", "variant":"multiple-choice", "look":"android-views",
            "state":states, "parts":[mark]}),
            &["content"],
        );
        let root = root(&row);
        assert_eq!(length(part(root, "content"), P::FontSize), 14.0);
        assert_eq!(length(root, P::PaddingStart), 0.0);
        assert_ne!(drawn_in(root, P::Color), "#102030ff");
        if checked {
            assert_eq!(drawn_in(part(root, "checked-box"), P::Color), "#102030ff");
        } else {
            assert_eq!(
                drawn_in(part(root, "empty-box"), P::BorderTopColor),
                "#102030ff"
            );
        }
    }
}

#[test]
fn a_tint_alone_does_not_supply_a_missing_indicator() {
    let mark = said("mark", &[], json!([color("contentTintColor", "#102030ff")]));
    let control = json!({"kind":"list-row", "look":"android-views", "state":["checked"], "variant":"checked-text", "parts":[mark]});
    let row = drawn(control, &["content"]);
    for name in ["mark", "checked-box", "empty-box"] {
        let mut seen = Vec::new();
        named(root(&row), name, &mut seen);
        assert!(seen.is_empty(), "{name}");
    }
}
