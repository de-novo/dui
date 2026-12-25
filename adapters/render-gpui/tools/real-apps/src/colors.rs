//! The colours of each element: the model's beside the computed ones of Chrome. A thin line or
//! a word covers too few pixels to show in a share of the picture.

use crate::model::Paths;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// How far a channel may be off, of 255.
const FAR: u8 = 3;

/// A colour whose channels count for how much of it shows: a clear one is the same in any hue.
fn differs(a: [u8; 4], b: [u8; 4]) -> bool {
    let shown =
        |color: [u8; 4], channel: usize| u16::from(color[channel]) * u16::from(color[3]) / 255;
    a[3].abs_diff(b[3]) > FAR
        || (0..3).any(|channel| shown(a, channel).abs_diff(shown(b, channel)) > u16::from(FAR))
}

fn bytes(value: &Value) -> Option<[u8; 4]> {
    serde_json::from_value(value.clone()).ok()
}

/// The colours of the elements that differ, counted by what they colour, with examples.
/// `elements` are the facts of Chrome, each with its shown `colors`.
pub fn compare(elements: &[Value], paths: &Paths) -> Value {
    let mut compared: BTreeMap<&str, usize> = BTreeMap::new();
    let mut wrong: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for element in elements {
        let Some(path) = element["xpath"].as_str() else {
            continue;
        };
        let Some(own) = paths.colors.get(path) else {
            continue;
        };
        for (part, chrome) in element["colors"].as_object().into_iter().flatten() {
            let Some(chrome) = bytes(chrome) else {
                continue;
            };
            *compared.entry(part).or_default() += 1;
            let dui = own.get(part.as_str());
            let same = match dui {
                Some(Some(color)) => !differs(*color, chrome),
                Some(None) => false,
                None => chrome[3] == 0,
            };
            if !same {
                wrong.entry(part).or_default().push(json!({
                    "xpath": path, "tag": element["tag"], "class": element["class"],
                    "chrome": chrome, "dui": dui, "seen": element["seen"],
                }));
            }
        }
    }
    let counts: BTreeMap<_, _> = wrong
        .iter()
        .map(|(part, rows)| (*part, rows.len()))
        .collect();
    json!({ "compared": compared, "wrong": counts, "lists": wrong })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_another_colour_counts_and_a_clear_one_does_not() {
        let model = json!({"components":[{"root":{
            "id":"q","props":{"data-dui-execution-xpath":{"value":"/q"}},
            "style":[
                {"property":"color","value":{"kind":"color","value":"#101828"}},
                {"property":"borderLeftColor","value":{"kind":"unresolved"}},
                {"property":"background","value":{"kind":"color","value":"#ffffff00"}},
            ],
        }}]});
        let elements = [
            json!({"xpath":"/q","tag":"q","class":"","seen":true,"colors":{
                "text":[16,24,40,255],"left":[229,231,235,255],"background":[0,0,0,0],
            }}),
        ];
        let found = compare(&elements, &Paths::read(&model));
        assert_eq!(found["wrong"], json!({"left":1}));
        assert_eq!(found["compared"], json!({"background":1,"left":1,"text":1}));
    }
}
