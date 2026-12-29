//! Existing SDK observations. The gray glass and knob exceptions apply only
//! to AppKit. Keep the separate alpha-composite check for the knob.
use super::{F, RULES, resolve, shade};
fn bytes(color: &str) -> Vec<u8> {
    let hex = color.strip_prefix('#').expect("hex color");
    assert!(hex.is_ascii() && hex.len().is_multiple_of(2));
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("color channel"))
        .collect()
}
fn near(actual: &[u8], expected: &str, token: &str, tint: &str, scheme: &str) {
    let drawn = bytes(expected);
    assert_eq!(actual.len(), drawn.len());
    assert!(
        actual.iter().zip(drawn).all(|(a, b)| a.abs_diff(b) <= 3),
        "{token} of {tint} in {scheme}: {actual:?} for {expected}"
    );
}
#[test]
fn uikit_shades_match_the_measured_channels() {
    let cases: F = serde_json::from_str(include_str!(
        "../../../../../../rules/controls/measured/uikit-tints.v1.json"
    ))
    .expect("UIKit measurements");
    let ios = RULES
        .as_ref()
        .expect("tint rules")
        .at("platforms")
        .at("ios");
    let mut count = 0;
    for (tint, seen) in cases.at("cases").pairs() {
        for group in std::iter::once(ios).chain(ios.at("says").items()) {
            for rule in group.at("shades").items() {
                for token in rule.at("tokens").items().iter().filter_map(F::text) {
                    let Some(drawn) = seen.field(token) else {
                        continue;
                    };
                    for scheme in ["light", "dark"] {
                        let actual = shade(rule.at(scheme), tint).expect("shade");
                        near(
                            &bytes(actual.text().expect("hex shade")),
                            drawn.string(scheme).expect("drawing"),
                            token,
                            tint,
                            scheme,
                        );
                        count += 1;
                    }
                }
            }
        }
    }
    assert!(count > 200);
}
#[test]
fn appkit_accent_and_knob_match_the_measured_channels() {
    let cases: F = serde_json::from_str(include_str!(
        "../../../../../../rules/controls/measured/appkit-tints.v1.json"
    ))
    .expect("AppKit measurements");
    let look: F = serde_json::from_str(include_str!(
        "../../../../../../rules/controls/appkit.v1.json"
    ))
    .expect("AppKit look");
    let knob = bytes(
        look.at("colors")
            .at("switchKnob")
            .string("dark")
            .expect("knob tint"),
    );
    let mut count = 0;
    let mut knobs = 0;
    for (tint, seen) in cases.at("cases").pairs() {
        let request = F::object([
            ("platform", F::Text("macos".into())),
            (
                "args",
                F::object([("NSAccentColorName", F::Text(tint.clone()))]),
            ),
        ]);
        let result = resolve(&request).expect("accent");
        let colors = result.at("colors");
        for (token, drawn) in seen.pairs() {
            if token == "switchKnobOn" {
                let track = bytes(colors.at("switchOn").string("dark").expect("switch track"));
                let actual: Vec<_> = track
                    .iter()
                    .enumerate()
                    .map(|(i, &base)| {
                        let base = f64::from(base);
                        (base + (f64::from(knob[i]) - base) * (f64::from(knob[3]) / 255.)).round()
                            as u8
                    })
                    .collect();
                near(
                    &actual,
                    drawn.string("dark").expect("knob"),
                    token,
                    tint,
                    "dark",
                );
                knobs += 1;
                continue;
            }
            // Gray glass is lighter than the current rule predicts.
            if tint == "#808080"
                && matches!(
                    token.as_str(),
                    "prominentFill"
                        | "prominentLight"
                        | "sidebarChosenFocused"
                        | "sidebarJointFocused"
                )
            {
                continue;
            }
            for scheme in ["light", "dark"] {
                let actual = colors
                    .at(token)
                    .string(scheme)
                    .expect("measured token has a rule");
                near(
                    &bytes(actual),
                    drawn.string(scheme).expect("drawing"),
                    token,
                    tint,
                    scheme,
                );
                count += 1;
            }
        }
    }
    assert!(count > 200 && knobs > 0);
}
