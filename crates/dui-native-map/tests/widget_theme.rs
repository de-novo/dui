use dui_native_map::{
    FactValue as F,
    content::{
        compile,
        widgets::theme::{colors::tonal_rules, tonal::scheme},
    },
};
use serde_json::{Value, json};

fn bytes(color: &str) -> [u8; 3] {
    [1, 3, 5].map(|start| u8::from_str_radix(&color[start..start + 2], 16).expect("RGB channel"))
}

#[test]
fn seed_palettes_match_the_material_measurements() {
    let fixtures: F = serde_json::from_str(include_str!("../../../fixtures/tonal-schemes.json"))
        .expect("tonal schemes");
    let cases = fixtures.at("cases").items();
    let mut near = 0;
    for case in cases {
        let seed = case.string("seed").expect("seed");
        let style = case.string("style").expect("style");
        let mode = case.string("scheme").expect("scheme");
        let made = scheme(
            bytes(seed).map(f64::from),
            style,
            mode,
            tonal_rules(),
            |rgb| F::List(rgb.map(|n| F::numeric(n.into())).into()),
        )
        .expect("known scheme");
        let colors = case.at("colors");
        assert!(made.has("surfaceTint"));
        assert_eq!(made.pairs().len(), colors.pairs().len() + 1);
        for (role, value) in colors.pairs() {
            let expected = bytes(value.text().expect("color"));
            let got = made.at(role).items();
            assert_eq!(got.len(), 3);
            let delta = got
                .iter()
                .zip(expected)
                .map(|(v, n)| (v.number().expect("channel") as u8).abs_diff(n))
                .max()
                .expect("rgb");
            assert!(delta <= 1, "{seed} {style} {mode} {role}");
            near += usize::from(delta);
        }
    }
    assert!(near < cases.len(), "rounding affected {near} roles");
}

#[test]
fn rows_share_callbacks_and_move_only_the_arguments_of_their_control() {
    let catalog = compile(&[]).expect("content rules");
    let tree = catalog.tree("flutter");
    let compose = |class: &str, arguments: Value| {
        let view: F =
            serde_json::from_value(json!({"type":class,"arguments":arguments})).expect("widget");
        tree.composed_arguments("flutter", &view).to_json()
    };
    let mut args = json!({"title":"Wi-Fi","value":true,"onChanged":null,"secondary":"icon"});
    let switch = json!({"type":"material.Switch","arguments":{"value":true,"onChanged":null,"materialTapTargetSize":"MaterialTapTargetSize.shrinkWrap"}});
    assert_eq!(
        compose("material.SwitchListTile", args.clone()),
        json!({"title":"Wi-Fi","onChanged":null,"trailing":switch,"leading":"icon"})
    );
    args["controlAffinity"] = json!("ListTileControlAffinity.leading");
    assert_eq!(
        compose("material.SwitchListTile", args),
        json!({"title":"Wi-Fi","onChanged":null,"leading":switch,"trailing":"icon"})
    );
    assert_eq!(
        compose(
            "cupertino.CupertinoTextFormFieldRow",
            json!({"prefix":"Name","placeholder":"Ada"})
        ),
        json!({"prefix":"Name","child":{"type":"cupertino.CupertinoTextField.borderless","arguments":{"placeholder":"Ada"}}})
    );
    assert_eq!(
        compose("material.Switch", json!({"value":true})),
        json!({"value":true})
    );
}
