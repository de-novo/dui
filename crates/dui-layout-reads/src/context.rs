//! The indexed document that all proofs of one round share.

use super::{
    aligned_contents::Shift,
    ancestry::{Ancestry, Place},
    animation,
    elements::ElementEntry,
    proof::{LocalProof, Proof, Taint},
    rects::round_half_up,
    style_values::{default_html_display_for_proof, display_unresolved, keyword_final_value},
};
use dui_core::source_model as sm;
use dui_layout::{BoxNode, LayoutFacts, NodeLayoutFacts};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Context<'a> {
    pub(super) elements: BTreeMap<String, ElementEntry<'a>>,
    pub(super) children: BTreeMap<String, Vec<String>>,
    /// Made for the first question about two elements.
    pub(super) ancestry: std::cell::OnceCell<Ancestry<'a>>,
    /// For an unknown box, what moves or gets another width when it has another size.
    pub(super) shifts: std::cell::RefCell<BTreeMap<String, Shift>>,
    /// For an unknown box, the innermost scroll container that keeps it from the boxes outside.
    pub(super) holders: std::cell::RefCell<BTreeMap<String, Option<Place>>>,
    pub(super) boxes: BTreeMap<String, &'a BoxNode>,
    pub(super) box_parents: BTreeMap<String, String>,
    // Populated on the first emergency-wrap check, after the tree has been indexed.
    pub(super) text_fits: std::cell::OnceCell<BTreeMap<&'a str, bool>>,
    /// Elements whose text is known to stay inside their own box.
    pub(super) contained_texts: BTreeSet<String>,
    pub(super) facts: &'a LayoutFacts,
    pub(super) estimated_advances_only: bool,
    pub(super) marker_content_possible: bool,
    pub(super) marker_style_may_affect_geometry: bool,
    pub(super) placeholder_metrics_unknown: bool,
    pub(super) animation_effects: BTreeMap<String, animation::AnimationLayoutEffect>,
    pub(super) quote_content_elements: BTreeSet<String>,
    pub(super) quote_content_unknown: bool,
    pub(super) quote_content_subtree: BTreeMap<String, bool>,
    pub(super) container_query_names: Option<BTreeSet<String>>,
    pub(super) container_query_effects_accounted: bool,
    pub(super) size_containment_excluded: bool,
    // Proven inline-size winners with no potentially matching container rules.
    pub(super) query_containers: BTreeSet<String>,
    /// Proofs from the element and its ancestors alone.
    pub(super) local_proofs: BTreeMap<String, LocalProof>,
    /// Elements with an own unknown, with the first reason and the reach of that unknown.
    pub(super) unknowns: BTreeMap<String, (String, Taint)>,
    pub(super) independent_grids: BTreeSet<String>,
    /// Auto-placed items whose row starts cannot depend on later rows.
    pub(super) flow_rows: BTreeMap<String, usize>,
    pub(super) no_effect_cache: BTreeMap<String, std::collections::BTreeSet<String>>,
    pub(super) proofs: BTreeMap<String, Proof>,
}

