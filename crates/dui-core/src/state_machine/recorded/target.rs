//! DOM eligibility and measured hit testing are separate observations.
//! No hit can be inferred from activation, focus, or a label.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Access {
    Eligible,
    Disabled,
    Invisible,
    PointerEvents,
    Clipped,
    Outside,
    Occluded,
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetAccess {
    pub focus: Access,
    pub pointer: Access,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub slotted: bool,
    /// Tested point in CSS pixels, relative to the document viewport.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[i32; 2]>,
}
impl TargetAccess {
    pub(super) fn valid(&self, disabled: bool) -> bool {
        matches!(
            self.focus,
            Access::Eligible | Access::Disabled | Access::Invisible | Access::Unknown
        ) && (self.focus == Access::Disabled) == disabled
            && (self.pointer == Access::Disabled) == disabled
            && (self.pointer == Access::Invisible) == (self.focus == Access::Invisible)
            && self.point.is_some() == matches!(self.pointer, Access::Eligible | Access::Occluded)
            && self.point.is_none_or(|[x, y]| x >= 0 && y >= 0)
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Omission {
    Inert,
    Hidden,
    Unassigned,
    InaccessibleFrame,
    ClosedShadow,
    Unsupported,
    Limit,
    Address,
    Collision,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OmittedTarget {
    pub reason: Omission,
    pub count: usize,
}
