//! The document's own elements: facts and styles.

use super::source::Location;
use super::tree::StyleDeclaration;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn document_element_facts_closed() -> bool {
    true
}

fn document_element_facts_is_closed(closed: &bool) -> bool {
    *closed
}

/// Static facts of one element in the entry HTML document. `classes` is the parsed class
/// attribute as a set; `attributes` includes every static attribute, including `class`.
/// `closed` is false when executable client scripts mean those parsed facts are only the
/// pre-script state rather than a closed runtime proof.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentElementFacts {
    pub tag: String,
    #[serde(
        default = "document_element_facts_closed",
        skip_serializing_if = "document_element_facts_is_closed"
    )]
    pub closed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attributes: BTreeMap<String, String>,
    pub location: Location,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClassDisplay {
    pub class_name: String,
    pub declaration: StyleDeclaration,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentElementStyle {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub style: Vec<StyleDeclaration>,
}
