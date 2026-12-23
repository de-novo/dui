//! The role an element plays in a component.

use super::source::Origin;
use serde::{Deserialize, Serialize};

/// A platform-neutral element kind, independent of the source tag spelling.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ElementRole {
    Container,
    Text,
    Image,
    Button,
    TextField,
    List,
    ListItem,
    Scroll,
    Link,
    RouteOutlet,
}

/// Provenance for an adapter-assigned element `role`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ElementRoleProvenance {
    pub origin: Origin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
}
