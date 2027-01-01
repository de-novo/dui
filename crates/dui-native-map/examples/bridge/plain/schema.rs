//! The check of what the converters write, with the validator of the repository checks.
use super::*;
use serde_json::{Number, Value as Json};
use std::sync::LazyLock;

#[path = "../../../../../tools/check/src/json_schema/mod.rs"]
// The repository checks also ask its tests for the names of the properties.
#[cfg_attr(test, expect(dead_code))]
mod json_schema;
use json_schema::Schema;

static SCHEMA: LazyLock<Schema> = LazyLock::new(|| {
    let schema = include_str!("../../../../../schemas/source-model.v1.schema.json");
    let schema = serde_json::from_str(schema).expect("the schema is JSON");
    Schema::new(schema, false).expect("a schema that the validator knows")
});

/// The JSON of a value, or nothing when a part of it has none: a member without a value, a number
/// that is not finite, an operation. The converters never write such a part.
fn stated(v: &Value) -> Option<Json> {
    Some(match v {
        Value::Record(_) => {
            let fields = v.fields().into_iter();
            let fields = fields.map(|(name, item)| Some((name.to_string(), stated(&item)?)));
            Json::Object(fields.collect::<Option<_>>()?)
        }
        Value::List(_) => Json::Array(v.items().iter().map(stated).collect::<Option<_>>()?),
        Value::Number(number) => Json::Number(Number::from_f64(*number)?),
        Value::Missing | Value::Operation(_) => return None,
        v => v.json(),
    })
}
/// Why a value does not follow a definition of the source model.
pub(super) fn problems(definition: &str, v: Js) -> Vec<String> {
    let Some(v) = stated(&value(v)) else {
        return vec!["data holds a value that JSON cannot say".into()];
    };
    let made = SCHEMA.problems(&format!("/$defs/{definition}"), &v);
    made.unwrap_or_else(|missing| vec![missing])
}

/// The checks that the converter asks for.
pub(super) fn apply(op: &str, a: Js, b: Js) -> Outcome {
    match op {
        "source" => Ok(boolean(problems("styleSource", a).is_empty())),
        "validate" => {
            let definition = if equal(a, text("style")) {
                "styleDeclaration"
            } else {
                "unresolvedStyle"
            };
            let found = problems(definition, b);
            if found.is_empty() {
                return Ok(NONE);
            }
            Err(failure("Error", text(&found.join(", "))))
        }
        _ => Err(actions::unknown(op)),
    }
}

/// Compare with the verdicts of the validator that Node used. Each line of the file has a
/// definition, whether Node accepted the value, and the value.
#[test]
#[ignore = "needs a recording of verdicts in DUI_VERDICTS"]
fn recorded_verdicts_are_the_same() {
    let file = std::env::var("DUI_VERDICTS").expect("the path of the recording");
    let file = std::fs::read_to_string(file).expect("a recording");
    let lines: Vec<_> = file.lines().collect();
    let differ: Vec<String> = std::thread::scope(|threads| {
        let parts: Vec<_> = lines
            .chunks(lines.len().div_ceil(4))
            .map(|part| {
                threads.spawn(move || {
                    let differs = |line: &&&str| {
                        let row: Json = serde_json::from_str(line).expect("a verdict");
                        let definition = row[0].as_str().expect("a definition");
                        let refused = scope(&[marked(&row[2])], |v| problems(definition, v[0]));
                        row[1] != refused.is_empty()
                    };
                    let part = part.iter().filter(differs);
                    part.map(|line| (*line).to_owned()).collect::<Vec<_>>()
                })
            })
            .collect();
        let made = parts.into_iter().map(|part| part.join().expect("a part"));
        made.flatten().collect()
    });
    // What JSON cannot say is refused here, also where Node let it pass.
    let beyond = |line: &&String| line.contains("\"$undefined\"") || line.contains("\"$number\"");
    let (beyond, plain): (Vec<_>, Vec<_>) = differ.iter().partition(beyond);
    for line in plain.iter().take(20) {
        println!("{}", line.chars().take(1500).collect::<String>());
    }
    println!("{} refused only here, beyond JSON", beyond.len());
    assert!(
        beyond
            .iter()
            .all(|line| line.split(',').nth(1) == Some("true"))
    );
    println!("{} verdicts, {} differ", lines.len(), plain.len());
    assert!(plain.is_empty());
}
