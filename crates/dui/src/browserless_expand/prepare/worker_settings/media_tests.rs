use super::select_environment;
use dui_core::source_model as sm;
use dui_expand::{MediaEnvironment, MediaQueryMatch, Viewport, media_query_match};
use serde_json::{Value, json};

fn worker_input(media: MediaEnvironment) -> Value {
    // Neither a boot value nor an earlier selection may override the current run.
    let mut state = json!({"media":{"width":"wide"}, "_duiMediaAnswers":{"width":true}});
    select_environment(
        &mut state,
        &Default::default(),
        None,
        media,
        media.prefers_color_scheme.unwrap_or(sm::ColorScheme::Light),
    );
    state
}

#[test]
fn default_worker_input_keeps_the_bootstrap_contract_and_bounds_the_answers() {
    let media = MediaEnvironment::default();
    let state = worker_input(media);
    assert_eq!(
        state["media"],
        json!({
            "prefers-color-scheme": "light", "forced-colors": "none",
            "prefers-contrast": "no-preference", "prefers-reduced-motion": "no-preference",
            "hover": "hover", "pointer": "fine"
        })
    );
    let answers = state["_duiMediaAnswers"].as_object().expect("batch");
    assert_eq!(answers.len(), 8);
    for feature in ["width", "height", "unknown-feature", "orientation"] {
        assert_eq!(media.matches_bare_feature(feature), None);
        assert!(!answers.contains_key(feature));
    }
    for (feature, expected) in [
        ("hover", MediaQueryMatch::Unknown),
        ("prefers-color-scheme", MediaQueryMatch::Matches),
        ("prefers-color-scheme:light", MediaQueryMatch::Unknown),
    ] {
        let condition = dui_css::cascade::media_condition(&format!("({feature})"));
        assert_eq!(media_query_match(&condition, None, None), expected);
    }
}

fn compare(media: MediaEnvironment) {
    let state = worker_input(media);
    let answers = &state["_duiMediaAnswers"];
    let viewport = Viewport {
        width: 390.0,
        height: None,
        initial_font_size: 16.0,
        color_scheme: None,
        media,
    };
    let matches = |query: &str| {
        let condition = dui_css::cascade::media_condition(query);
        media_query_match(&condition, Some(viewport), None)
    };
    for (name, keyword) in state["media"].as_object().expect("keywords") {
        let text = keyword.as_str().expect("keyword");
        // The former worker rule for a query without a keyword.
        let bare = !matches!(text, "none" | "no-preference");
        assert_eq!(answers[name], json!({"keyword": text, "bare": bare}));
        assert_eq!(
            matches(&format!("({name}:{text})")),
            MediaQueryMatch::Matches
        );
        assert_eq!(
            matches(&format!("({name})")),
            if bare {
                MediaQueryMatch::Matches
            } else {
                MediaQueryMatch::DoesNotMatch
            }
        );
    }
    for name in ["hover", "pointer"] {
        assert_eq!(answers[format!("any-{name}")], answers[name]);
        assert_eq!(matches(&format!("(any-{name})")), MediaQueryMatch::Unknown);
    }
}

fn compare_preferences(device: MediaEnvironment) {
    use sm::{ColorScheme, MediaContrast, MediaForcedColors};
    for prefers_contrast in [
        MediaContrast::NoPreference,
        MediaContrast::More,
        MediaContrast::Less,
        MediaContrast::Custom,
    ] {
        for forced_colors in [MediaForcedColors::None, MediaForcedColors::Active] {
            for scheme in [ColorScheme::Light, ColorScheme::Dark] {
                compare(MediaEnvironment {
                    prefers_contrast,
                    forced_colors,
                    prefers_color_scheme: Some(scheme),
                    ..device
                });
            }
        }
    }
}

#[test]
fn every_selection_agrees_with_the_previous_worker_and_the_typed_cascade() {
    use sm::{MediaHover, MediaPointer, MediaReducedMotion};
    for hover in [MediaHover::None, MediaHover::Hover] {
        for pointer in [MediaPointer::None, MediaPointer::Coarse, MediaPointer::Fine] {
            for prefers_reduced_motion in
                [MediaReducedMotion::NoPreference, MediaReducedMotion::Reduce]
            {
                compare_preferences(MediaEnvironment {
                    hover,
                    pointer,
                    prefers_reduced_motion,
                    ..Default::default()
                });
            }
        }
    }
}
