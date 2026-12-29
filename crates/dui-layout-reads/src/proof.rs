//! What a proof of a box says, and which boxes an unknown value can change.

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Proof {
    /// `display: none` is proven on the element or an ancestor; Chrome reports no box.
    Hidden,
    /// The element has no box of its own (`display: contents`); its children are laid
    /// out by Chrome but not by `dui-layout`.
    NoBox,
    Proven,
    Unproven(String),
}

/// A proof from the element and its ancestors alone, before other boxes of the same
/// layout are considered. `taints` says which boxes the element's own unknown (its
/// geometry or its presence in the layout) can change; an unknown inherited from an
/// ancestor, or SVG content, adds none.
#[derive(Clone, Debug)]
pub(super) struct LocalProof {
    pub(super) proof: Proof,
    pub(super) taints: Taint,
}

impl LocalProof {
    /// An unknown of the box itself, which can change every box of its layout scope.
    pub(super) fn unproven_box(reason: impl Into<String>) -> Self {
        Self {
            proof: Proof::Unproven(reason.into()),
            taints: Taint::LayoutScope,
        }
    }

    /// A proof that says nothing about other boxes.
    pub(super) fn untainted(proof: Proof) -> Self {
        Self {
            proof,
            taints: Taint::None,
        }
    }

    pub(super) fn untainted_unknown(reason: impl Into<String>) -> Self {
        Self::untainted(Proof::Unproven(reason.into()))
    }
}

// Keep the original example and count even after the supplementary
// identities run out. Bounds on dependency checks are independent.
pub(super) struct BlockerGroup<'a> {
    pub(super) example: &'a str,
    pub(super) count: usize,
    pub(super) additional: Vec<&'a str>,
}

impl<'a> BlockerGroup<'a> {
    pub(super) fn new(example: &'a str) -> Self {
        Self {
            example,
            count: 1,
            additional: Vec::new(),
        }
    }

    pub(super) fn add(&mut self, id: &'a str, remaining: &mut usize) {
        // Retain a deterministic prefix, even if a later ID would fit.
        if self.count < 32 && self.additional.len() + 1 == self.count && id.len() <= *remaining {
            *remaining -= id.len();
            self.additional.push(id);
        }
        self.count += 1;
    }
}

/// Which geometric consequence of an unknown box a dependency test must capture.
/// `Full` tracks every layout effect, including the strictly vertical propagation
/// normal block flow applies downwards. `InlineSize` tracks only effects that can
/// change the read's inline size; vertical-only edges never count there.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DependencyAxis {
    Full,
    InlineSize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Taint {
    None,
    /// The unknown can move or size other boxes of the element's layout scope.
    LayoutScope,
    /// Inline containment can change intrinsic contributions and positions. A fixed
    /// descendant size can still be independent when no query can select a rule.
    InlineContainment,
    /// The unknown only changes where the element and its descendants are drawn (an
    /// unresolved transform): transforms do not affect layout (CSS Transforms 1 §2), so
    /// no box outside the subtree moves.
    Subtree,
    /// Only the width of the element itself is unknown, and nothing outside it follows that
    /// width except how far the contents of the boxes around it reach to the side.
    OwnWidth,
    /// A fixed scroll viewport exposes its outer box only. Its descendants
    /// cannot escape it and remain unproven, including positioned children.
    ScrollContents,
}

/// The containing block of an out-of-flow box (CSS 2.1 §10.1).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum ContainingBlock {
    /// The viewport (fixed) or the initial containing block (absolute), whose size is the
    /// layout viewport and does not depend on document content.
    Viewport,
    Element(String),
}

#[cfg(test)]
mod tests {
    use super::BlockerGroup;

    #[test]
    fn blocker_identity_budget_preserves_counts_and_order_across_groups() {
        let mut remaining = 5;
        let mut a = BlockerGroup::new("first");
        a.add("한", &mut remaining);
        a.add("large", &mut remaining);
        a.add("b", &mut remaining);
        assert_eq!((a.example, a.count, a.additional), ("first", 4, vec!["한"]));
        let mut b = BlockerGroup::new("next");
        b.add("xy", &mut remaining);
        b.add("z", &mut remaining);
        assert_eq!((b.count, b.additional, remaining), (3, vec!["xy"], 0));
    }
}
