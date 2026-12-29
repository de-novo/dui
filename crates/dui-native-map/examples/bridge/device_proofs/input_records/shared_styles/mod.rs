//! Converter contracts shared by desktop and mobile input inventories.
use super::{V, json, run};
use std::{fs, path::PathBuf, process::Command};
mod catalog;
mod placement;
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn read(path: &str) -> V {
    serde_json::from_slice(&fs::read(root().join(path)).expect("fixture")).expect("JSON")
}
fn list(v: &V) -> &[V] {
    v.as_array().expect("list")
}
fn from() -> V {
    json!({"syntax":"inline","text":"opacity: input","location":{"file":"example.tsx","line":1,"column":1,"start":0,"end":14}})
}
fn fact(input: &str, value: V, unit: Option<&str>) -> V {
    let (platform, path) = input.split_once('/').expect("qualified input");
    let unit = unit.map_or_else(|| json!({"$undefined":true}), |u| json!(u));
    json!({"platform":platform,"path":path,"value":value,"unit":unit,"from":from()})
}
fn convert(facts: Vec<V>) -> V {
    json!(["convertElement", [facts]])
}

#[test]
fn gpui_defaults_and_explicit_border_order() {
    let input = |name: &str, value: V| fact(&format!("GPUI/Style.{name}"), value, None);
    let direction = input("flex_direction", json!("ColumnReverse"));
    let widths = input("border_widths", json!({"left":{"value":7,"unit":"px"}}));
    let flex = input("display", json!("Flex"));
    let ink = input("border_color", json!([8, 16, 32, 128]));
    let dashed = input("border_style", json!("Dashed"));
    let results = run(vec![
        convert(vec![direction.clone(), widths.clone()]),
        convert(vec![
            direction.clone(),
            widths.clone(),
            flex.clone(),
            ink.clone(),
            dashed.clone(),
        ]),
        convert(vec![flex, dashed, ink, widths, direction]),
    ]);
    let mut expected = json!({"direction":"column-reverse","display":"block","borderLeftWidth":7,"borderStyle":"solid","borderColor":"#00000000","foregroundLayers":"border"});
    for (index, row) in results.iter().enumerate() {
        if index == 1 {
            expected["display"] = json!("flex");
            expected["pixelSnapping"] = json!("round");
            expected["borderStyle"] = json!("dashed");
            expected["borderColor"] = json!("#08102080");
        }
        assert_eq!(row["unresolvedStyle"], json!([]));
        let mut actual = json!({});
        for entry in list(&row["style"]) {
            actual[entry["property"].as_str().expect("property")] = entry["value"]["value"].clone();
        }
        assert_eq!(actual, expected);
    }
}
#[test]
fn word_spacing_and_transform_winners_preserve_sources() {
    let spacing = "Flutter/painting.TextStyle.wordSpacing";
    let mut second = from();
    second["location"] = json!({"file":"example.tsx","line":2,"column":1,"start":20,"end":34});
    let later = |name: &str, n: i32| {
        let mut item = fact(name, json!(n), None);
        item["from"] = second.clone();
        item
    };
    let rows = run(vec![
        convert(vec![
            fact(spacing, json!(-2), Some("dp")),
            fact(spacing, json!(4), Some("sp")),
        ]),
        convert(vec![
            fact("Qt/Item.rotation", json!(30), None),
            later("Qt/Item.scale", 2),
            later("Qt/Item.rotation", 45),
        ]),
    ]);
    assert_eq!(
        rows[0]["style"],
        json!([
            {"property":"wordSpacing","value":{"kind":"length","unit":"dp","value":-2},"from":from()},
            {"property":"wordSpacing","value":{"kind":"unresolved","text":"opacity: input","reason":"Unresolved native style value or unit"},"from":from()}
        ])
    );
    assert_eq!(list(&rows[0]["unresolvedStyle"]).len(), 1);
    assert_eq!(rows[1]["unresolvedStyle"], json!([]));
    assert_eq!(
        rows[1]["style"],
        json!([{"property":"transform","from":second,"value":{"kind":"transforms","operations":[{"scale":{"x":2,"y":2}},{"rotate":{"degrees":45}}]}}])
    );
}
#[test]
fn invalid_provenance_fails_at_the_live_converter() {
    use std::{io::Write, process::Stdio};
    let mut invalid = fact("Qt/Item.opacity", json!(1), None);
    invalid["from"] = json!({});
    let mut child = Command::new("node")
        .arg("adapters/native-map/widget-proofs.mts")
        .current_dir(root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("proof host");
    writeln!(
        child.stdin.take().expect("stdin"),
        "{}",
        json!([convert(vec![invalid])])
    )
    .expect("request");
    let output = child.wait_with_output().expect("invalid source");
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && message.contains("Invalid native"),
        "{message}"
    );
}
