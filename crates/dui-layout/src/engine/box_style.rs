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
use dui_core::source_model as sm;
use taffy::{
    Direction, Overflow,
    prelude::{
        BoxSizing, Dimension, Display, FlexDirection, FlexWrap, GridAutoFlow, Position, Rect, Size,
        Style,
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
}

impl BoxContainment {
    pub(super) fn of(style: &ComputedStyle, env: LayoutEnvironment, font_size: f64) -> Self {
        use sm::StyleProperty as P;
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
        let intrinsic = |property| {
            style
                .values
                .get(&property)
                .and_then(|value| value_length_px(value, env, font_size, 0.0))
        };
        Self {
            layout: skipped || shown || kinds.contains(&"layout"),
            paint: skipped || shown || kinds.contains(&"paint"),
            size: (skipped || kinds.contains(&"size")).then(|| Size {
                width: intrinsic(P::ContainedIntrinsicWidth),
                height: intrinsic(P::ContainedIntrinsicHeight),
            }),
            inline: kinds
                .contains(&"inline-size")
                .then(|| intrinsic(P::ContainedIntrinsicWidth).unwrap_or(0.0)),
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

pub(super) fn taffy_style(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    tag: &str,
    leaf: bool,
) -> Style {
    let mut out = Style {
        box_sizing: if keyword(&style.values, sm::StyleProperty::BoxSizing) == Some("border-box") {
            BoxSizing::BorderBox
        } else {
            BoxSizing::ContentBox
        },
        direction: if keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl") {
            Direction::Rtl
        } else {
            Direction::Ltr
        },
        ..Default::default()
    };
    out.text_align = match keyword(&style.values, sm::StyleProperty::TextAlign) {
        Some("-webkit-left") => taffy::TextAlign::LegacyLeft,
        Some("-webkit-center") => taffy::TextAlign::LegacyCenter,
        Some("-webkit-right") => taffy::TextAlign::LegacyRight,
        _ => taffy::TextAlign::Auto,
    };
    let font_size = specified_font_size_of(style, env, env.root_font_size);
    let explicit_display = keyword(&style.values, sm::StyleProperty::Display);
    let display = explicit_display.unwrap_or_else(|| default_display(tag));
    let direction = keyword(&style.values, sm::StyleProperty::Direction);
    if direction == Some("overlay") {
        out.display = Display::Grid;
    } else if let Some(flex_direction) = direction.and_then(|value| match value {
        "row" => Some(FlexDirection::Row),
        "column" => Some(FlexDirection::Column),
        "row-reverse" => Some(FlexDirection::RowReverse),
        "column-reverse" => Some(FlexDirection::ColumnReverse),
        _ => None,
    }) {
        out.display = match explicit_display {
            None => Display::Flex,
            Some("none" | "contents" | "table-column" | "table-column-group") => Display::None,
            Some("flex" | "inline-flex") => Display::Flex,
            Some("grid" | "inline-grid" | "table-row") => Display::Grid,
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
            _ => Display::Block,
        };
    }
    if out.display == Display::Flex
        && keyword(&style.values, sm::StyleProperty::Direction).is_none()
    {
        out.flex_direction = FlexDirection::Row;
    }
    if out.display == Display::Grid {
        let implicit_grid = matches!(display, "grid" | "inline-grid")
            && [
                sm::StyleProperty::GridAutoFlow,
                sm::StyleProperty::GridAutoColumns,
                sm::StyleProperty::GridAutoRows,
            ]
            .iter()
            .any(|property| {
                style.values.contains_key(property)
                    || style.unresolved_values.contains_key(property)
            });
        if implicit_grid {
            if keyword(&style.values, sm::StyleProperty::GridAutoFlow) == Some("column") {
                out.grid_auto_flow = GridAutoFlow::Column;
            }
            if let Some(columns) = grid_tracks(
                style.values.get(&sm::StyleProperty::GridAutoColumns),
                env,
                font_size,
            ) {
                out.grid_auto_columns = columns;
            }
            if let Some(rows) = grid_tracks(
                style.values.get(&sm::StyleProperty::GridAutoRows),
                env,
                font_size,
            ) {
                out.grid_auto_rows = rows;
            }
        }
        if matches!(display, "grid" | "inline-grid") {
            out.grid_template_areas =
                grid_template_areas_style(style.values.get(&sm::StyleProperty::GridTemplateAreas));
        }
        if let Some(columns) = grid_tracks(
            style.values.get(&sm::StyleProperty::GridTemplateColumns),
            env,
            font_size,
        )
        .or_else(|| {
            auto_fit_grid_tracks(
                style.values.get(&sm::StyleProperty::GridColumnMinimum),
                env,
                font_size,
            )
        }) {
            out.grid_template_columns = columns;
        }
        if let Some(rows) = grid_tracks(
            style.values.get(&sm::StyleProperty::GridTemplateRows),
            env,
            font_size,
        ) {
            out.grid_template_rows = rows;
        }
    }
    out.flex_wrap = match keyword(&style.values, sm::StyleProperty::Wrap) {
        Some("wrap") => FlexWrap::Wrap,
        Some("wrap-reverse") => FlexWrap::WrapReverse,
        Some("balance") => FlexWrap::Balance,
        Some("balance-reverse") => FlexWrap::BalanceReverse,
        _ => FlexWrap::NoWrap,
    };
    if let Some(lines) = number(&style.values, sm::StyleProperty::BalancedLineCount) {
        // The registry keeps this value a whole number of at least one.
        out.flex_line_count = lines.min(f64::from(u16::MAX)) as u16;
    }
    if let Some(value) = align_items(keyword(&style.values, sm::StyleProperty::AlignItems)) {
        out.align_items = value;
    }
    if let Some(value) = align_self_value(keyword(&style.values, sm::StyleProperty::AlignSelf)) {
        out.align_self = Some(value);
    }
    if let Some(value) = align_items(keyword(&style.values, sm::StyleProperty::JustifyItems)) {
        out.justify_items = value;
    }
    if let Some(value) = align_self_value(keyword(&style.values, sm::StyleProperty::JustifySelf)) {
        out.justify_self = Some(value);
    }
    if let Some(value) =
        align_content_value(keyword(&style.values, sm::StyleProperty::AlignContent))
    {
        out.align_content = value;
    }
    if let Some(value) =
        justify_content_value(keyword(&style.values, sm::StyleProperty::JustifyContent))
    {
        out.justify_content = value;
    }
    if let Some(value) = number(&style.values, sm::StyleProperty::Grow) {
        out.flex_grow = value as f32;
    }
    if let Some(value) = number(&style.values, sm::StyleProperty::Shrink) {
        out.flex_shrink = value as f32;
    }
    if let Some(value) = match keyword(&style.values, sm::StyleProperty::FlexBasis) {
        // CSS Flexbox 1 §7.2.3: the size of the content, whatever `width` or `height` says.
        Some("content") => Some(Dimension::content()),
        Some("fit-content") => Some(Dimension::fit_content()),
        _ => dimension(
            env,
            font_size,
            style.values.get(&sm::StyleProperty::FlexBasis),
        ),
    } {
        out.flex_basis = value;
    }
    out.grid_column = grid_item_placement(
        &style.values,
        sm::StyleProperty::GridColumnStart,
        sm::StyleProperty::GridColumnEnd,
        sm::StyleProperty::GridColumnSpan,
    );
    out.grid_row = grid_item_placement(
        &style.values,
        sm::StyleProperty::GridRowStart,
        sm::StyleProperty::GridRowEnd,
        sm::StyleProperty::GridRowSpan,
    );

    let gap = length(env, font_size, style.values.get(&sm::StyleProperty::Gap));
    let row_gap = length(env, font_size, style.values.get(&sm::StyleProperty::RowGap)).or(gap);
    let column_gap = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::ColumnGap),
    )
    .or(gap);
    if let Some(value) = row_gap {
        out.gap.height = value;
    }
    if let Some(value) = column_gap {
        out.gap.width = value;
    }

    let padding_start = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::PaddingStart),
    );
    let padding_end = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::PaddingEnd),
    );
    if let Some(value) = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::PaddingTop),
    ) {
        out.padding.top = value;
    }
    if let Some(value) = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::PaddingBottom),
    ) {
        out.padding.bottom = value;
    }
    if let Some(value) = if out.direction == Direction::Rtl {
        padding_end
    } else {
        padding_start
    } {
        out.padding.left = value;
    }
    if let Some(value) = if out.direction == Direction::Rtl {
        padding_start
    } else {
        padding_end
    } {
        out.padding.right = value;
    }

    let margin_start = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MarginStart),
    );
    let margin_end = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MarginEnd),
    );
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MarginTop),
    ) {
        out.margin.top = value;
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MarginBottom),
    ) {
        out.margin.bottom = value;
    }
    if let Some(value) = if out.direction == Direction::Rtl {
        margin_end
    } else {
        margin_start
    } {
        out.margin.left = value;
    }
    if let Some(value) = if out.direction == Direction::Rtl {
        margin_start
    } else {
        margin_end
    } {
        out.margin.right = value;
    }

    if matches!(
        table_role_from_display(keyword(&style.values, sm::StyleProperty::Display), tag),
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

    for (property, apply) in [
        (sm::StyleProperty::BorderTopWidth, 0usize),
        (sm::StyleProperty::BorderRightWidth, 1usize),
        (sm::StyleProperty::BorderBottomWidth, 2usize),
        (sm::StyleProperty::BorderLeftWidth, 3usize),
    ] {
        if let Some(value) = length(env, font_size, style.values.get(&property)) {
            match apply {
                0 => out.border.top = value,
                1 => out.border.right = value,
                2 => out.border.bottom = value,
                _ => out.border.left = value,
            }
        }
    }
    if let Some(value) = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::BorderWidth),
    ) {
        out.border = Rect {
            left: value,
            right: value,
            top: value,
            bottom: value,
        };
        for property in [
            sm::StyleProperty::BorderTopWidth,
            sm::StyleProperty::BorderRightWidth,
            sm::StyleProperty::BorderBottomWidth,
            sm::StyleProperty::BorderLeftWidth,
        ] {
            if let Some(specific) = length(env, font_size, style.values.get(&property)) {
                if property == sm::StyleProperty::BorderTopWidth {
                    out.border.top = specific;
                }
                if property == sm::StyleProperty::BorderRightWidth {
                    out.border.right = specific;
                }
                if property == sm::StyleProperty::BorderBottomWidth {
                    out.border.bottom = specific;
                }
                if property == sm::StyleProperty::BorderLeftWidth {
                    out.border.left = specific;
                }
            }
        }
    }

    if let Some(value) = dimension(env, font_size, style.values.get(&sm::StyleProperty::Width)) {
        out.size.width = value;
    }
    if let Some(value) = dimension(env, font_size, style.values.get(&sm::StyleProperty::Height)) {
        out.size.height = value;
    }
    if let Some(value) = number(&style.values, sm::StyleProperty::AspectRatio)
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
    {
        out.aspect_ratio = Some(value as f32);
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MinWidth),
    ) {
        out.min_size.width = value;
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MinHeight),
    ) {
        out.min_size.height = value;
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MaxWidth),
    ) {
        out.max_size.width = value;
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MaxHeight),
    ) {
        out.max_size.height = value;
    }

    out.position = match keyword(&style.values, sm::StyleProperty::Position) {
        Some("relative") => Position::Relative,
        Some("absolute") => Position::Absolute,
        Some("fixed") => Position::Fixed,
        Some("sticky") => Position::Sticky,
        _ => Position::Static,
    };
    let containment = BoxContainment::of(style, env, font_size);
    for (applies, kind) in [
        (containment.layout, taffy::Contain::LAYOUT),
        (containment.paint, taffy::Contain::PAINT),
    ] {
        if applies {
            out.contain |= kind;
        }
    }
    if let Some(value) = length_auto(env, font_size, style.values.get(&sm::StyleProperty::Top)) {
        out.inset.top = value;
    }
    if let Some(value) = length_auto(env, font_size, style.values.get(&sm::StyleProperty::Right)) {
        out.inset.right = value;
    }
    if let Some(value) = length_auto(env, font_size, style.values.get(&sm::StyleProperty::Bottom)) {
        out.inset.bottom = value;
    }
    if let Some(value) = length_auto(env, font_size, style.values.get(&sm::StyleProperty::Left)) {
        out.inset.left = value;
    }

    let rtl = out.direction == Direction::Rtl;
    out.float = match keyword(&style.values, sm::StyleProperty::Float) {
        Some("left") => taffy::Float::Left,
        Some("right") => taffy::Float::Right,
        Some("inline-start") if rtl => taffy::Float::Right,
        Some("inline-start") => taffy::Float::Left,
        Some("inline-end") if rtl => taffy::Float::Left,
        Some("inline-end") => taffy::Float::Right,
        _ => taffy::Float::None,
    };
    out.clear = match keyword(&style.values, sm::StyleProperty::Clear) {
        Some("left") => taffy::Clear::Left,
        Some("right") => taffy::Clear::Right,
        Some("both") => taffy::Clear::Both,
        Some("inline-start") if rtl => taffy::Clear::Right,
        Some("inline-start") => taffy::Clear::Left,
        Some("inline-end") if rtl => taffy::Clear::Left,
        Some("inline-end") => taffy::Clear::Right,
        _ => taffy::Clear::None,
    };

    out.overflow.x = match keyword(&style.values, sm::StyleProperty::OverflowX) {
        Some("hidden") => Overflow::Hidden,
        Some("scroll") | Some("auto") => Overflow::Scroll,
        Some("clip") => Overflow::Clip,
        _ => Overflow::Visible,
    };
    out.overflow.y = match keyword(&style.values, sm::StyleProperty::OverflowY) {
        Some("hidden") => Overflow::Hidden,
        Some("scroll") | Some("auto") => Overflow::Scroll,
        Some("clip") => Overflow::Clip,
        _ => Overflow::Visible,
    };
    if matches!(
        tag,
        "input" | "select" | "textarea" | "img" | "video" | "canvas"
    ) {
        out.item_is_compressible_replaced = true;
        out.item_is_replaced = matches!(tag, "img" | "video" | "canvas");
    }
    if tag == "table" || matches!(display, "table" | "inline-table") {
        out.item_is_table = true;
    }
    if leaf
        && matches!(
            display,
            "inline" | "inline-block" | "inline-flex" | "inline-grid" | "inline-table"
        )
    {
        out.item_is_table = true;
    }
    out
}
