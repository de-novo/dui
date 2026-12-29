//! The font size and font facts that travel down the tree during inheritance.

use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

pub(in crate::cascade) type InheritedContext =
    BTreeMap<sm::StyleProperty, (sm::StyleValue, sm::StyleSource)>;

#[derive(Clone, Copy, Debug)]
pub(in crate::cascade) struct FontSizeState {
    /// The unclamped input Chromium keeps for font-relative resolution.
    pub(in crate::cascade) specified: f64,
    /// The inherited and `getComputedStyle` value after modeled minimums.
    pub(in crate::cascade) computed: f64,
    /// Chromium's absolute-size provenance bit. Only non-absolute nonzero sizes are
    /// eligible for the smart logical minimum.
    pub(in crate::cascade) absolutely_sized: bool,
    /// The row of the keyword table the size comes from.
    pub(in crate::cascade) keyword: Option<usize>,
    /// The only family of the element is the generic `monospace`, whose default is smaller.
    pub(in crate::cascade) monospace: bool,
}

impl FontSizeState {
    pub(in crate::cascade) fn new(
        specified: f64,
        absolutely_sized: bool,
        minimums: Option<sm::FontSizeMinimums>,
    ) -> Option<Self> {
        if !specified.is_finite() || specified < 0.0 {
            return None;
        }
        let mut computed = specified;
        if specified != 0.0
            && let Some(minimums) = minimums
        {
            let hard = f64::from(minimums.hard_px);
            let logical = f64::from(minimums.logical_px);
            if computed < hard {
                computed = hard;
            }
            if !absolutely_sized && computed < logical {
                computed = logical;
            }
        }
        Some(Self {
            specified,
            computed,
            absolutely_sized,
            keyword: None,
            monospace: false,
        })
    }

    pub(in crate::cascade) fn evidence(self) -> sm::FontSizeEvidence {
        sm::FontSizeEvidence {
            specified_px: self.specified,
            computed_px: self.computed,
            absolutely_sized: self.absolutely_sized,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(in crate::cascade) struct InheritedFontContext {
    pub(in crate::cascade) base_initial_font_size: f64,
    pub(super) root_is_proven: bool,
    pub(in crate::cascade) root_font_size: Option<FontSizeState>,
    pub(super) parent_font_size: Option<FontSizeState>,
    pub(in crate::cascade) font_minimums: Option<sm::FontSizeMinimums>,
}

#[derive(Clone, Copy)]
pub(in crate::cascade) struct FontInheritanceEnv {
    pub(in crate::cascade) root_font_size: Option<FontSizeState>,
    pub(in crate::cascade) base_initial_font_size: f64,
    pub(in crate::cascade) viewport: Option<Viewport>,
    pub(in crate::cascade) minimums: Option<sm::FontSizeMinimums>,
    /// The only family of the element is the generic `monospace`.
    pub(in crate::cascade) monospace: bool,
}
