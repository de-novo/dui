//! The part an element plays in a table.

use crate::{engine::style_values::keyword, style::ComputedStyle};
use dui_core::source_model as sm;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::engine) enum TableRole {
    Table,
    HeaderGroup,
    RowGroup,
    FooterGroup,
    Row,
    Cell,
    Caption,
    Column,
}

pub(in crate::engine) fn table_role_from_display(
    display: Option<&str>,
    tag: &str,
) -> Option<TableRole> {
    if let Some(display) = display {
        return match display {
            "table" | "inline-table" => Some(TableRole::Table),
            "table-header-group" => Some(TableRole::HeaderGroup),
            "table-row-group" => Some(TableRole::RowGroup),
            "table-footer-group" => Some(TableRole::FooterGroup),
            "table-row" => Some(TableRole::Row),
            "table-cell" => Some(TableRole::Cell),
            "table-caption" => Some(TableRole::Caption),
            "table-column" | "table-column-group" => Some(TableRole::Column),
            _ => None,
        };
    }
    match tag {
        "table" => Some(TableRole::Table),
        "thead" => Some(TableRole::HeaderGroup),
        "tbody" => Some(TableRole::RowGroup),
        "tfoot" => Some(TableRole::FooterGroup),
        "tr" => Some(TableRole::Row),
        "td" | "th" => Some(TableRole::Cell),
        "caption" => Some(TableRole::Caption),
        "col" | "colgroup" => Some(TableRole::Column),
        _ => None,
    }
}

pub(in crate::engine) fn table_role(
    element: &sm::Element,
    style: &ComputedStyle,
) -> Option<TableRole> {
    table_role_from_display(
        keyword(&style.values, sm::StyleProperty::Display),
        &element.tag,
    )
}

pub(super) fn caption_side_bottom(style: &ComputedStyle) -> bool {
    keyword(&style.values, sm::StyleProperty::CaptionSide) == Some("bottom")
}
