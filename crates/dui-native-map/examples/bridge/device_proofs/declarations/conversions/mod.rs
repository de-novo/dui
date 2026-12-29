//! Replay the original platform inputs against the installed converter. Keep
//! the expected model values independent of the implementation's output.
use super::{V, json, run};
use Expectation::{Open, Raw, Resolved, Widget};
mod desktop;
mod layout;
mod paint;
mod registry;
mod text;
mod typography;
mod widgets;

#[derive(Clone, Copy)]
enum Expectation {
    Raw,
    Resolved,
    Open,
    Widget,
}
fn data(s: &str) -> V {
    serde_json::from_str(s).expect("fixture JSON")
}
fn items(v: &V) -> &[V] {
    v.as_array().expect("expected array")
}
fn origin() -> V {
    json!({"syntax":"inline","text":"sample","location":{"file":"a","line":1,"column":1,"start":0,"end":6}})
}
fn styles(row: &V) -> V {
    let mut out = json!({});
    for item in items(&row["style"]) {
        out[item["property"].as_str().expect("property")] = item["value"].clone();
    }
    out
}
fn request(platform: &str, facts: &V, unordered: bool, widget: bool) -> V {
    let from = if widget {
        json!({"syntax":"inline","text":"x","location":{"file":"x","line":1,"column":1,"start":0,"end":1}})
    } else {
        origin()
    };
    let mut inputs = vec![];
    for f in items(facts) {
        let mut input = json!({"platform":platform,"path":f[0],"value":f[1],"from":from});
        if !f[2].is_null() {
            input["unit"] = f[2].clone();
        } else if widget {
            input["unit"] = json!({"$undefined":true});
        }
        if let Some(extra) = f[3].as_object() {
            input.as_object_mut().expect("input").extend(extra.clone());
        }
        inputs.push(input);
    }
    let undefined = json!({"$undefined":true});
    let options = if unordered {
        json!({"unordered":true})
    } else {
        undefined.clone()
    };
    json!(["convertElement", [inputs, undefined, options]])
}
fn replay(cases: &[(Expectation, &str, bool, &str)]) -> Vec<V> {
    let requests = cases
        .iter()
        .map(|(mode, platform, unordered, facts)| {
            request(platform, &data(facts), *unordered, matches!(mode, Widget))
        })
        .collect();
    run(requests)
        .into_iter()
        .zip(cases)
        .map(|(row, (mode, platform, _, facts))| match mode {
            Raw | Widget => row,
            Resolved | Open => {
                let gaps = &row["unresolvedStyle"];
                if matches!(mode, Open) {
                    assert!(!items(gaps).is_empty(), "{platform} {facts}");
                } else {
                    assert!(
                        gaps.is_null() || gaps == &json!([]),
                        "{platform} {facts}: {gaps}"
                    );
                }
                styles(&row)
            }
        })
        .collect()
}
fn last<'a>(list: &'a V, name: &str) -> &'a V {
    items(list)
        .iter()
        .rev()
        .find(|v| v["property"] == name)
        .expect("winning declaration")
}
