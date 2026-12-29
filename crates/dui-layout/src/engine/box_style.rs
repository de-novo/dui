//! Turns the computed style of a box into the style the solver reads.

use super::{
    element_style::default_display,
    grid_tracks::{
        auto_fit_grid_tracks, grid_item_placement, grid_template_areas_style, grid_tracks,
    },
    style_values::{
        align_content_value, align_items, align_self_value, dimension, justify_content_value,
        keyword, length, length_auto, number,
    },
    text_style::specified_font_size_of,
    tree_build::table_role::{TableRole, table_role_from_display},
};
use crate::style::{ComputedStyle, LayoutEnvironment, value_length_px};
use dui_core::source_model::{self as sm, StyleProperty as P};
use taffy::{
    Direction, Overflow,
    prelude::{
        BoxSizing, Dimension, Display, FlexDirection, FlexWrap, GridAutoFlow, LengthPercentage,
        LengthPercentageAuto, Position, Rect, Size, Style, TrackSizingFunction,
    },
};

/// The kinds of CSS containment a box has (CSS Containment 2 §contain-property).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct BoxContainment {
    pub(super) layout: bool,
    paint: bool,
    /// The size the contents count as when the box is sized without them. An axis without a
    /// given size counts as empty.
    pub(super) size: Option<Size<Option<f64>>>,
    /// Inline-size containment: the width the contents count as, empty without a given one.
    pub(super) inline: Option<f64>,
    /// The height the contents count as while an automatic `contentVisibility` skips them,
    /// infinite when the given one is not known. `None` without such a value.
    pub(super) skipped_height: Option<f64>,
}

impl BoxContainment {
    pub(super) fn of(style: &ComputedStyle, env: LayoutEnvironment, font_size: f64) -> Self {
        // Hidden contents are skipped, which contains the box in every way. An automatic
        // `contentVisibility` skips only contents that are far from the view, so its size
        // containment is not decided here.
        let visibility = keyword(&style.values, P::ContentVisibility);
        let skipped = visibility == Some("hidden");
        let shown = visibility == Some("auto");
        let kinds: Vec<_> = keyword(&style.values, P::Containment)
            .unwrap_or("none")
            .split(' ')
            .collect();
        // CSS Conditional 5 §container-type: a query container is contained on the axes its
        // queries ask about.
        let container = keyword(&style.values, P::ContainerType).unwrap_or("normal");
        let intrinsic = |property| {
            style
                .values
                .get(&property)
                .and_then(|value| value_length_px(value, env, font_size, 0.0))
        };
        Self {
            layout: skipped || shown || kinds.contains(&"layout"),
            paint: skipped || shown || kinds.contains(&"paint"),
            size: (skipped || kinds.contains(&"size") || container == "size").then(|| Size {
                width: intrinsic(P::ContainedIntrinsicWidth),
                height: intrinsic(P::ContainedIntrinsicHeight),
            }),
            inline: (kinds.contains(&"inline-size") || container == "inline-size")
                .then(|| intrinsic(P::ContainedIntrinsicWidth).unwrap_or(0.0)),
            skipped_height: shown.then(|| {
                let given = style.values.contains_key(&P::ContainedIntrinsicHeight);
                intrinsic(P::ContainedIntrinsicHeight).unwrap_or(if given {
                    f64::INFINITY
                } else {
                    0.0
                })
            }),
        }
    }
}

/// Filter Effects 1 §5: a filter or backdrop filter other than `none` makes a containing
/// block for positioned descendants, except on the document root.
/// Make a box with `position: static` the containing block of its absolutely positioned
/// descendants, when [`crate::containing_block::positioned_container`] says it holds them.
pub(super) fn hold_positioned_descendants(style: &mut Style) {
    if style.position == Position::Static {
        // Insets do not move a static box.
        style.position = Position::Relative;
        style.inset = Rect::auto();
    }
}

/// The values of a computed style, read as the solver takes them.
struct Values<'a> {
    style: &'a ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
}

/// Sets a solver value only where the style gives one.
fn set<T>(target: &mut T, value: Option<T>) {
    if let Some(value) = value {
        *target = value;
    }
}

