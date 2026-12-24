//! The grid shorthands and `columns`.

use super::expansion::Expansion;
use super::targets::shorthand_targets;
use crate::cascade::property_name::css_property;

/// `grid-template`.
pub(super) fn template(name: &str, expansion: &mut Expansion<'_>) {
    match crate::value::grid_template_shorthand(expansion.value) {
        Ok(parts) => {
            expansion.set_value("grid-template-columns", parts.columns);
            expansion.set_value("grid-template-rows", parts.rows);
            expansion.set_value("grid-template-areas", parts.areas);
        }
        Err(reason) => fail(name, reason, expansion),
    }
}

/// `grid`.
pub(super) fn grid(name: &str, expansion: &mut Expansion<'_>) {
    match crate::value::grid_shorthand(expansion.value) {
        Ok(parts) => {
            expansion.set_value("grid-template-columns", parts.columns);
            expansion.set_value("grid-template-rows", parts.rows);
            expansion.set_value("grid-template-areas", parts.areas);
            expansion.set_value("grid-auto-flow", parts.auto_flow);
            expansion.set_value("grid-auto-columns", parts.auto_columns);
            expansion.set_value("grid-auto-rows", parts.auto_rows);
        }
        Err(reason) => fail(name, reason, expansion),
    }
}

fn fail(name: &str, reason: &str, expansion: &mut Expansion<'_>) {
    for property in shorthand_targets(name).unwrap_or_default() {
        expansion.set_unresolved(property, reason);
    }
}

/// `grid-column` and `grid-row`.
pub(super) fn line_pair(name: &str, expansion: &mut Expansion<'_>) {
    let Some([start, end]) = crate::value::grid_line_pair(expansion.value) else {
        return expansion.fail_shorthand(name);
    };
    expansion.set(&format!("{name}-start"), start);
    expansion.set(&format!("{name}-end"), end);
}

/// `grid-area`.
pub(super) fn area(name: &str, expansion: &mut Expansion<'_>) {
    let Some([row_start, column_start, row_end, column_end]) =
        crate::value::grid_area_lines(expansion.value)
    else {
        return expansion.fail_shorthand(name);
    };
    expansion.set("grid-row-start", row_start);
    expansion.set("grid-column-start", column_start);
    expansion.set("grid-row-end", row_end);
    expansion.set("grid-column-end", column_end);
}

/// `columns`.
pub(super) fn columns(name: &str, expansion: &mut Expansion<'_>) {
    let Some(parts) = crate::value::columns_shorthand(name, expansion.value) else {
        return expansion.fail_shorthand(name);
    };
    for (property, typed) in parts {
        expansion.set_value(css_property(property).unwrap_or("column-width"), typed);
    }
}
