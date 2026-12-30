//! The Core Image filters that an app runs, from the tree of the Swift compiler.
use super::*;

const FIXTURES: &str = "fixtures/native-core-image";
fn rules() -> &'static V {
    read("rules/input/core-image.v1.json")
}
fn cases() -> &'static V {
    &read("fixtures/native-core-image/drawings.json")["cases"]
}
fn names() -> V {
    json!([
        "typed",
        "named",
        "parameters",
        "code",
        "steps",
        "applied",
        "moved",
        "masked",
        "bars",
        "plain",
        "state",
        "passedOn"
    ])
}
const BLUR: &str = "s:3App8PicturesC4blurSdvp";
fn uses(trees: impl Js, values: impl Js) -> V {
    let trees = preset(trees, read("fixtures/native-core-image/calls.json"));
    let values = preset(values, json!({}));
    object(
        &list(&swift::uses(
            &trees,
            &json!({"platform":"macOS","values":values}),
            rules(),
        ))
        .iter()
        .enumerate()
        .map(|(at, use_)| {
            let at = at as f64;
            json!([names()[(at) as usize], use_])
        })
        .collect::<V>(),
    )
}
fn record(name: impl Js) -> V {
    let name = json!(name);
    cases()[word(&name)]["commands"][0]["image"]["execution"].clone()
}
fn dots() -> V {
    json!({"kind": "image", "name": "dots.png", "bundle": "default"})
}
#[test]
fn a_filter_has_the_inputs_the_app_sets_by_property_by_key_and_by() {
    let all = uses(undef(), undef());
    same!(all["typed"]["programs"], [{"function": "CISepiaTone", "inputs": {"inputImage": dots(), "inputIntensity": {"kind": "float", "values": [0.8]}}}]);
    same!(all["named"]["programs"][0]["inputs"]["inputCenter"], {"kind": "floatArray", "values": [10, 4]});
    same!(all["parameters"]["programs"][0]["inputs"]["inputIntensity"], {"kind": "float", "values": [1.5]});
    same!(all["code"]["programs"][0]["inputs"], {"inputMessage": {"kind": "data", "base64": "ZHVp"}, "inputCorrectionLevel": {"kind": "text", "text": "Q"}});
    same!(all["masked"]["programs"][0]["inputs"]["inputColor0"], {"kind": "floatArray", "values": [1, 1, 1, 1]});
}

#[test]
fn methods_of_an_image_are_filters_that_read_the_results_before_them() {
    let made2 = uses(undef(), undef())["steps"].clone();
    same!(
        each_of(&made2["programs"], |program| program["function"].clone()),
        [
            "CIConstantColorGenerator",
            "CICrop",
            "CIAffineClamp",
            "CIGaussianBlur",
            "CICrop",
            "CISourceOverCompositing"
        ]
    );
    same!(made2["programs"][4]["inputs"], {"inputImage": {"kind": "result", "program": 3}, "inputRectangle": {"kind": "extent", "of": dots()}});
    same!(made2["programs"][5]["inputs"], {"inputImage": {"kind": "result", "program": 1}, "inputBackgroundImage": {"kind": "result", "program": 4}});
}

#[test]
fn what_the_running_app_decides_stays_open_with_the_key_of_a_value() {
    let made3 = uses(undef(), undef());
    same!(
        json!([made3["state"]["programs"], made3["state"]["gaps"][0]["at"]]),
        [[], BLUR]
    );
    same!(uses(undef(), json!({(BLUR): 3}))["state"]["programs"][0]["inputs"]["inputRadius"], {"kind": "float", "values": [3]});
    says(
        &made3["passedOn"]["gaps"][0]["reason"],
        &["changes while the app runs"],
    );
    says(
        &script(
            "core-image-pictures.mjs#runRecipe",
            json!([{}, &made3["state"], json!({"appPlatform": "macOS"})]),
        )["reason"],
        &["blur is state of the app"],
    );
    says(
        &script(
            "core-image-pictures.mjs#runRecipe",
            json!([
                {},
                &uses(undef(), undef())["typed"],
                json!({"appPlatform": "macOS"})
            ]),
        )["reason"],
        &["need the picture dots.png"],
    );
}