impl Values<'_> {
    fn value(&self, property: P) -> Option<&sm::StyleValue> {
        self.style.values.get(&property)
    }

    fn keyword(&self, property: P) -> Option<&str> {
        keyword(&self.style.values, property)
    }

    fn number(&self, property: P) -> Option<f64> {
        number(&self.style.values, property)
    }

    fn length(&self, property: P) -> Option<LengthPercentage> {
        length(self.env, self.font_size, self.value(property))
    }

    fn length_auto(&self, property: P) -> Option<LengthPercentageAuto> {
        length_auto(self.env, self.font_size, self.value(property))
    }

    fn dimension(&self, property: P) -> Option<Dimension> {
        dimension(self.env, self.font_size, self.value(property))
    }

    fn tracks<T: From<TrackSizingFunction>>(&self, property: P) -> Option<Vec<T>> {
        grid_tracks(self.value(property), self.env, self.font_size)
    }

    fn set_display(&self, out: &mut Style, display: &str) {
        let direction = self.keyword(P::Direction);
        if direction == Some("overlay") {
            out.display = Display::Grid;
        } else if let Some(flex_direction) = direction.and_then(|value| match value {
            "row" => Some(FlexDirection::Row),
            "column" => Some(FlexDirection::Column),
            "row-reverse" => Some(FlexDirection::RowReverse),
            "column-reverse" => Some(FlexDirection::ColumnReverse),
            _ => None,
        }) {
            out.display = match self.keyword(P::Display) {
                None => Display::Flex,
                Some("none" | "contents" | "table-column" | "table-column-group") => Display::None,
                Some("flex" | "inline-flex") => Display::Flex,
                Some("grid" | "inline-grid" | "table-row") => Display::Grid,
                // The margins of its children stay inside it (CSS Display 3 §2.2).
                Some("flow-root") => Display::FlowRoot,
                Some(_) => Display::Block,
            };
            if out.display == Display::Flex {
                out.flex_direction = flex_direction;
            }
        } else {
            out.display = match display {
                "none" | "contents" | "table-column" | "table-column-group" => Display::None,
                "flex" | "inline-flex" => Display::Flex,
                "grid" | "inline-grid" | "table-row" => Display::Grid,
                "flow-root" => Display::FlowRoot,
                _ => Display::Block,
            };
        }
        if out.display == Display::Flex && direction.is_none() {
            out.flex_direction = FlexDirection::Row;
        }
    }

    fn set_grid(&self, out: &mut Style, display: &str) {
        let grid = matches!(display, "grid" | "inline-grid");
        let implicit = [P::GridAutoFlow, P::GridAutoColumns, P::GridAutoRows]
            .iter()
            .any(|property| {
                self.style.values.contains_key(property)
                    || self.style.unresolved_values.contains_key(property)
            });
        if grid && implicit {
            if matches!(
                self.keyword(P::GridAutoFlow),
                Some("column" | "column-lanes")
            ) {
                out.grid_auto_flow = GridAutoFlow::Column;
            }
            set(&mut out.grid_auto_columns, self.tracks(P::GridAutoColumns));
            set(&mut out.grid_auto_rows, self.tracks(P::GridAutoRows));
        }
        if grid {
            out.grid_template_areas = grid_template_areas_style(self.value(P::GridTemplateAreas));
        }
        let columns = self.tracks(P::GridTemplateColumns).or_else(|| {
            auto_fit_grid_tracks(self.value(P::GridColumnMinimum), self.env, self.font_size)
        });
        set(&mut out.grid_template_columns, columns);
        set(
            &mut out.grid_template_rows,
            self.tracks(P::GridTemplateRows),
        );
    }

    fn set_alignment(&self, out: &mut Style) {
        set(
            &mut out.align_items,
            align_items(self.keyword(P::AlignItems)),
        );
        set(
            &mut out.justify_items,
            align_items(self.keyword(P::JustifyItems)),
        );
        out.align_self = align_self_value(self.keyword(P::AlignSelf)).or(out.align_self);
        out.justify_self = align_self_value(self.keyword(P::JustifySelf)).or(out.justify_self);
        set(
            &mut out.align_content,
            align_content_value(self.keyword(P::AlignContent)),
        );
        set(
            &mut out.justify_content,
            justify_content_value(self.keyword(P::JustifyContent)),
        );
    }

    fn set_flex_and_grid_item(&self, out: &mut Style) {
        out.flex_wrap = match self.keyword(P::Wrap) {
            Some("wrap") => FlexWrap::Wrap,
            Some("wrap-reverse") => FlexWrap::WrapReverse,
            Some("balance") => FlexWrap::Balance,
            Some("balance-reverse") => FlexWrap::BalanceReverse,
            _ => FlexWrap::NoWrap,
        };
        if let Some(lines) = self.number(P::BalancedLineCount) {
            // The registry keeps this value a whole number of at least one.
            out.flex_line_count = lines.min(f64::from(u16::MAX)) as u16;
        }
        let factor = |property| self.number(property).map(|value| value as f32);
        set(&mut out.flex_grow, factor(P::Grow));
        set(&mut out.flex_shrink, factor(P::Shrink));
        let basis = match self.keyword(P::FlexBasis) {
            // CSS Flexbox 1 §7.2.3: the size of the content, whatever `width` or `height` says.
            Some("content") => Some(Dimension::content()),
            Some("fit-content") => Some(Dimension::fit_content()),
            _ => self.dimension(P::FlexBasis),
        };
        set(&mut out.flex_basis, basis);
        let placement =
            |start, end, span| grid_item_placement(&self.style.values, start, end, span);
        out.grid_column = placement(P::GridColumnStart, P::GridColumnEnd, P::GridColumnSpan);
        out.grid_row = placement(P::GridRowStart, P::GridRowEnd, P::GridRowSpan);
        let gap = self.length(P::Gap);
        set(&mut out.gap.height, self.length(P::RowGap).or(gap));
        set(&mut out.gap.width, self.length(P::ColumnGap).or(gap));
    }

    fn set_edges(&self, out: &mut Style, tag: &str) {
        let sides = |start: P, end: P| {
            if out.direction == Direction::Rtl {
                (end, start)
            } else {
                (start, end)
            }
        };
        let (left, right) = sides(P::PaddingStart, P::PaddingEnd);
        let (margin_left, margin_right) = sides(P::MarginStart, P::MarginEnd);
        set(&mut out.padding.top, self.length(P::PaddingTop));
        set(&mut out.padding.bottom, self.length(P::PaddingBottom));
        set(&mut out.padding.left, self.length(left));
        set(&mut out.padding.right, self.length(right));
        set(&mut out.margin.top, self.length_auto(P::MarginTop));
        set(&mut out.margin.bottom, self.length_auto(P::MarginBottom));
        set(&mut out.margin.left, self.length_auto(margin_left));
        set(&mut out.margin.right, self.length_auto(margin_right));
        if matches!(
            table_role_from_display(self.keyword(P::Display), tag),
            Some(
                TableRole::HeaderGroup
                    | TableRole::RowGroup
                    | TableRole::FooterGroup
                    | TableRole::Row
                    | TableRole::Cell
            )
        ) {
            out.margin = Rect::zero();
        }
        let all = self.length(P::BorderWidth);
        let border = |side| self.length(side).or(all);
        set(&mut out.border.top, border(P::BorderTopWidth));
        set(&mut out.border.right, border(P::BorderRightWidth));
        set(&mut out.border.bottom, border(P::BorderBottomWidth));
        set(&mut out.border.left, border(P::BorderLeftWidth));
    }

    fn set_size(&self, out: &mut Style) {
        set(&mut out.size.width, self.dimension(P::Width));
        set(&mut out.size.height, self.dimension(P::Height));
        if let Some(value) = self
            .number(P::AspectRatio)
            .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
        {
            out.aspect_ratio = Some(value as f32);
        }
        set(&mut out.min_size.width, self.length_auto(P::MinWidth));
        set(&mut out.min_size.height, self.length_auto(P::MinHeight));
        set(&mut out.max_size.width, self.length_auto(P::MaxWidth));
        set(&mut out.max_size.height, self.length_auto(P::MaxHeight));
    }

    fn set_position(&self, out: &mut Style) {
        out.position = match self.keyword(P::Position) {
            Some("relative") => Position::Relative,
            Some("absolute") => Position::Absolute,
            Some("fixed") => Position::Fixed,
            Some("sticky") => Position::Sticky,
            _ => Position::Static,
        };
        set(&mut out.inset.top, self.length_auto(P::Top));
        set(&mut out.inset.right, self.length_auto(P::Right));
        set(&mut out.inset.bottom, self.length_auto(P::Bottom));
        set(&mut out.inset.left, self.length_auto(P::Left));
        let rtl = out.direction == Direction::Rtl;
        out.float = match self.keyword(P::Float) {
            Some("left") => taffy::Float::Left,
            Some("right") => taffy::Float::Right,
            Some("inline-start") if rtl => taffy::Float::Right,
            Some("inline-start") => taffy::Float::Left,
            Some("inline-end") if rtl => taffy::Float::Left,
            Some("inline-end") => taffy::Float::Right,
            _ => taffy::Float::None,
        };
        out.clear = match self.keyword(P::Clear) {
            Some("left") => taffy::Clear::Left,
            Some("right") => taffy::Clear::Right,
            Some("both") => taffy::Clear::Both,
            Some("inline-start") if rtl => taffy::Clear::Right,
            Some("inline-start") => taffy::Clear::Left,
            Some("inline-end") if rtl => taffy::Clear::Left,
            Some("inline-end") => taffy::Clear::Right,
            _ => taffy::Clear::None,
        };
    }

    fn set_containment(&self, out: &mut Style) {
        let containment = BoxContainment::of(self.style, self.env, self.font_size);
        for (applies, kind) in [
            (containment.layout, taffy::Contain::LAYOUT),
            (containment.paint, taffy::Contain::PAINT),
        ] {
            if applies {
                out.contain |= kind;
            }
        }
        let overflow = |property| match self.keyword(property) {
            Some("hidden") => Overflow::Hidden,
            Some("scroll" | "auto") => Overflow::Scroll,
            Some("clip") => Overflow::Clip,
            _ => Overflow::Visible,
        };
        out.overflow.x = overflow(P::OverflowX);
        out.overflow.y = overflow(P::OverflowY);
    }
}

