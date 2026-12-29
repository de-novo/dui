//! Recorded drawing calls from the tools that run a platform's own drawing beside them.
use dui_native_map::{
    FactValue,
    drawing::calls::{Size, convert},
};
use serde::Deserialize;
use serde_json::{Value as V, json};

#[derive(Deserialize)]
pub struct Calls {
    #[serde(default)]
    facts: Vec<FactValue>,
    #[serde(default)]
    width: Option<f64>,
    #[serde(default)]
    height: Option<f64>,
    source: Option<String>,
}
impl Calls {
    /// The drawing, or the reason why there is none as a text.
    pub fn reply(&self) -> V {
        let size = Size {
            width: self.width.unwrap_or(f64::NAN),
            height: self.height.unwrap_or(f64::NAN),
        };
        match convert(&self.facts, size, self.source.as_deref()) {
            Err(reason) => json!(reason),
            Ok(drawing) => {
                let mut drawing = json!(drawing);
                recorded(&mut drawing);
                drawing
            }
        }
    }
}
/// A line without dashes has no phase in the records of the hosts.
fn recorded(v: &mut V) {
    match v {
        V::Array(items) => items.iter_mut().for_each(recorded),
        V::Object(fields) => {
            if !fields.contains_key("dash") {
                fields.remove("dashOffset");
            }
            fields.values_mut().for_each(recorded)
        }
        V::Null | V::Bool(_) | V::Number(_) | V::String(_) => {}
    }
}