#[test]
fn the_recorded_pictures_are_the_files_that_their_records_name() {
    same!(
        keys(cases()),
        sorted(&keep(&names(), |name| name != "passedOn"))
    );
    for name in list(&keys(cases())) {
        let sha256 = &record(name)["sha256"];
        let file = format!("{FIXTURES}/asset-{}.png", word(sha256));
        check(&json!(sha256_of(&file)), sha256, word(name));
        check(
            &script("core-image-run.mjs#representation", json!([record(name)])),
            &cases()[word(name)],
            word(name),
        );
    }
    let made4 = script(
        "core-image-run.mjs#representation",
        json!([record("typed"), [100, 80], [10, 20, 88, 64]]),
    );
    same!(
        json!([
            made4["width"],
            made4["height"],
            made4["commands"][0]["x"],
            made4["commands"][0]["y"],
            made4["commands"][0]["width"],
            made4["commands"][0]["height"]
        ]),
        [100, 80, 10, 20, 88, 64]
    );
}

#[test]
fn the_rules_name_each_symbol_once_and_only_filters_and_inputs_of_the() {
    let usrs = cat(&[
        each_of(&rules()["symbols"], |row5| row5["usr"].clone()),
        flat(&each_of(&rules()["open"], |one| one["usrs"].clone())),
    ]);
    same!(distinct(&usrs), size(&usrs));
    let filters = &rules()["filters"];
    for name in list(&cat(&[
        values(&rules()["makers"]),
        flat(&each_of(&rules()["symbols"], |row6| {
            or(&row6["filter"], &json!([])).clone()
        })),
    ])) {
        assert!(holds(filters, name), "{}", say(name));
    }
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs the Swift compiler of a Mac")]
fn the_recorded_tree_is_what_the_compiler_of_this_mac_writes() {
    let source = root().join(FIXTURES).join("calls.swift");
    let given = json!({"sources": [source], "platform": "macOS"});
    let trees = swift::trees(&given).expect("Swift typed tree");
    same!(trees, script("swift-ast.mjs#typedTrees", json!([given])));
    same!(uses(trees, undef()), uses(undef(), undef()));
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs the sandbox-exec of a Mac")]
fn a_recipe_runs_once_again_only_when_it_changed_and_says_why_it() {
    let export =
        |name: &str| json!({"$export": format!("scripts/platforms/core-image-run.mjs#{name}")});
    // The pictures of a run are bytes, so the earlier run stays in the host.
    let run = |held: V, program: &V, more: V, earlier: V| {
        let given = with(json!({"appPlatform": "macOS", "programs": [program]}), more);
        json!(["$call", [held, export("runCoreImage"), [{"$ref": "host"}, given, earlier]]])
    };
    let alone = |program: V| run(NULL, &program, json!({}), undef());
    let first = || json!({"$ref": "first"});
    let dots = format!("{FIXTURES}/dots.png");
    let picture = json!({"kind": "image", "path": root().join(&dots)});
    let pixels = json!({"function": "CIPixellate", "inputs": {"inputImage": picture}});
    let color = json!({"kind": "floatArray", "values": [1, 0, 0, 1]});
    let replies = batch(vec![
        json!(["$call", ["host", export("openCoreImageHost"), []]]),
        run(json!("first"), &pixels, json!({}), undef()),
        run(NULL, &pixels, json!({}), first()),
        run(NULL, &pixels, json!({"fromOrigin": true}), first()),
        run(NULL, &pixels, json!({"appPlatform": "iOS"}), first()),
        alone(json!({"function": "CIConstantColorGenerator", "inputs": {"inputColor": color}})),
        alone(json!({"function": "CINothing", "inputs": {}})),
        alone(json!({"function": "CICrop", "inputs": {"inputOther": color}})),
        alone(json!({"function": "CISepiaTone", "inputs": {"inputImage": color}})),
        json!(["$call", [null, {"$ref": "host.close"}, []]]),
    ]);
    for reply in &replies {
        assert!(!known(&reply["error"]), "{reply}");
    }
    let value = |at: usize| &replies[at]["value"];
    let used = &value(1)["execution"]["programs"][0]["inputs"]["inputImage"]["sha256"];
    same!(*used, sha256_of(&dots));
    same!(value(2)["reused"], true);
    assert!(!known(&value(3)["reused"]));
    let [other, earlier] = [3, 1].map(|at| word(&value(at)["execution"]["sha256"]));
    assert_ne!(other, earlier);
    says(&value(4)["execution"]["unverified"], &["nobody compared"]);
    says(&value(5)["reason"], &["has no end"]);
    says(&value(6)["reason"], &["no filter CINothing"]);
    says(&value(7)["reason"], &["no input inputOther"]);
    says(&value(8)["reason"], &["not a picture"]);
}
