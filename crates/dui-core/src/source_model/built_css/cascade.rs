//! Rules, layers, keyframes and registrations of built stylesheets.

use super::condition::{BuiltCssContainerCondition, BuiltCssMediaCondition};
use super::selector::CssSelectorAst;
use crate::source_model::declaration::StyleSource;
use crate::source_model::source::Location;
use crate::source_model::transform::TranslateAxes;
use crate::source_model::value::StyleValue;
use serde::{Deserialize, Serialize};

/// Shared cascade evidence for one built stylesheet. The table is data only: evaluating
/// it is a pure consumer decision and unsupported matching features stay explicit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssCascade {
    pub version: u32,
    /// Fixed browser-engine support baseline used to evaluate engine-dependent
    /// `@supports` evidence. Absent in models written before this additive field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support_baseline: Option<BuiltCssSupportBaseline>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<BuiltCssLayer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<BuiltCssRule>,
    /// Valid `@property` registrations. Values stay raw token text because custom
    /// properties do not have a platform style type of their own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub registered_properties: Vec<BuiltCssRegisteredProperty>,
    /// `@keyframes` blocks and the enumerable CSS properties they animate. Consumers
    /// treat duplicate names and unknown property sets conservatively.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keyframes: Vec<BuiltCssKeyframes>,
    /// Interned ordered candidate-rule sets referenced by declaration cascade evidence.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub candidate_sets: Vec<BuiltCssCandidateSet>,
    /// Union of every unsupported selector, media or at-rule feature in the table.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub match_limits: Vec<String>,
    /// Active author stylesheets whose rules could not be read, in document order.
    /// Each is an unknown cascade participant at its position; see
    /// [`BuiltCssUnknownSheet`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown_sheets: Vec<BuiltCssUnknownSheet>,
}

/// An active author stylesheet whose rules are unknown. Its rules may target any
/// element and property with any selector specificity, importance and cascade layer,
/// so no author declaration it could outrank is a proven winner while it applies.
/// `when` holds standards-level media facts bounding where the sheet applies: the
/// sheet contributes no rules when any condition is proven false. An empty `when`
/// means the sheet is unbounded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssUnknownSheet {
    /// Zero-based position of the owning sheet among the document's sheets.
    pub position: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    /// Why the sheet's rules are unknown.
    pub reason: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<BuiltCssMediaCondition>,
}

/// Browser engine whose versioned clean-room support data proved or disproved
/// engine-dependent CSS feature queries. Other engines are future additive states.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BuiltCssSupportEngine {
    Chromium,
}

/// Versioned support-data provenance for cascade evaluation. The data is built into
/// the extractor; consumers never fetch or execute a browser to establish it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssSupportBaseline {
    pub engine: BuiltCssSupportEngine,
    pub data_version: String,
}

/// A valid CSS `@property` registration. `syntax` is the descriptor string contents,
/// not a model type; consumers either prove the parts they support or leave the value unknown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssRegisteredProperty {
    pub name: String,
    pub syntax: String,
    pub inherits: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_value: Option<String>,
    pub location: Location,
}

/// One `@keyframes` block. `properties` is the sorted set of enumerable longhand CSS
/// properties declared by the block after shorthand expansion, including custom
/// property writes. Consumers must also guard substitutions that read those writes.
/// `propertiesUnknown` means the set may be incomplete and requires an unknown scope.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssKeyframes {
    pub name: String,
    pub source_order: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub properties_unknown: bool,
    /// One explicit unconditional 0% translation, in px or rem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unconditional_start_translation: Option<TranslateAxes>,
    /// Complete, unconditional 100% transform endpoint, only for one px translation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unconditional_end_translation: Option<TranslateAxes>,
    /// The keyframe blocks in source order, present only when the rule parsed without
    /// error, depends on nothing but `when` and `layer`, and every block selector is a
    /// proven offset list. Readers that need a keyframe's own values, such as the final
    /// values of a finished animation that fills forwards, read them here; an absent list
    /// proves nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<BuiltCssKeyframe>,
    /// The rule is `@-webkit-keyframes`, which a browser uses only when no `@keyframes`
    /// rule has the name. Other vendor spellings are not recorded: browsers ignore them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub webkit_prefixed: bool,
    /// Cascade layer of the rule. Of several rules with one name the one in the last layer
    /// counts, and one outside of layers before all others (CSS Cascade 5 §6.4.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    /// Media conditions around the rule. It exists only where all of them hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<BuiltCssMediaCondition>,
    pub location: Location,
}

/// One keyframe block (CSS Animations 1 §3): its offsets as fractions of the iteration in
/// selector order (`from` is 0, `to` is 1) and its declarations as the cascade parsed
/// them. Declarations marked important are ignored by keyframes and kept only as evidence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssKeyframe {
    pub offsets: Vec<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub declarations: Vec<BuiltCssDeclaration>,
}

/// One interned ordered set of rule ids. Identical sets are stored once so declaration
/// evidence can carry a small reference instead of repeating every rule id.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssCandidateSet {
    pub id: String,
    pub rule_ids: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssLayer {
    pub name: String,
    pub order: u32,
}

/// One selector/importance participant in the built-CSS cascade. When a source rule has
/// a selector list or mixed declaration importance, it is represented by one participant
/// per alternative/importance group so the cascade fields remain exact.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssRule {
    pub id: String,
    /// Selector text exactly as written for this alternative.
    pub selector: String,
    pub selector_ast: CssSelectorAst,
    /// CSS specificity as `(id, class, type)` counts.
    pub specificity: [u32; 3],
    /// Cascade layer name. Absent means unlayered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    pub source_order: u32,
    pub important: bool,
    /// Nested media/query conditions that all must hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<BuiltCssMediaCondition>,
    /// Nested size container-query conditions that all must hold. Each evaluates against
    /// the element's own nearest eligible query container, which can differ per condition.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub containers: Vec<BuiltCssContainerCondition>,
    /// Unsupported matching facts for this rule. Their absence can never mean certainty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub match_limits: Vec<String>,
    pub declarations: Vec<BuiltCssDeclaration>,
}

/// One source declaration with its longhand expansion. Values are typed where the
/// extractor proves them locally; otherwise the raw text stays in an unresolved value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssDeclaration {
    /// Declaration property as written in CSS, lowercase. This may be a shorthand.
    pub css_property: String,
    /// Important is repeated at declaration level because CSS importance is per declaration.
    pub important: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub longhands: Vec<BuiltCssLonghand>,
    /// Initial-value resets implied by a shorthand when a subvalue is omitted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub omitted_longhand_resets: Vec<BuiltCssLonghand>,
    pub from: StyleSource,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssLonghand {
    pub css_property: String,
    pub value: StyleValue,
}
