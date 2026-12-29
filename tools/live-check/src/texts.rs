//! Compares two models.

use serde_json::Value;
use std::collections::BTreeMap;

/// The first place where two values differ, with what they have there.
pub fn difference(one: &Value, other: &Value) -> Option<String> {
    let mut found = Vec::new();
    collect(one, other, String::new(), &mut found);
    found
        .into_iter()
        .next()
        .map(|(place, what)| format!("{place}: {what}"))
}

/// Every place where two values differ. Places that are alike but for a position in a list are one
/// line, with how many there are and what the first one has.
pub fn differences(one: &Value, other: &Value) -> Vec<String> {
    let mut found = Vec::new();
    collect(one, other, String::new(), &mut found);
    let mut kinds: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for (place, what) in found {
        let is_position = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        let kind: Vec<_> = place
            .split('/')
            .map(|part| {
                if !part.is_empty() && is_position(part) {
                    "*"
                } else {
                    part
                }
            })
            .collect();
        // The same field at another depth of the tree is the same kind.
        let kind = kind.join("/").replace("/children/*", "");
        kinds
            .entry(kind)
            .or_insert((0, format!("{place}: {what}")))
            .0 += 1;
    }
    kinds
        .into_iter()
        .map(|(kind, (count, first))| format!("{count} x {kind}, first {first}"))
        .collect()
}

fn collect(one: &Value, other: &Value, place: String, found: &mut Vec<(String, String)>) {
    match (one, other) {
        (Value::Array(one), Value::Array(other)) if one.len() == other.len() => {
            for (index, (one, other)) in one.iter().zip(other).enumerate() {
                collect(one, other, format!("{place}/{index}"), found);
            }
        }
        (Value::Object(one), Value::Object(other)) if one.keys().eq(other.keys()) => {
            for (name, one) in one {
                collect(one, &other[name], format!("{place}/{name}"), found);
            }
        }
        (one, other) if one == other => {}
        (one, other) => {
            let short = |value: &Value| value.to_string().chars().take(200).collect::<String>();
            found.push((place, format!("{} and {}", short(one), short(other))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_difference_is_named_and_like_ones_are_counted() {
        let one = json!({"root": {"children": [{"a": 1, "b": 2}, {"a": 1, "b": 2}]}, "c": [1]});
        let other = json!({"root": {"children": [{"a": 3, "b": 2}, {"a": 4, "b": 5}]}, "c": []});
        assert_eq!(
            differences(&one, &other),
            [
                "1 x /c, first /c: [1] and []",
                "2 x /root/a, first /root/children/0/a: 1 and 3",
                "1 x /root/b, first /root/children/1/b: 2 and 5",
            ]
        );
        assert_eq!(difference(&one, &other).as_deref(), Some("/c: [1] and []"));
        assert!(differences(&one, &one).is_empty());
    }
}
