//! Flutter 3.50.4 chip and text field styles against the recorded inputs.
use super::flutter_buttons::{direct, fact, font, host};
use super::*;

#[test]
fn chip_chosen_retains_its_own_checkmark_and_merges_label_fields_with_the_theme() {
    let (show, inputs) = host("chip_chosen");
    let [check, text, own] = &inputs[..] else {
        panic!("three recorded inputs, not {inputs:?}")
    };
    let mut checks = Checks::default();
    for path in ["ChipTheme.data", "ThemeData.chipTheme"] {
        let data = ordered! {
            "checkmarkColor": plain(check["value"].clone()),
            "labelStyle": plain(text["value"].clone()),
        };
        let theme = direct(check, path, data);
        let own_label = fact("FilterChip.labelStyle", font(19));
        checks.then(
            vec![
                show(vec![own.clone(), theme.clone()]),
                show(inputs.clone()),
                show(vec![own.clone()]),
                show(vec![theme.clone()]),
                show(vec![own_label, theme]),
            ],
            |r| {
                assert_eq!(part(&r[0], "label"), part(&r[1], "label"));
                assert_eq!(part(&r[0], "mark"), part(&r[2], "mark"));
                let has = |node: &V, slot: &str, value: &str| {
                    part(node, slot)
                        .iter()
                        .any(|d| d["value"]["value"] == value)
                };
                assert!(has(&r[0], "mark", "#204080ff"));
                assert!(has(&r[3], "mark", "#208040ff"));
                assert!(has(&r[4], "label", "#c04020ff"));
                assert!(
                    part(&r[4], "label")
                        .iter()
                        .any(|d| d["property"] == "fontSize" && d["value"]["value"] == 19)
                );
            },
        );
    }
    checks.finish();
}

fn decorated(variant: &'static str) {
    let (show, inputs) = host(variant);
    let (decoration, rest): (Vec<V>, Vec<V>) = inputs.iter().cloned().partition(|f| {
        f["path"]
            .as_str()
            .expect("path")
            .starts_with("material.InputDecoration.")
    });
    assert!(!decoration.is_empty());
    let values = object(
        decoration
            .iter()
            .map(|f| {
                let member = f["path"].as_str().and_then(|p| p.split('.').nth(2));
                let unit = f.get("unit").cloned().unwrap_or_else(undefined);
                (
                    member.expect("member"),
                    json!({"value":f["value"],"unit":unit}),
                )
            })
            .collect(),
    );
    let theme = direct(
        &decoration[0],
        "ThemeData.inputDecorationTheme",
        values.clone(),
    );
    let moved = decoration.iter().map(|f| {
        let path = f["path"].as_str().expect("path");
        let path = path.replacen("InputDecoration.", "InputDecorationThemeData.", 1);
        with(f, "path", path)
    });
    let and_rest = |first: Vec<V>| show([first, rest.clone()].concat());
    let mut checks = Checks::default();
    checks.then(
        vec![
            and_rest(vec![direct(&decoration[0], "TextField.decoration", values)]),
            show(inputs.clone()),
        ],
        |r| {
            assert_eq!(r[0], r[1]);
            assert!(!items(&r[0]["control"], "parts").is_empty());
        },
    );
    checks.equal(
        "theme members",
        [and_rest(vec![theme.clone()]), and_rest(moved.collect())],
    );
    checks.equal(
        "removed decoration",
        [
            and_rest(vec![theme, fact("TextField.decoration", V::Null)]),
            and_rest(vec![]),
        ],
    );
    checks.finish();
}
#[test]
fn field_texts_follow_the_recorded_decoration_and_skip_removed_inputs() {
    decorated("field_texts");
}
#[test]
fn field_hint_follows_the_recorded_decoration_and_skips_removed_inputs() {
    decorated("field_hint");
}
#[test]
fn field_error_follows_the_recorded_decoration_and_skips_removed_inputs() {
    decorated("field_error");
}
#[test]
fn field_label_follows_the_recorded_decoration_and_skips_removed_inputs() {
    decorated("field_label");
}
#[test]
fn field_icons_follow_the_recorded_decoration_and_skip_removed_inputs() {
    decorated("field_icons");
}

#[test]
fn a_field_replaces_the_nearest_prefix_style_as_a_whole_and_inherits_an_unset_member() {
    let (show, _) = host("field_texts");
    let local = fact(
        "InputDecorationTheme.data",
        json!({"prefixStyle":{"value":font(21)}}),
    );
    let own = fact(
        "InputDecoration.prefixStyle",
        json!({"fontWeight":{"value":700}}),
    );
    let unset = fact(
        "TextField.decoration",
        json!({"prefixStyle":{"value":null}}),
    );
    let mut checks = Checks::default();
    checks.then(
        vec![
            show(vec![own.clone(), local.clone()]),
            show(vec![own]),
            show(vec![local.clone(), unset]),
            show(vec![local]),
        ],
        |r| {
            assert_eq!(r[0], r[1]);
            assert_eq!(r[2], r[3]);
            assert!(
                part(&r[3], "prefix")
                    .iter()
                    .any(|d| d["property"] == "fontSize" && d["value"]["value"] == 21)
            );
        },
    );
    checks.finish();
}
