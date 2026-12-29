use super::*;

const LIGHT: &str = "#ffffff";
fn scenes(light: F, dark: F) -> F {
    obj! { light: obj! { measured: light }, dark: obj! { measured: dark } }
}

#[test]
fn a_case_of_the_mac_takes_the_system_colors_of_the_iphone() {
    let device = |tint: &str, cases: F| {
        let color = |light: &str, dark: &str| obj! { light: light, dark: dark };
        obj! { system: obj! {}, colors: obj! { tintColor: color(tint, "#0091ff"), systemBackground: color(LIGHT, "#000000") }, cases: cases }
    };
    let probes = |light: &str| {
        scenes(
            obj! { fill: obj! { color: light, x: 4 }, other: "#123456" },
            obj! { fill: obj! { color: "#0091ff" } },
        )
    };
    let label = |color: F| obj! { text: "Go", color: color };
    let parts = obj! { labels: [label(obj! { light: "#0088ff", dark: "#0091ff" }), label(obj! { light: "#0088ff", dark: "#000001" })] };
    let mac = obj! {
        page: obj! { kind: "tab-bar", scenes: probes("#0088ff"), parts: parts },
        both: obj! { kind: "link", scenes: probes("#0088ff") },
    };
    let phone = obj! {
        both: obj! { kind: "link", scenes: probes("#777777") },
        // The bare runtime draws no glass, so this answer does not count.
        page: obj! { kind: "tab-bar", scenes: probes("#777777") },
        more: obj! { kind: "link", scenes: probes("#888888") },
    };
    let made = phone::on_phone(&device("#0088ff", mac), &device("#ff0000", phone), &obj! {})
        .expect("merged");
    let names: Vec<_> = made
        .at("cases")
        .pairs()
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["page", "both", "more"]);
    let fill = |id: &str| {
        made.at("cases")
            .at(id)
            .at("scenes")
            .at("light")
            .at("measured")
            .at("fill")
            .clone()
    };
    assert_eq!(fill("page"), obj! { color: "#ff0000", x: 4 });
    assert_eq!(fill("both").at("color").text(), Some("#777777"));
    let labels = made.at("cases").at("page").at("parts").at("labels").items();
    assert_eq!(labels[0].at("color").string("light"), Some("#ff0000"));
    // Only both colors of a pair together are the system's.
    assert_eq!(labels[1].at("color").string("light"), Some("#0088ff"));
    assert_eq!(
        made.at("colorsOfMac").at("tintColor").string("light"),
        Some("#0088ff")
    );
}

#[test]
fn a_case_of_the_iphone_takes_knobs_clearer_fonts_and_the_inactive_window_of_the_mac() {
    let knob = |color: &str| obj! { x: 2, color: color };
    let word = |size: f64, distance: f64| obj! { fontSize: size, lineHeight: 20., weight: "regular", distance: distance };
    let own = || obj! { track: obj! { color: "#eeeeee" }, word: word(10., 0.4), fill: "#010101" };
    let of_mac = |fill: &str, track: &str| obj! { knob: knob("#fefefe"), track: obj! { color: track }, word: word(12., 0.1), fill: fill };
    let mut mac_scenes = scenes(of_mac("#020202", "#aaaaaa"), of_mac("#020202", "#aaaaaa"));
    mac_scenes.put(
        "light-inactive",
        obj! { measured: of_mac("#030303", "#bbbbbb") },
    );
    let colors = || obj! { systemBackground: obj! { light: LIGHT, dark: "#000000" } };
    let device = |scenes: F| obj! { system: obj! {}, colors: colors(), cases: obj! { "switch": obj! { kind: "switch", scenes: scenes } } };
    let page = obj! { cases: obj! { page: obj! { stands: "switch", scenes: scenes(obj! { knob: "#abcdef" }, obj! {}) } } };
    let made =
        phone::on_phone(&device(mac_scenes), &device(scenes(own(), own())), &page).expect("merged");
    let probe = |scene: &str, name: &str| {
        made.at("cases")
            .at("switch")
            .at("scenes")
            .at(scene)
            .at("measured")
            .at(name)
            .clone()
    };
    assert_eq!(probe("light", "knob"), knob("#abcdef"));
    assert_eq!(probe("dark", "knob"), knob("#fefefe"));
    assert_eq!(probe("light", "word").at("fontSize").number(), Some(12.));
    assert_eq!(probe("light", "word").at("lineHeight").number(), Some(24.));
    assert_eq!(probe("light", "fill").text(), Some("#010101"));
    assert_eq!(probe("light-inactive", "fill").text(), Some("#030303"));
    assert_eq!(
        probe("light-inactive", "track").string("color"),
        Some("#bbbbbb")
    );
    // The Mac has no inactive window in the dark here.
    assert_eq!(
        probe("dark-inactive", "track").string("color"),
        Some("#eeeeee")
    );
}

#[test]
fn a_missing_file_or_measurement_is_named() {
    let error = |files: F| table(&files).expect_err("incomplete files");
    assert_eq!(error(obj! {}), "no measured file mac");
    assert_eq!(error(obj! { mac: obj! {} }), "no measured file panels");
    assert_eq!(
        error(obj! { mac: obj! {}, panels: obj! {} }),
        "tintColor: missing text field light"
    );
}

#[test]
fn the_look_of_the_mac_has_every_kind_but_those_that_only_an_iphone_shapes() {
    let files = F::Record(
        MEASURED
            .map(|(name, file)| {
                let path = format!(
                    "{}/../../rules/controls/measured/{file}.v1.json",
                    env!("CARGO_MANIFEST_DIR")
                );
                let source = std::fs::read(path).expect("measured file");
                (
                    name.to_owned(),
                    serde_json::from_slice(&source).expect("measured facts"),
                )
            })
            .into(),
    );
    let [mac, phone] =
        [table_of_mac(&files), table(&files)].map(|look| look.expect("look of UIKit"));
    let only: Vec<_> = phone
        .at("controls")
        .pairs()
        .iter()
        .map(|(kind, _)| kind)
        .filter(|kind| !mac.at("controls").has(kind))
        .collect();
    assert!(
        only.iter()
            .all(|kind| phone::SHAPED_BY_PHONE.contains(&kind.as_str())),
        "{only:?}"
    );
    assert!(!only.is_empty());
}
