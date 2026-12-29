//! The reference host's sampling coordinates in points relative to each
//! panel. Keep the case and probe order used by the recorded measurements.
use super::record::{Value, record};
macro_rules! items {
    ($($item:expr),* $(,)?)=>{ Value::List(vec![$(Value::from($item)),*]) };
}
mod bar;
mod column;
mod knob;
mod menu;
mod panels;
mod paste;
mod popover;
mod sheet;
pub(super) use column::cases as tablet;
pub(super) use panels::cases as phone;
fn page_colors() -> Value {
    record![("light", "#ffffff"), ("dark", "#000000")]
}
fn concat(groups: &[Value]) -> Value {
    Value::List(
        groups
            .iter()
            .flat_map(|v| v.items().iter().cloned())
            .collect(),
    )
}

#[test]
fn recorded_probes_match_the_host_tables() -> super::Result {
    for (device, cases) in [("ios", phone()), ("ipad", tablet())] {
        let path = super::root().join(format!("rules/controls/measured/{device}-panels.v1.json"));
        let table: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
        for (id, observed) in table["cases"].as_object().expect("recorded cases") {
            let case = &cases[id];
            assert_eq!(case["kind"].text(), observed["kind"].as_str(), "{id}");
            let points = observed["points"].as_object().expect("recorded points");
            assert_eq!(case["points"].fields().len(), points.len(), "{id}");
            for (key, coords) in case["points"].fields() {
                // Decode generated numbers through the same JSON reader as the table.
                let [x, y]: [f64; 2] = serde_json::from_slice(&serde_json::to_vec(coords)?)?;
                assert_eq!(points[key]["x"].as_f64(), Some(x), "{id} {key}");
                assert_eq!(points[key]["y"].as_f64(), Some(y), "{id} {key}");
            }
            for scheme in super::SCHEMES {
                let measured = observed["scenes"][scheme]["measured"]
                    .as_object()
                    .expect("scene probes");
                let mut count = 0;
                for (group, prefix) in [("points", ""), ("marks", ""), ("words", "words.")] {
                    for (name, _) in case[group].fields() {
                        assert!(
                            measured.contains_key(&format!("{prefix}{name}")),
                            "{id} {scheme} {name}"
                        );
                        count += 1;
                    }
                }
                assert_eq!(count, measured.len(), "{id} {scheme}");
            }
        }
    }
    Ok(())
}
