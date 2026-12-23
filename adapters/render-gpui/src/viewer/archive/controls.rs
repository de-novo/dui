//! What a reviewer can switch on a card: its declared states, overlays, choices and list counts.

use crate::viewer::value_sets::ListCount;
use dui_core::source_model::{Expr, Slot, TypeRef};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

/// One declared named state for a screen, sourced from `source-inputs.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct DeclaredState {
    pub id: String,
    pub label: String,
    pub is_measured: bool,
    pub is_mock: bool,
    pub slots: BTreeMap<String, Value>,
    pub provenance: Vec<String>,
}

/// One declared overlay/dialog component reachable from a screen via a `present` edge or `#overlay:` route.
#[derive(Clone)]
pub struct DeclaredOverlay {
    pub id: String,
    pub name: String,
    pub route: String,
    pub(super) component: Rc<Value>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChoiceKind {
    Boolean,
    Enum,
    SlotPresence,
}

impl ChoiceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Boolean => "boolean",
            Self::Enum => "enum",
            Self::SlotPresence => "slot",
        }
    }
}

#[derive(Clone)]
pub struct Choice {
    pub name: String,
    pub id: String,
    pub kind: ChoiceKind,
    values: Vec<Value>,
    pub current: Option<Value>,
}

impl Choice {
    pub(super) fn new(
        slot: &Slot,
        branch_values: &[Value],
        outlet_slots: &BTreeSet<String>,
    ) -> Option<Self> {
        let mut current = if let Some(Expr::Literal { value }) = &slot.initial {
            Some(value.clone())
        } else {
            None
        };
        let (kind, values) = match &slot.ty {
            TypeRef::Boolean => (ChoiceKind::Boolean, vec![json!(false), json!(true)]),
            TypeRef::Enum { values } if !values.is_empty() => (ChoiceKind::Enum, values.clone()),
            TypeRef::Node => {
                current = Some(json!("present"));
                (
                    ChoiceKind::SlotPresence,
                    vec![json!("present"), json!("empty")],
                )
            }
            _ if outlet_slots.contains(&slot.id) => {
                current = Some(json!("present"));
                (
                    ChoiceKind::SlotPresence,
                    vec![json!("present"), json!("empty")],
                )
            }
            TypeRef::String | TypeRef::Number | TypeRef::Unknown { .. }
                if !branch_values.is_empty() =>
            {
                let mut collected = Vec::new();
                if let Some(init) = &current
                    && is_scalar(init)
                {
                    collected.push(init.clone());
                }
                for val in branch_values {
                    if is_scalar(val) && !collected.contains(val) {
                        collected.push(val.clone());
                    }
                }
                if collected.len() < 2 {
                    return None;
                }
                (ChoiceKind::Enum, collected)
            }
            TypeRef::Enum { .. }
            | TypeRef::String
            | TypeRef::Number
            | TypeRef::Array { .. }
            | TypeRef::Object { .. }
            | TypeRef::Function
            | TypeRef::Unknown { .. } => return None,
        };
        Some(Self {
            name: slot.name.clone(),
            id: slot.id.clone(),
            kind,
            values,
            current,
        })
    }

    pub fn values(&self) -> &[Value] {
        &self.values
    }

    pub fn cycle(&mut self) {
        let next = self
            .values
            .iter()
            .position(|v| Some(v) == self.current.as_ref())
            .map_or(0, |i| (i + 1) % self.values.len());
        self.current = Some(self.values[next].clone());
    }

    pub fn set_index(&mut self, index: usize) {
        if let Some(value) = self.values.get(index) {
            self.current = Some(value.clone());
        }
    }

    pub fn set_if_valid(&mut self, value: &Value) {
        if self.values.contains(value) {
            self.current = Some(value.clone());
        }
    }

    pub fn set_str(&mut self, raw: &str) -> bool {
        let trimmed = raw.trim();
        let target = match self.kind {
            ChoiceKind::Boolean => match trimmed.to_ascii_lowercase().as_str() {
                "true" | "1" | "on" => Some(Value::Bool(true)),
                "false" | "0" | "off" => Some(Value::Bool(false)),
                _ => None,
            },
            ChoiceKind::SlotPresence => match trimmed.to_ascii_lowercase().as_str() {
                "present" | "true" | "filled" => Some(json!("present")),
                "empty" | "false" | "none" | "null" => Some(json!("empty")),
                _ => None,
            },
            ChoiceKind::Enum => self
                .values
                .iter()
                .find(|v| Self::display_value(v) == trimmed)
                .cloned(),
        };
        if let Some(val) = target
            && self.values.contains(&val)
        {
            self.current = Some(val);
            true
        } else {
            false
        }
    }

    pub fn display_value(value: &Value) -> String {
        value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned)
    }
}

/// Interactive list-count control discovered from a `Node::List` on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct ListControl {
    pub id: String,
    pub name: String,
    pub source_slot: Option<String>,
    pub item_name: String,
    pub item_type: TypeRef,
    pub schema_known: bool,
    pub count: ListCount,
    pub user_override: bool,
    pub(super) initial_items: Option<Vec<Value>>,
}

impl ListControl {
    pub(super) fn source_items<'a>(
        &'a self,
        state: Option<&'a DeclaredState>,
    ) -> Option<&'a Vec<Value>> {
        state
            .and_then(|s| s.slots.get(self.source_slot.as_ref()?))
            .and_then(Value::as_array)
            .or(self.initial_items.as_ref())
    }

    pub(super) fn restore_source(&mut self, state: Option<&DeclaredState>) {
        self.count = ListCount::from_len(self.source_items(state).map_or(1, Vec::len));
        self.user_override = false;
    }

    pub fn item_count(&self, state: Option<&DeclaredState>) -> usize {
        if !self.user_override
            && let Some(items) = self.source_items(state)
        {
            return items.len();
        }
        self.count.count()
    }

    pub fn set_count(&mut self, count: ListCount) {
        self.count = count;
        self.user_override = true;
    }
}

pub(super) fn is_scalar(value: &Value) -> bool {
    value.is_string() || value.is_number() || value.is_boolean()
}
