//! Media and container conditions of built rules.

use crate::source_model::environment::ColorScheme;
use crate::source_model::length::Length;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MediaHover {
    None,
    Hover,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MediaPointer {
    None,
    Coarse,
    Fine,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MediaReducedMotion {
    NoPreference,
    Reduce,
}

/// Selected contrast preference for compiled CSS and browserless matchMedia.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MediaContrast {
    NoPreference,
    More,
    Less,
    Custom,
}

impl MediaContrast {
    pub fn from_keyword(value: &str) -> Option<Self> {
        match value {
            "no-preference" => Some(Self::NoPreference),
            "more" => Some(Self::More),
            "less" => Some(Self::Less),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

/// The selected media query result, independent of palette substitution.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MediaForcedColors {
    None,
    Active,
}

impl MediaForcedColors {
    pub fn from_keyword(value: &str) -> Option<Self> {
        match value {
            "none" => Some(Self::None),
            "active" => Some(Self::Active),
            _ => None,
        }
    }
}

/// Boolean size-query logic for one `@container` prelude (CSS Containment 3 §4.4).
/// Width leaves are structured lengths. Unsupported leaves stay explicit because they
/// can affect both tri-state evaluation and query-container eligibility; evaluation
/// never treats an undecidable leaf as false.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum BuiltCssContainerLogic {
    #[serde(rename_all = "camelCase")]
    Width {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_width: Option<Length>,
        /// True for a strict lower bound from a range comparison (`width > x`).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        min_width_exclusive: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_width: Option<Length>,
        /// True for a strict upper bound from a range comparison (`width < x`).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        max_width_exclusive: bool,
        /// True when the width facts query the logical inline size rather than the
        /// physical width; evaluation then requires a proven horizontal writing mode.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        inline_size: bool,
    },
    Unsupported {
        reason: String,
    },
    Not {
        query: Box<BuiltCssContainerLogic>,
    },
    And {
        queries: Vec<BuiltCssContainerLogic>,
    },
    Or {
        queries: Vec<BuiltCssContainerLogic>,
    },
}

/// Size facts for one `@container` prelude (CSS Containment 3 §4.4). Plain conjunctions
/// keep the legacy `min_width`/`max_width` fields; `logic` carries negation, disjunction
/// and nested boolean structure when they are present.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssContainerCondition {
    /// Exact query text after `@container`, preserved for provenance.
    pub query: String,
    /// Optional container-name filter selecting among ancestor query containers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_width: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width: Option<Length>,
    /// True when the width facts query the logical inline size rather than the physical
    /// width; evaluation then requires a proven horizontal writing mode.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inline_size: bool,
    /// Structured boolean query logic for negated, disjoined or nested conditions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logic: Option<BuiltCssContainerLogic>,
    /// Query features that were recognized but are not compile-time proof input,
    /// such as style queries, height or orientation features.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsupported: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssMediaCondition {
    /// Exact media query text after `@media`, preserved for provenance.
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_width: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_height: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_height: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_scheme: Option<ColorScheme>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hover: Option<MediaHover>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pointer: Option<MediaPointer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefers_reduced_motion: Option<MediaReducedMotion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefers_contrast: Option<MediaContrast>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forced_colors: Option<MediaForcedColors>,
    /// Feature names written in Media Queries boolean form, such as
    /// `(prefers-reduced-motion)`. Consumers evaluate them with the same environment
    /// state as the corresponding `name: value` form; unrecognized entries stay unknown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub boolean_features: Vec<String>,
    /// Media logic/features that were recognized but are not compile-time proof input.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsupported: Vec<String>,
}
