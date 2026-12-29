//! Native choice state captured at an action boundary. Only stable references
//! and booleans cross the host boundary. Option values and labels stay in the page.
use super::{label, present};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_OPTIONS: usize = 128;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChoiceOption {
    pub target_id: String,
    pub disabled: bool,
    pub selected: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ChoiceState {
    Checkbox {
        checked: bool,
        indeterminate: bool,
    },
    Radio {
        checked: bool,
    },
    Select {
        multiple: bool,
        options: Vec<ChoiceOption>,
        omitted: usize,
    },
}

impl ChoiceState {
    /// The per-page option budget can show a shorter prefix than the
    /// observation of one target. Every retained option has to agree.
    pub(crate) fn agrees_with(&self, page: &Self) -> bool {
        if let (
            Self::Select {
                multiple,
                options,
                omitted,
            },
            Self::Select {
                multiple: page_multiple,
                options: prefix,
                omitted: skipped,
            },
        ) = (self, page)
        {
            return multiple == page_multiple
                && options.starts_with(prefix)
                && omitted.checked_add(options.len() - prefix.len()) == Some(*skipped);
        }
        self == page
    }
    pub(crate) fn valid(&self, target: &str) -> bool {
        match self {
            Self::Checkbox { .. } | Self::Radio { .. } => true,
            Self::Select {
                multiple, options, ..
            } => {
                let mut ids = BTreeSet::new();
                options.len() <= MAX_OPTIONS
                    && options.iter().all(|o| {
                        label(&o.target_id) && o.target_id != target && ids.insert(&o.target_id)
                    })
                    && (*multiple || options.iter().filter(|o| o.selected).count() <= 1)
            }
        }
    }
}

/// The target can disappear, change type or lose its unique identity after dispatch.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceChange {
    pub before: ChoiceState,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub after: Option<ChoiceState>,
}

impl ChoiceChange {
    pub(super) fn valid(&self, target: &str, option: Option<&str>) -> bool {
        self.before.valid(target)
            && self.after.as_ref().is_none_or(|after| after.valid(target))
            && option.is_none_or(|id| {
                matches!(&self.before,ChoiceState::Select{options,..}
                if options.iter().any(|o|o.target_id==id&&!o.disabled))
            })
    }
}
