//! Where a style declaration comes from, and declarations without a model value.

use super::source::Location;
use serde::{Deserialize, Serialize};

/// References the interned candidate rules that can participate in one unresolved declaration.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssCascadeReference {
    pub candidate_set_id: String,
    pub css_property: String,
    pub proof: BuiltCssCascadeProof,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub incompleteness: Vec<BuiltCssCascadeIncompleteness>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BuiltCssCascadeProof {
    DefinitionLocalIncomplete,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BuiltCssCascadeIncompleteness {
    OuterAncestor,
    CallerClasses,
    ConditionalClasses,
    Media,
    UnsupportedSelector,
    UnsupportedMedia,
    CustomProperties,
}

/// Expansion-only evidence for Chromium's dual font-size state. `specifiedPx`
/// is the unclamped input used for `em`, percentage font sizes, and relative
/// keywords; `computedPx` is the inherited/`getComputedStyle` size after any
/// modeled minimum. `absolutelySized` is Chromium's provenance bit: only
/// non-absolutely-sized nonzero values are eligible for the logical minimum.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontSizeEvidence {
    pub specified_px: f64,
    pub computed_px: f64,
    pub absolutely_sized: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StyleDeclarationProvenance {
    /// The value was evaluated exactly from the expansion viewport and proven root font size.
    Viewport,
    /// The value was evaluated exactly from the modeled CSS environment. When viewport
    /// units also take part, this variant still records that environment substitution was required.
    Environment,
    /// No declaration applies to the element; expansion copied the parent's value
    /// (CSS Cascade 5 §7.2). Recorded for the inherited vector styles, so that a drawing
    /// can leave them to its own inheritance: an element a `use` instantiates takes them
    /// from the `use`, not from where it is defined (SVG 2 §5.6.2). Inside a drawing the
    /// text color is recorded too, because `currentcolor` paints use it.
    Inherited,
    /// The declaration says `currentcolor`, and the value is the color of this element. An
    /// element a `use` instantiates has the color of the `use` instead.
    CurrentColor,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StyleSource {
    pub syntax: StyleSyntax,
    pub text: String,
    pub location: Location,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StyleSyntax {
    /// Stylesheet classes applied to an element.
    Class,
    /// Inline style objects or attributes.
    Inline,
    /// SwiftUI modifiers and Compose `Modifier` chains.
    Modifier,
    /// Rules from CSS files and CSS Modules.
    Stylesheet,
    /// Theme objects and design-token files.
    Theme,
    /// User-agent declarations supplied by the embedding engine rather than the project.
    UserAgent,
}

/// Style the adapter saw but could not map onto neutral properties.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnresolvedStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css_property: Option<String>,
    pub syntax: StyleSyntax,
    pub text: String,
    pub reason: String,
    pub location: Location,
}

/// A winning declaration for a CSS property outside the neutral StyleProperty vocabulary.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnmodeledStyle {
    /// Bounded value after custom-property substitution. The original declaration
    /// and its unresolved status remain available to every reader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub substituted_value: Option<String>,
    pub css_property: String,
    pub syntax: StyleSyntax,
    pub text: String,
    pub affects_paint: bool,
    pub affects_layout: bool,
    pub location: Location,
}
