//! The shaders that an app names, from the tree of the Swift compiler.
use super::*;

fn trees() -> &'static V {
    read("fixtures/native-shaders/calls.json")
}
fn rules() -> &'static V {
    read("rules/input/shaders.v1.json")
}
const APP: &str = "s:3App5LooksV";
fn light() -> V {
    json!({"colorScheme": "light"})
}
fn uses(values: impl Js, environment: impl Js, platform: impl Js) -> V {
    let values = preset(values, json!({}));
    let environment = preset(environment, light());
    let platform = preset(platform, "macOS");
    swift::uses(
        trees(),
        &json!({"platform":platform,"environment":environment,"values":values}),
        rules(),
    )
}
fn runs(name: &str, given: V) -> V {
    let [values, environment, platform] = [0, 1, 2].map(|at| match given.get(at) {
        Some(value) => value.clone(),
        None => undef(),
    });
    find(&uses(values, environment, platform), |row| {
        let mut programs = list(&row["programs"]).iter();
        programs.any(|one| one["function"] == name)
    })
}
fn run_use(shaders: V, given: impl Js) -> V {
    script("shader-pictures.mjs#runUse", json!([{}, shaders, given]))
}
fn floats(values: impl Js) -> V {
    json!({"kind": "float", "values": values})
}
#[test]
fn the_compilers_symbols_give_each_shaders_function_library_arguments() {
    same!(runs("ramp", json!([]))["programs"], [{"effect": "color", "function": "ramp", "library": "default", "arguments": [{"kind": "boundingRect"}], "dithersColor": true}]);
    let made2 = runs("stamp", json!([]));
    same!(made2["target"], "style");
    same!(made2["programs"][0]["arguments"], [{"kind": "boundingRect"}, {"kind": "image", "name": "dots", "bundle": "default"}]);
    let canvas = keep(&uses(undef(), undef(), undef()), |use_| {
        use_["target"] == "canvas"
    });
    same!(
        each_of(&canvas, |use_| use_["programs"][0]["effect"].clone()),
        ["color", "distortion", "layer", "paint", "paint"]
    );
    same!(
        each_of(&canvas, |row3| row3["bounds"].clone()),
        [undef(), undef(), undef(), [1, 2, 3, 4], undef()]
    );
}

#[test]
fn effects_on_one_view_are_one_use_in_the_order_they_run_without() {
    let made4 = runs("glow", json!([{(&format!("{APP}5phaseSdvp")): 0.25}]));
    same!(made4["gaps"], []);
    same!(made4["programs"], [{"effect": "color", "function": "glow", "library": "default", "arguments": [floats(json!([3])), floats(json!([8, 4]))]}, {"effect": "distortion", "function": "wave", "library": "default", "arguments": [floats(json!([0.25])), floats(json!([6, 14]))], "maxSampleOffset": [6, 0]}]);
}

#[test]
fn every_kind_of_argument_with_the_platforms_colors_in_the_given() {
    let values = json!({(&format!("{APP}3url10Foundation3URLVvp")): "/a.metallib", (&format!("{APP}4data10Foundation4DataVvp")): "/b"});
    let made5 = runs("all", json!([values]))["programs"].clone();
    same!(made5[0]["library"], "url:/a.metallib");
    same!(made5[0]["arguments"], [{"kind": "floatArray", "values": [1, -2.5, 3]}, floats(json!([3, 5])), floats(json!([5, 6])), floats(json!([1, 2, 3])), floats(json!([1, 2, 3, 4])), {"kind": "colorArray", "colors": ["#ff383cff", "#808080ff"]}, {"kind": "color", "color": "#ff383c80"}]);
    same!(
        runs("all", json!([values, {"colorScheme": "dark"}]))["programs"][0]["arguments"][6]["color"],
        "#ff424580"
    );
    same!(
        runs("all", json!([values, light(), "iOS"]))["programs"][0]["arguments"][0],
        made5[0]["arguments"][0]
    );
    says(
        &json!(joined_by(
            &each_of(
                &flat(&each_of(&uses(&values, json!({}), undef()), |row6| {
                    row6["gaps"].clone()
                })),
                |row7| row7["reason"].clone()
            ),
            ","
        )),
        &["colorScheme"],
    );
    same!(runs("raw", json!([values]))["programs"][0], {"effect": "color", "function": "raw", "library": "data:/b", "arguments": [{"kind": "data", "path": "/b"}]});
}

#[test]
fn what_only_the_running_app_knows_is_a_gap_with_the_key_that_fills() {
    let open = flat(&each_of(&uses(undef(), undef(), undef()), |row8| {
        row8["gaps"].clone()
    }));
    same!(
        each_of(
            &keep(&open, |row9| row9["at"]
                .as_str()
                .is_some_and(|at| at.starts_with(APP))),
            |row10| slice(&row10["at"], (size(&json!(APP))) as isize, None)
        ),
        [
            "5phaseSdvp",
            "3url10Foundation3URLVvp",
            "4data10Foundation4DataVvp"
        ]
    );
    let width = find(&open, |row11| {
        word(&row11["reason"]).contains("one of the running app")
    });
    same!(
        runs("wide", json!([{(word(&width["at"])): 120}]))["programs"][0]["arguments"],
        [floats(json!([120]))]
    );
    assert!(
        list(&open)
            .iter()
            .any(|row12| word(&row12["reason"]).contains("changes while the app runs"))
    );
    assert!(
        list(&open)
            .iter()
            .any(|row13| word(&row13["reason"]).contains("given when the app runs"))
    );
    assert!(
        list(&open)
            .iter()
            .any(|row14| word(&row14["reason"]).contains("the app's own and takes the shader"))
    );
}

#[test]
fn a_use_without_its_library_pictures_or_content_does_not_run_and() {
    let given = json!({"appPlatform": "iOS", "libraries": {"default": "/a.metal"}, "width": 1, "height": 1, "scale": 1});
    says(
        &run_use(runs("stamp", json!([])), &given)["reason"],
        &["the picture dots"],
    );
    says(
        &run_use(runs("ramp", json!([])), &given)["reason"],
        &["a picture of the content"],
    );
    says(
        &run_use(
            runs("checks", json!([])),
            with(given.clone(), json!({"libraries": {}})),
        )["reason"],
        &["the library default"],
    );
    says(
        &run_use(
            find(&uses(undef(), undef(), undef()), |row15| {
                truthy(&json!(size(&row15["gaps"])))
            }),
            &given,
        )["reason"],
        &["state of the app"],
    );
}

#[test]
fn the_rules_name_each_symbol_once() {
    let usrs = each_of(&rules()["symbols"], |row16| row16["usr"].clone());
    same!(distinct(&usrs), size(&usrs));
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs the Swift compiler of a Mac")]
fn the_recorded_tree_is_what_the_compiler_of_this_mac_writes() {
    let source = root().join("fixtures/native-shaders/calls.swift");
    let found = |trees: &V| {
        let given = json!({"platform": "macOS", "environment": light()});
        swift::uses(trees, &given, rules())
    };
    for platform in ["macOS", "iOS"] {
        let given = json!({"sources": [source], "platform": platform});
        let trees_of_mac = swift::trees(&given).expect("Swift typed tree");
        same!(
            trees_of_mac,
            script("swift-ast.mjs#typedTrees", json!([given]))
        );
        check(&found(&trees_of_mac), &found(trees()), platform);
    }
}
