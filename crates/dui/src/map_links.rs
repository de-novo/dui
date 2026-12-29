//! Leads the links of a map to its screens with what `stacks.toml` says about the router.

use crate::stacks::{self, RouteOrderRule};
use dui_core::source_model::SourceModel;
use dui_expand::link_targets::{RouteOrder, Router, resolve_links};
use serde_json::Value;
use std::{fs, path::Path};

/// The rule of the only router that the package of the project declares.
fn declared_rule(project: &Path) -> Option<RouteOrderRule> {
    let text = fs::read_to_string(project.join("package.json")).ok()?;
    let package: Value = serde_json::from_str(&text).ok()?;
    stacks::route_order_rule(|stack| stacks::package_declares_any(&package, &stack.packages, false))
}

/// `others` are the patterns of the routes that are no screen of the map.
pub(crate) fn resolve(project: &Path, model: &mut SourceModel, others: &[String]) {
    resolve_ordered(declared_rule(project), model, &[], others);
}

/// The same for a router whose routes are known in the order it has them.
pub(crate) fn resolve_in_order(project: &Path, model: &mut SourceModel, screens: &[String]) {
    resolve_ordered(declared_rule(project), model, screens, &[]);
}

/// The same for the routes that the files of an application are, whatever its package says.
pub(crate) fn resolve_for_adapter(adapter: &str, model: &mut SourceModel, others: &[String]) {
    let rule = stacks::route_order_rule(|stack| stack.adapter == adapter);
    resolve_ordered(rule, model, &[], others);
}

fn resolve_ordered(
    rule: Option<RouteOrderRule>,
    model: &mut SourceModel,
    screens: &[String],
    others: &[String],
) {
    let order = match rule {
        Some(RouteOrderRule::Closest) => RouteOrder::Closest,
        Some(RouteOrderRule::Declared) if !screens.is_empty() => RouteOrder::Declared(screens),
        Some(RouteOrderRule::Declared) | None => RouteOrder::Unknown,
    };
    resolve_links(model, Router { order, others });
}
