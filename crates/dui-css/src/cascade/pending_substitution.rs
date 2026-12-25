//! Which longhands a shorthand with `var()` writes once its variables are known.

use super::shorthand::targets::shorthand_targets;
use dui_core::source_model as m;
use std::collections::BTreeSet;

pub(super) fn shorthand_without_local_longhand_expansion(name: &str) -> bool {
    if shorthand_targets(name).is_some() {
        return false;
    }
    matches!(
        name,
        "all"
            | "animation"
            | "animation-range"
            | "background-position"
            | "background-repeat"
            | "border-block"
            | "border-block-color"
            | "border-block-style"
            | "border-block-width"
            | "border-block-end"
            | "border-block-start"
            | "border-image"
            | "border-inline"
            | "border-inline-color"
            | "border-inline-style"
            | "border-inline-width"
            | "border-inline-end"
            | "border-inline-start"
            | "column-rule"
            | "contain-intrinsic-size"
            | "container"
            | "font-synthesis"
            | "list-style"
            | "mask"
            | "mask-border"
            | "offset"
            | "overscroll-behavior"
            | "position-try"
            | "scroll-margin"
            | "scroll-margin-block"
            | "scroll-margin-inline"
            | "scroll-padding"
            | "scroll-padding-block"
            | "scroll-padding-inline"
            | "scroll-timeline"
            | "text-box"
            | "text-emphasis"
            | "text-spacing"
            | "text-wrap"
            | "transition"
            | "view-timeline"
            | "white-space"
    )
}

/// Shorthand and legacy-alias targets expansion cannot enumerate for a
/// pending-substitution value. Each unprefixed entry is either a legacy alias expansion
/// does not rewrite to the standard property name, or a shorthand current CSS
/// specifications define without a matching local longhand expansion: `animation-delay`
/// (CSS Animations 2), `box-shadow` (CSS Borders 4), the multi-column rule and inset
/// family (CSS Multi-column 2), the corner shape family (CSS Borders 4),
/// `interest-delay`, `marker` (SVG 2), `overflow-clip-margin` (CSS Overflow 4), `size`
/// (CSS Sizing 4), `text-align` (CSS Text 4), the timeline trigger family (CSS
/// Animations 2) and `vertical-align` (CSS Inline 3). Expansion emits only the written
/// name for all of them, which is not the proven write-target set.
fn pending_substitution_unexpanded_targets(name: &str) -> bool {
    if name.starts_with('-') {
        // Prefixed legacy shorthands and aliases have no local expansion. The only
        // prefixed names with a proven target list are in `shorthand_targets`, which
        // the caller checks before this predicate.
        return true;
    }
    matches!(
        name,
        // Legacy aliases expansion does not rewrite to the standard property.
        "grid-column-gap"
            | "grid-row-gap"
            | "page-break-after"
            | "page-break-before"
            // Shorthands in current CSS specifications without a local longhand list.
            | "animation-delay"
            | "box-shadow"
            | "column-rule-inset"
            | "column-rule-inset-cap"
            | "column-rule-inset-end"
            | "column-rule-inset-junction"
            | "column-rule-inset-start"
            | "corner"
            | "corner-block-end"
            | "corner-block-start"
            | "corner-bottom"
            | "corner-bottom-left"
            | "corner-bottom-right"
            | "corner-end-end"
            | "corner-end-start"
            | "corner-inline-end"
            | "corner-inline-start"
            | "corner-left"
            | "corner-right"
            | "corner-start-end"
            | "corner-start-start"
            | "corner-top"
            | "corner-top-left"
            | "corner-top-right"
            | "corner-block-end-shape"
            | "corner-block-start-shape"
            | "corner-bottom-shape"
            | "corner-inline-end-shape"
            | "corner-inline-start-shape"
            | "corner-left-shape"
            | "corner-right-shape"
            | "corner-shape"
            | "corner-top-shape"
            | "interest-delay"
            | "overflow-clip-margin"
            | "row-rule"
            | "row-rule-inset"
            | "row-rule-inset-cap"
            | "row-rule-inset-end"
            | "row-rule-inset-junction"
            | "row-rule-inset-start"
            | "rule"
            | "rule-break"
            | "rule-color"
            | "rule-inset"
            | "rule-inset-cap"
            | "rule-inset-end"
            | "rule-inset-junction"
            | "rule-inset-start"
            | "rule-style"
            | "rule-visibility-items"
            | "rule-width"
            | "size"
            | "text-align"
            | "timeline-trigger"
            | "timeline-trigger-activation-range"
            | "timeline-trigger-active-range"
            | "vertical-align"
    )
}

/// Whether the property is a shorthand only in drafts: Chromium has none of its longhands, so
/// there it writes nothing but itself.
fn only_itself_in_chromium(name: &str) -> bool {
    let longhands = crate::property_values::facts(name).map_or(&[][..], |facts| &facts.longhands);
    let known = |longhand: &String| crate::supports::known_declaration_property(longhand);
    !longhands.is_empty() && !longhands.iter().any(known)
}

/// The longhands of a shorthand that expansion keeps whole, from the grammar data of the
/// specifications. A shorthand that also resets properties it cannot set, which that data does
/// not list, has no such list (`animation-range` for `animation`, `mask-border` for `mask`,
/// `font-synthesis-position` for `font-synthesis`).
pub(super) fn listed_longhands(name: &str) -> Option<BTreeSet<&'static str>> {
    if !shorthand_without_local_longhand_expansion(name)
        || matches!(name, "all" | "animation" | "mask" | "font-synthesis")
    {
        return None;
    }
    let listed =
        |name: &str| crate::property_values::facts(name).map_or(&[][..], |facts| &facts.longhands);
    let mut pending: Vec<&'static str> = listed(name).iter().map(String::as_str).collect();
    let mut found = BTreeSet::new();
    while let Some(longhand) = pending.pop() {
        if !crate::supports::known_declaration_property(longhand) {
            return None;
        }
        if found.insert(longhand) {
            pending.extend(listed(longhand).iter().map(String::as_str));
        }
    }
    (!found.is_empty()).then_some(found)
}

/// `var()` in a declaration value keeps the value pending until computed-value time,
/// but it never changes which properties the declaration writes: a longhand still
/// writes itself, and a shorthand fills each of its longhands with a
/// pending-substitution value (CSS Variables 1 §3.2). Returns true only when expansion
/// enumerates that full write-target set:
///
/// - a shorthand in `shorthand_targets` must emit every one of its local longhands;
/// - a shorthand without a local longhand list, or a legacy alias expansion does not
///   rewrite, has no proven target set, so the keyframes keep `propertiesUnknown`
///   rather than guess;
/// - a plain longhand expands to exactly its own name.
pub(super) fn keyframe_pending_substitution_targets_known(
    declaration: &m::BuiltCssDeclaration,
) -> bool {
    let name = declaration.css_property.as_str();
    let emitted: BTreeSet<&str> = declaration
        .longhands
        .iter()
        .chain(declaration.omitted_longhand_resets.iter())
        .map(|longhand| longhand.css_property.as_str())
        .collect();
    if let Some(targets) = shorthand_targets(name) {
        return targets.iter().all(|target| emitted.contains(target));
    }
    if shorthand_without_local_longhand_expansion(name)
        || pending_substitution_unexpanded_targets(name) && !only_itself_in_chromium(name)
    {
        return false;
    }
    emitted.len() == 1 && emitted.contains(name)
}
