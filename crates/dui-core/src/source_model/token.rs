//! Design tokens.

use super::declaration::StyleSyntax;
use super::source::Location;
use super::value::StyleValue;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A named design token. The name is kept as written so it can become a design variable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Token {
    pub id: String,
    pub name: String,
    pub group: TokenGroup,
    pub value: StyleValue,
    /// Values per mode, such as `dark`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub modes: BTreeMap<String, StyleValue>,
    pub syntax: StyleSyntax,
    /// Where a project defines the token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
    /// Package that defines the token, for framework defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TokenGroup {
    Color,
    Spacing,
    Typography,
    Radius,
    Size,
    Other,
}