impl<'a> Context<'a> {
    pub(super) fn fact(&self, id: &str) -> Option<&'a NodeLayoutFacts> {
        self.facts.get(id)
    }

    /// CSS Viewport 1 §zoom: an unscaled CSSOM length is the scaled layout length
    /// divided by the element's effective zoom. Missing facts predate the zoom fact
    /// and mean the initial factor; non-finite factors prove nothing.
    pub(super) fn effective_zoom(&self, id: &str) -> Option<f64> {
        let zoom = self
            .fact(id)
            .and_then(|fact| fact.effective_zoom)
            .unwrap_or(1.0);
        (zoom.is_finite() && zoom > 0.0).then_some(zoom)
    }

    fn unscaled(&self, id: &str, value: f64) -> Option<f64> {
        Some(value / self.effective_zoom(id)?)
    }

    pub(super) fn unscaled_rounded(&self, id: &str, value: f64) -> Option<f64> {
        self.unscaled(id, value).map(round_half_up)
    }

    pub(super) fn unscaled_rounded_size(&self, id: &str, size: f64) -> Option<f64> {
        self.unscaled(id, size).map(round_half_up)
    }

    pub(super) fn display(&self, id: &str) -> Option<&'a str> {
        self.fact(id).and_then(|fact| fact.display.as_deref())
    }

    /// The box's display is proven to be a modeled keyword, which is never a legacy
    /// `-webkit-box` / `-webkit-inline-box`: one unconditional winning declaration whose
    /// keyword the layout engine also used.
    pub(super) fn proven_non_legacy_display(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return false;
        };
        let mut displays = entry
            .element
            .style
            .iter()
            .filter(|d| d.property == sm::StyleProperty::Display);
        let (Some(declaration), None) = (displays.next(), displays.next()) else {
            return false;
        };
        let sm::StyleValue::Keyword { value } = &declaration.value else {
            return false;
        };
        if value.starts_with("-webkit-") {
            return false;
        }
        let flex_family = |display: &str| matches!(display, "flex" | "inline-flex");
        declaration.when.is_none()
            && self
                .display(id)
                .is_some_and(|used| used == value || (flex_family(used) && flex_family(value)))
            && !display_unresolved(self.boxes.get(id).copied())
    }

    pub(super) fn chain(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut current = Some(id.to_owned());
        while let Some(candidate) = current {
            current = self
                .elements
                .get(&candidate)
                .and_then(|entry| entry.parent.clone());
            out.push(candidate);
        }
        out
    }

    pub(super) fn ancestry(&self) -> &Ancestry<'a> {
        self.ancestry
            .get_or_init(|| Ancestry::of(&self.elements, |id| !self.in_flow(id)))
    }

    pub(super) fn ancestor_or_self(&self, ancestor: &str, id: &str) -> bool {
        let ancestry = self.ancestry();
        ancestor == id
            || ancestry
                .place(ancestor)
                .zip(ancestry.place(id))
                .is_some_and(|(outer, inner)| ancestry.holds(outer, inner))
    }

    pub(super) fn style_keyword(&self, id: &str, property: sm::StyleProperty) -> Option<&'a str> {
        self.elements.get(id).and_then(|entry| {
            entry
                .element
                .style
                .iter()
                .filter(|declaration| declaration.property == property)
                .rev()
                .find_map(|declaration| match &declaration.value {
                    sm::StyleValue::Keyword { value } => Some(value.as_str()),
                    _ => None,
                })
        })
    }

    pub(super) fn display_value(&self, id: &str) -> Option<&'a str> {
        self.display(id)
            .or_else(|| self.style_keyword(id, sm::StyleProperty::Display))
            .or_else(|| default_html_display_for_proof(self.tag(id)))
    }

    /// A display type strong enough for an applicability proof. Unlike the general
    /// display estimate, this never uses the layout engine's fallback for an unresolved
    /// declaration: the winner must be one unconditional keyword, or the element must
    /// have no display winner and a proven HTML default. Conflicting layout facts,
    /// unresolved display evidence, or `all` leave the type undecided.
    pub(super) fn proven_display_type(&self, id: &str) -> Option<String> {
        let entry = self.elements.get(id)?;
        let element = entry.element;
        let mut declarations = element
            .style
            .iter()
            .filter(|declaration| declaration.property == sm::StyleProperty::Display);
        let display = match (declarations.next(), declarations.next()) {
            (Some(declaration), None) => {
                if declaration.when.is_some() {
                    return None;
                }
                match &declaration.value {
                    sm::StyleValue::Keyword { value } => value.clone(),
                    _ => return None,
                }
            }
            (None, None) => default_html_display_for_proof(&element.tag)?.to_owned(),
            _ => return None,
        };
        if element
            .unmodeled_style
            .iter()
            .any(|style| matches!(style.css_property.as_str(), "display" | "all"))
            || element.unresolved_style.iter().any(|issue| {
                issue.text.split_once(':').is_some_and(|(name, _)| {
                    matches!(name.trim().to_ascii_lowercase().as_str(), "display" | "all")
                })
            })
            || self.boxes.get(id).is_some_and(|node| {
                node.unresolved.iter().any(|reason| {
                    dui_layout::unresolved_entry_property(reason)
                        == Some(sm::StyleProperty::Display)
                })
            })
            || self.display(id).is_some_and(|used| used != display)
        {
            return None;
        }
        Some(display)
    }

    pub(super) fn child_below(&self, chain: &[String], parent: &str) -> Option<String> {
        chain.iter().find_map(|candidate| {
            (self
                .elements
                .get(candidate)
                .and_then(|entry| entry.parent.as_deref())
                == Some(parent))
            .then(|| candidate.clone())
        })
    }

    pub(super) fn position(&self, id: &str) -> &'a str {
        self.fact(id)
            .and_then(|fact| fact.position.as_deref())
            .unwrap_or("static")
    }

    pub(super) fn tag(&self, id: &str) -> &'a str {
        self.elements
            .get(id)
            .map(|entry| entry.element.tag.as_str())
            .unwrap_or("")
    }

    pub(super) fn overflow_values(&self, id: &str) -> (&'a str, &'a str) {
        let fact = self.fact(id);
        (
            fact.and_then(|fact| fact.overflow_x.as_deref())
                .unwrap_or("visible"),
            fact.and_then(|fact| fact.overflow_y.as_deref())
                .unwrap_or("visible"),
        )
    }

    /// Whether the element may be a scroll container (CSS Overflow 3 §3): `overflow` other
    /// than `visible` or `clip` on either axis, or no layout facts to tell.
    pub(super) fn may_scroll(&self, id: &str) -> bool {
        let Some(fact) = self.fact(id) else {
            return true;
        };
        [fact.overflow_x.as_deref(), fact.overflow_y.as_deref()]
            .into_iter()
            .any(|value| !matches!(value, None | Some("visible" | "clip")))
    }

    /// Whether an undecided scroll-indicator declaration can change this element's
    /// geometry at all. CSS Overflow 3 §5.1: only a scroll container reserves
    /// scroll-indicator space, and an element whose overflow is proven `visible` or
    /// `clip` on both axes never is one. The settled declarations are the evidence:
    /// folded inline content has no layout fact, but its cascade is complete. An
    /// undecided or non-keyword overflow winner stays conservative, and such an
    /// element independently taints through overflow's own geometry effect.
    pub(super) fn scrollbar_geometry_applicable(&self, id: &str) -> bool {
        use sm::StyleProperty as P;
        let Some(entry) = self.elements.get(id) else {
            return true;
        };
        [P::OverflowX, P::OverflowY].into_iter().any(|property| {
            !matches!(
                keyword_final_value(entry.element, property, "visible"),
                Some("visible" | "clip")
            )
        })
    }

    /// Whether the element clips its descendants' overflow; `None` when `clip` makes the
    /// answer axis-dependent.
    pub(super) fn clips(&self, id: &str) -> Option<bool> {
        let (x, y) = self.overflow_values(id);
        if x == "clip" || y == "clip" {
            return None;
        }
        Some(x != "visible" || y != "visible")
    }

    pub(super) fn element_children(&self, id: &str) -> Vec<String> {
        self.children.get(id).cloned().unwrap_or_default()
    }
}
