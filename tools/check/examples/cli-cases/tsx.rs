//! Extract source models from TSX and stylesheets, and compare them with computed browser values.
//!
//! The commands run with an empty `PATH`: extraction needs no installed app or toolchain.
use super::{Case, Path, Result, Value, array, find, fs, json, path, read, string};

mod built;
mod query;
mod sources;

/// Models to check against the published schema in one Ajv process.
#[derive(Default)]
pub(super) struct Models(Vec<(String, Value)>);
impl Models {
    pub fn add(&mut self, name: &str, model: Value) {
        self.0.push((name.to_owned(), model));
    }
    pub fn validate(&self) -> Result {
        use std::io::{Seek, Write};
        let mut input = tempfile::tempfile()?;
        for (_, model) in &self.0 {
            writeln!(input, "{}", json!({ "value": model }))?;
        }
        input.rewind()?;
        let verdicts = super::output(
            super::Command::new("node")
                .args([
                    "scripts/validate-schema.mts",
                    "schemas/source-model.v1.schema.json",
                ])
                .stdin(input),
        )?;
        let verdicts: Vec<_> = verdicts.lines().collect();
        assert_eq!(verdicts.len(), self.0.len(), "one verdict per model");
        for ((name, _), verdict) in self.0.iter().zip(verdicts) {
            ensure!(verdict == "null", "{name} violates the schema: {verdict}");
        }
        Ok(())
    }
}

/// Extracts and collects models of one project.
struct Extractor<'a> {
    c: &'a Case,
    project: &'a Path,
    models: Models,
}
impl<'a> Extractor<'a> {
    fn new(c: &'a Case, project: &'a Path) -> Self {
        Self {
            c,
            project,
            models: Models::default(),
        }
    }
    fn write(&self, file: &str, text: &str) -> Result {
        Ok(fs::write(self.project.join(file), text)?)
    }
    fn text(&self, entry: &str) -> Result<String> {
        let reply = self.c.expect(
            &[("PATH", ""), ("DUI_CHROMIUM", "/absent")],
            &["model", path(self.project), entry],
            0,
        )?;
        Ok(reply.stdout)
    }
    fn extract(&mut self, entry: &str) -> Result<Value> {
        let text = self.text(entry)?;
        self.parse(entry, &text)
    }
    fn parse(&mut self, entry: &str, text: &str) -> Result<Value> {
        let model: Value = serde_json::from_str(text)?;
        self.models.add(entry, model.clone());
        Ok(model)
    }
    /// The declaration's source range must hold exactly its text.
    fn located(&self, declaration: &Value, file: &str) -> Result {
        let from = &declaration["from"];
        assert_eq!(from["location"]["file"], file, "{declaration}");
        assert_eq!(
            source(&self.project.join(file), &from["location"])?,
            string(&from["text"])
        );
        Ok(())
    }
}

fn source(file: &Path, location: &Value) -> Result<String> {
    let offset = |key: &str| {
        location[key]
            .as_u64()
            .and_then(|at| usize::try_from(at).ok())
            .ok_or_else(|| format!("invalid location {location}"))
    };
    let bytes = fs::read(file)?;
    let range = bytes
        .get(offset("start")?..offset("end")?)
        .ok_or_else(|| format!("location outside {}: {location}", file.display()))?;
    Ok(String::from_utf8(range.to_vec())?)
}

/// The first declaration of a property.
fn value<'a>(node: &'a Value, property: &str) -> &'a Value {
    &find(&node["style"], "property", property)["value"]
}
/// Each declaration as its property and value, in cascade order.
fn declarations(node: &Value) -> Value {
    array(&node["style"])
        .iter()
        .map(|item| json!([item["property"], item["value"]]))
        .collect()
}
fn length(value: impl serde::Serialize, unit: &str) -> Value {
    json!({"kind":"length","value":value,"unit":unit})
}
fn keyword(value: &str) -> Value {
    json!({"kind":"keyword","value":value})
}
fn number(value: impl serde::Serialize) -> Value {
    json!({"kind":"number","value":value})
}

/// JSON does not distinguish 2 from 2.0, but serde_json does.
fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        _ => left == right,
    }
}
#[track_caller]
fn assert_same(left: &Value, right: &Value) {
    assert!(same(left, right), "left: {left}\nright: {right}");
}

pub(super) fn check(c: &Case, verify_render: bool) -> Result<Value> {
    let summary = sources::reference(c)?;
    query::check(c)?;
    sources::check(c)?;
    built::check(c, verify_render)?;
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_compare_by_value() {
        assert!(same(&json!({"a":[2, 0.5]}), &json!({"a":[2.0, 0.5]})));
        for other in [
            json!({"a":[2]}),
            json!({"a":[3, 0.5]}),
            json!({"b":[2, 0.5]}),
        ] {
            assert!(!same(&json!({"a":[2, 0.5]}), &other), "{other}");
        }
    }

    #[test]
    fn a_source_range_must_lie_inside_the_file() {
        let file = tempfile::NamedTempFile::new().expect("file");
        fs::write(file.path(), "안녕🌿!").expect("source");
        let at = |start: u32, end: u32| source(file.path(), &json!({"start":start,"end":end}));
        assert_eq!(at(3, 10).expect("range"), "녕🌿");
        assert!(at(0, 99).is_err());
        assert!(at(0, 1).is_err(), "a range must not split a character");
    }
}
