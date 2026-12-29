//! Tells a picture that was drawn again with the same content from one that shows something else.

use crate::{live::Live, texts::difference};
use dui_core::source_model::unshare_styles;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
};

/// What the viewer draws of a model.
pub const DRAWN: [&str; 2] = ["components", "documentStyle"];

struct Picture {
    number: u64,
    /// The model as it was sent, or nothing when another picture had taken its place already.
    model: Option<String>,
}

/// The pictures of a moment, and what became of them since.
pub struct Before {
    pictures: BTreeMap<String, Picture>,
    /// The pictures that were compared since, by screen.
    compared: BTreeMap<String, u64>,
    /// The screens that were drawn again with the same content.
    again: BTreeSet<String>,
    /// How many conditions had been heard.
    said: usize,
}

impl Before {
    pub fn of(live: &Live) -> Result<Self, Box<dyn Error>> {
        let mut pictures = BTreeMap::new();
        for (name, screen) in &live.screens {
            if let Some(number) = screen.number {
                let model = live.sent(number)?;
                pictures.insert(name.clone(), Picture { number, model });
            }
        }
        Ok(Self {
            pictures,
            compared: BTreeMap::new(),
            again: BTreeSet::new(),
            said: live.said.len(),
        })
    }

    /// Compares every picture that came since, except those of `changed`: an error when one is
    /// gone or shows something else.
    pub fn stays(&mut self, live: &Live, changed: &[String]) -> Result<(), Box<dyn Error>> {
        let others = self
            .pictures
            .iter()
            .filter(|(name, _)| !changed.contains(name));
        for (name, old) in others {
            let number = live.screens.get(name).and_then(|screen| screen.number);
            let number = number.ok_or_else(|| format!("{name} lost its picture"))?;
            if number == old.number || self.compared.get(name) == Some(&number) {
                continue;
            }
            // One that was replaced meanwhile is compared with the next look.
            let Some(new) = live.sent(number)? else {
                continue;
            };
            let old = (old.model.as_deref()).ok_or_else(|| {
                format!("{name} was drawn again, and its picture from before is not known")
            })?;
            if let Some(place) = other_content(old, &new)? {
                return Err(format!("{name} shows something else at {place}").into());
            }
            self.compared.insert(name.clone(), number);
            self.again.insert(name.clone());
        }
        Ok(())
    }

    /// The screens except `changed` that said an error or an old picture since.
    pub fn accused(&self, live: &Live, changed: &[String]) -> Vec<String> {
        let said: BTreeSet<_> = live.said[self.said..]
            .iter()
            .filter(|(name, said)| {
                !changed.contains(name) && !matches!(said.as_str(), "current" | "loading")
            })
            .map(|(name, said)| format!("{name} said {said:?}"))
            .collect();
        said.into_iter().collect()
    }

    /// The needless work: what was drawn again and shows the same.
    pub fn again(&self) -> String {
        let names: Vec<_> = self.again.iter().map(String::as_str).collect();
        match names.as_slice() {
            [] => "no other screen drawn again".to_owned(),
            names => format!(
                "{} drawn again with the same content: {}",
                names.len(),
                names.join(", ")
            ),
        }
    }
}

/// A stylesheet can move when a rule elsewhere is added. Source offsets are evidence
/// for navigation, not a change to the drawing. Keep declarations and their values.
fn omit_offsets(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(omit_offsets),
        Value::Object(fields) => {
            if let Some(Value::Object(location)) = fields.get_mut("location")
                && location.contains_key("file")
                && location.contains_key("start")
                && location.contains_key("end")
            {
                for field in ["start", "end", "line", "column"] {
                    location.remove(field);
                }
            }
            fields.values_mut().for_each(omit_offsets);
        }
        Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Null => {}
    }
}

/// The first place where two sent models draw something else.
fn other_content(one: &str, other: &str) -> Result<Option<String>, Box<dyn Error>> {
    if one == other {
        return Ok(None);
    }
    let read = |text: &str| -> Result<Value, Box<dyn Error>> {
        let mut model = unshare_styles(serde_json::from_str(text)?)?;
        for part in DRAWN {
            omit_offsets(&mut model[part]);
        }
        Ok(model)
    };
    let (one, other) = (read(one)?, read(other)?);
    let mut parts = DRAWN.iter();
    Ok(parts.find_map(|part| {
        difference(&one[*part], &other[*part]).map(|place| format!("{part}{place}"))
    }))
}

#[cfg(test)]
mod tests {
    use super::other_content;
    use serde_json::json;

    #[test]
    fn a_moved_declaration_keeps_its_picture_but_a_new_value_does_not() {
        let model = |end: u32, color: &str| {
            json!({"components":[{"root":{"style":[{"property":"color","value":color,
            "from":{"location":{"file":"built.css","start":0,"end":end}}}]}}]})
            .to_string()
        };
        let first = model(10, "red");
        assert_eq!(
            other_content(&first, &model(20, "red")).expect("offset"),
            None
        );
        assert!(
            other_content(&first, &model(20, "blue"))
                .expect("colour")
                .is_some()
        );
    }

    #[test]
    fn only_what_is_drawn_is_content() {
        let model = |text: &str, time: u32| {
            let components = json!([{"root":{"kind":"text","value":text}}]);
            json!({"components":components,"documentStyle":[],"times":time}).to_string()
        };
        let compare = |one: &str, other: &str| other_content(one, other).expect("two models");
        assert_eq!(compare(&model("a", 1), &model("a", 2)), None);
        assert_eq!(
            compare(&model("a", 1), &model("b", 1)).as_deref(),
            Some("components/0/root/value: \"a\" and \"b\"")
        );
    }
}
