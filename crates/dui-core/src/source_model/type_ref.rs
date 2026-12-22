//! Types of slots and fields.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum TypeRef {
    Boolean,
    String,
    Number,
    /// A closed set of literal values.
    Enum {
        values: Vec<Value>,
    },
    Array {
        item: Box<TypeRef>,
    },
    /// An object described by an item schema.
    Object {
        schema: String,
    },
    /// UI content passed in (children, `ReactNode`, `@ViewBuilder`).
    Node,
    Function,
    Unknown {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
}
