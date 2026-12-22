//! Owns how certainly a selector or a rule matches, and with which specificity.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SelectorMatch {
    Yes(u32),
    No,
    /// Cannot be decided. The specificity is the one it has if it does match.
    Maybe(u32),
}

/// The highest specificity among the selectors of one rule, by certainty.
#[derive(Clone, Copy, Default)]
pub(super) struct RuleMatch {
    pub(super) proven: Option<u32>,
    pub(super) possible: Option<u32>,
}

impl RuleMatch {
    pub(super) fn highest(self) -> Option<u32> {
        self.proven.max(self.possible)
    }
}

impl FromIterator<SelectorMatch> for RuleMatch {
    fn from_iter<T: IntoIterator<Item = SelectorMatch>>(matches: T) -> Self {
        let mut out = Self::default();
        for selector in matches {
            match selector {
                SelectorMatch::Yes(weight) => out.proven = out.proven.max(Some(weight)),
                SelectorMatch::Maybe(weight) => out.possible = out.possible.max(Some(weight)),
                SelectorMatch::No => {}
            }
        }
        out
    }
}
