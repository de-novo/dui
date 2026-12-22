//! Shadow slots, their assignment and style sheets.

use serde::{Deserialize, Serialize};

/// Whether a shadow root exposes its tree to outside DOM access. A closed root is still
/// rendering evidence; its omitted content is unknown, never empty.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowRootMode {
    Open,
    Closed,
}

/// The shadow root's slot assignment mode at the observation time (WHATWG DOM).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowSlotAssignment {
    Named,
    Manual,
}

/// How much of the shadow tree this evidence represents. The two projection variants are
/// exact visual facts proved at extraction time; `represented` is complete structure whose
/// scoped rendering may still be unsupported by a reader, and `omitted` is explicitly
/// unknown rather than empty.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowRootProjection {
    Represented,
    DefaultSlot,
    EmptyLiveRegion,
    Omitted,
}

/// Why shadow-tree content is omitted.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowRootOmission {
    Closed,
    Truncated,
    Unsupported,
}

/// Direct slottable assignment for one slot at the observation time. Nested slot
/// redistribution is derived by consumers through the nested root's own slot records.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShadowSlot {
    /// Node identifier of the `slot` element in this root's represented tree.
    pub slot: String,
    /// The slot's normalized name. The empty string is the default slot.
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assigned: Vec<ShadowAssignedNode>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowAssignedNodeKind {
    Element,
    Text,
}

/// One assigned slottable. `node` is the identifier of the direct light child when that
/// child has visible model content. An empty text slottable has no box but still suppresses
/// fallback content, so it is recorded as kind `text` without a node reference.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShadowAssignedNode {
    pub kind: ShadowAssignedNodeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowStyleSheetKind {
    Style,
    Link,
    Adopted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowStyleSheetStatus {
    Readable,
    Failed,
    Unreadable,
}

/// One CSS style sheet in a shadow root's final style-sheet order. `cssText` is the CSSOM
/// serialization at the observation time, bounded by the producing extractor; it is
/// evidence, not executable input. `owner` identifies the style or link element in this
/// root's represented tree. Constructed/adopted sheets have no owner element.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShadowStyleSheet {
    pub kind: ShadowStyleSheetKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    pub status: ShadowStyleSheetStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
