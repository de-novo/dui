//! How the root of a layout gets its size.

use super::{
    atomic_inline::known::KnownLayouts, output::LayoutInput, scroll::ScrollPosition, units,
};
use taffy::prelude::{BoxSizing, Style};

/// Percentage bases available at the root of one layout pass. The primary layout
/// root resolves percentages against the input containing block (CSS2 §10.1). An
/// atomic inline probe root has no viewport containing block: widths use the proven
/// inline containing width when the replay established one, and heights stay
/// unproven because the atomic passes own them.
#[derive(Clone, Copy)]
pub(super) struct RootPercentageBases {
    pub(super) width: Option<f64>,
    pub(super) height: Option<f64>,
    pub(super) atomic_probe: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RootWidthSpace {
    Definite,
    MinContent,
    MaxContent,
}

/// What the outermost layout takes the page to be in.
#[derive(Clone, Copy, Default)]
pub(super) struct PageState {
    /// Where the page is scrolled to.
    pub(super) scroll: ScrollPosition,
    /// No box has a vertical scrollbar whose presence waits for its contents.
    pub(super) no_open_bars: bool,
}

#[derive(Clone, Copy)]
pub(super) struct RootSizing<'a> {
    /// The layout covers one inline box of an outer layout, which applies the transforms.
    pub(super) outer: Option<units::Outer<'a>>,
    pub(super) width_space: RootWidthSpace,
    pub(super) width_basis: Option<f64>,
    pub(super) percentage_bases: RootPercentageBases,
    /// The lines leave their marks in the box tree, for the layout around this one.
    pub(super) line_marks: bool,
    /// The definite width of the root was worked out from its contents.
    pub(super) width_from_contents: bool,
    /// Only the outermost layout has a page.
    pub(super) page: PageState,
    /// The layouts of atomic inline boxes that the layout around this one keeps. Only a layout
    /// with the same text measurer may hand them down.
    pub(super) known: Option<&'a KnownLayouts>,
}

impl RootSizing<'_> {
    pub(super) fn viewport(input: &LayoutInput) -> Self {
        Self {
            outer: None,
            width_space: RootWidthSpace::Definite,
            width_basis: None,
            percentage_bases: RootPercentageBases {
                width: Some(input.width),
                height: Some(input.height),
                atomic_probe: false,
            },
            line_marks: false,
            width_from_contents: false,
            page: PageState::default(),
            known: None,
        }
    }

    /// The same root in a containing block of this width.
    pub(super) fn in_width(mut self, width: f64) -> Self {
        self.width_basis = Some(width);
        self.percentage_bases.width = Some(width);
        self
    }
}

/// Preferred width that makes an auto-width root fill a definite containing block.
///
/// CSS 2.1 §10.3.3: the margin box of an auto-width block fills the containing block, so
/// its border box is the containing width minus the horizontal margins, with `auto`
/// margins used as zero. The value is written into `size.width`, which taffy reads in
/// the root's `box-sizing` (CSS Box Sizing 3 §4.1): a `content-box` root also removes its
/// horizontal padding and border, never adding them outside the containing width. A
/// `border-box` root keeps the border-box value, and taffy floors it at padding plus
/// border. Percentages resolve against the containing width, as taffy's root does.
pub(super) fn root_stretch_fit_width(style: &Style, containing: f64) -> f64 {
    use taffy::style::{ExpandedLengthPercentage as Lp, ExpandedLengthPercentageAuto as Lpa};
    let edge = |value: Lp| match value {
        Lp::Length(px) => Some(f64::from(px)),
        Lp::Percent(fraction) => Some(f64::from(fraction) * containing),
        // dui-layout never builds taffy `calc()` handles.
        Lp::Calc(_) => None,
    };
    let margin = |value: Lpa| match value {
        Lpa::Length(px) => Some(f64::from(px)),
        Lpa::Percent(fraction) => Some(f64::from(fraction) * containing),
        Lpa::Auto => Some(0.0),
        Lpa::Calc(_) => None,
    };
    let margins = margin(style.margin.left.expand())
        .zip(margin(style.margin.right.expand()))
        .map(|(left, right)| left + right);
    let insets = match style.box_sizing {
        BoxSizing::BorderBox => Some(0.0),
        BoxSizing::ContentBox => [
            style.padding.left,
            style.padding.right,
            style.border.left,
            style.border.right,
        ]
        .into_iter()
        .map(|value| edge(value.expand()))
        .sum::<Option<f64>>(),
    };
    match margins.zip(insets) {
        Some((margins, insets)) if (margins + insets).is_finite() => {
            (containing - margins - insets).max(0.0)
        }
        _ => containing,
    }
}

#[cfg(test)]
mod tests {
    use super::root_stretch_fit_width;
    use taffy::prelude::{BoxSizing, LengthPercentage, LengthPercentageAuto, Rect, Style};

    #[test]
    fn root_stretch_fit_width_follows_box_sizing_and_percentages() {
        let mut style = Style {
            padding: Rect {
                left: LengthPercentage::length(24.0),
                right: LengthPercentage::percent(0.1),
                top: LengthPercentage::length(0.0),
                bottom: LengthPercentage::length(0.0),
            },
            border: Rect {
                left: LengthPercentage::length(1.0),
                right: LengthPercentage::length(1.0),
                top: LengthPercentage::length(0.0),
                bottom: LengthPercentage::length(0.0),
            },
            margin: Rect {
                left: LengthPercentageAuto::auto(),
                right: LengthPercentageAuto::percent(0.05),
                top: LengthPercentageAuto::length(0.0),
                bottom: LengthPercentageAuto::length(0.0),
            },
            ..Style::default()
        };
        style.box_sizing = BoxSizing::ContentBox;
        // 1280 - 64 (5% margin) - 24 - 128 (10% padding) - 2 (border)
        assert!((root_stretch_fit_width(&style, 1280.0) - 1062.0).abs() < 0.01);
        style.box_sizing = BoxSizing::BorderBox;
        assert!((root_stretch_fit_width(&style, 1280.0) - 1216.0).abs() < 0.01);
        // Padding wider than the containing block leaves an empty content box.
        style.box_sizing = BoxSizing::ContentBox;
        style.padding.left = LengthPercentage::length(2000.0);
        assert!(root_stretch_fit_width(&style, 1280.0).abs() < 0.01);
    }
}
