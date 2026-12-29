//! Keep a converted pair in the regular workspace suite, which has no WASM
//! converter prerequisite. The example test exercises fresh conversion of every case.
#[path = "../examples/react_native_yoga/replay.rs"]
mod replay;
use replay::{Frames, geometry, same};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

#[test]
fn rtl_edge_and_axis_control_in_the_converted_view_tree() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join(".github/pr-evidence/react-native-layout");
    let oracle: BTreeMap<String, Frames> = serde_json::from_str(include_str!(
        "../../../scripts/platforms/react-native-host/yoga-viewports.json"
    ))
    .expect("measured Yoga frames");
    let source: Value =
        serde_json::from_slice(&fs::read(dir.join("resolved-views.json")).expect("capture input"))
            .expect("View inputs");
    let layout = |name: &str| {
        let model: Value = serde_json::from_slice(
            &fs::read(dir.join(format!("{name}.json"))).expect("captured v1 model"),
        )
        .expect("converted tree");
        let actual = geometry(&source[name], &model);
        assert!(same(&actual, &oracle[name]), "{name}: {actual:?}");
        actual
    };
    let full = layout("rtl-edges-390");
    for edge in ["marginStart", "marginTop"] {
        let omitted = layout(&format!("rtl-edges-390-without-{edge}"));
        assert!(
            !same(&full, &omitted),
            "{edge} must affect the converted geometry"
        );
    }
}
