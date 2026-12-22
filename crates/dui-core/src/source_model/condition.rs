//! Pointer and focus interactions a condition may ask for.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Interaction {
    Hover,
    Focus,
    Pressed,
    Disabled,
}