pub(super) fn taffy_style(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    tag: &str,
    leaf: bool,
) -> Style {
    let values = Values {
        style,
        env,
        font_size: specified_font_size_of(style, env, env.root_font_size),
    };
    let display = values
        .keyword(P::Display)
        .unwrap_or_else(|| default_display(tag));
    let mut out = Style {
        box_sizing: if values.keyword(P::BoxSizing) == Some("border-box") {
            BoxSizing::BorderBox
        } else {
            BoxSizing::ContentBox
        },
        direction: if values.keyword(P::WritingDirection) == Some("rtl") {
            Direction::Rtl
        } else {
            Direction::Ltr
        },
        text_align: match values.keyword(P::TextAlign) {
            Some("-webkit-left") => taffy::TextAlign::LegacyLeft,
            Some("-webkit-center") => taffy::TextAlign::LegacyCenter,
            Some("-webkit-right") => taffy::TextAlign::LegacyRight,
            _ => taffy::TextAlign::Auto,
        },
        ..Default::default()
    };
    values.set_display(&mut out, display);
    if out.display == Display::Grid {
        values.set_grid(&mut out, display);
    }
    values.set_alignment(&mut out);
    values.set_flex_and_grid_item(&mut out);
    values.set_edges(&mut out, tag);
    values.set_size(&mut out);
    values.set_position(&mut out);
    values.set_containment(&mut out);
    if matches!(
        tag,
        "input" | "select" | "textarea" | "img" | "video" | "canvas"
    ) {
        out.item_is_compressible_replaced = true;
    }
    // A block-level replaced box keeps its natural width (CSS 2.1 §10.3.4); a frame and a
    // sound player are replaced too, so Chrome keeps them 300px wide in a narrower block.
    out.item_is_replaced = matches!(
        tag,
        "img" | "video" | "canvas" | "iframe" | "embed" | "audio"
    );
    if tag == "table"
        || matches!(display, "table" | "inline-table")
        || leaf
            && matches!(
                display,
                "inline" | "inline-block" | "inline-flex" | "inline-grid" | "inline-table"
            )
    {
        out.item_is_table = true;
    }
    out
}
