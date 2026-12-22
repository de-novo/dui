//! `@property` registrations.

use super::text::{split_declarations, string_contents};
use crate::source::Stylesheet;
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

pub(super) fn property_registration<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
) -> Option<m::BuiltCssRegisteredProperty> {
    let text = file.text(node);
    let body_start = text.find('{')?;
    let body_end = text.rfind('}')?;
    if body_end <= body_start {
        return None;
    }
    let name = text["@property".len()..body_start].trim();
    if !name.starts_with("--") {
        return None;
    }
    let mut syntax = None;
    let mut inherits = None;
    let mut initial_value = None;
    for declaration in split_declarations(&text[body_start + 1..body_end]) {
        let Some((property, value)) = declaration.split_once(':') else {
            continue;
        };
        match property.trim().to_ascii_lowercase().as_str() {
            "syntax" => syntax = string_contents(value),
            "inherits" => {
                inherits = match value.trim().to_ascii_lowercase().as_str() {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => None,
                };
            }
            "initial-value" => {
                let value = value.trim();
                if !value.is_empty() {
                    initial_value = Some(value.to_owned());
                }
            }
            _ => {}
        }
    }
    let syntax = syntax?;
    let inherits = inherits?;
    // Outside the universal syntax an omitted initial value invalidates the registration.
    // Consumers validate the initial token stream they rely on; unsupported syntax stays
    // explicit evidence and makes the environment unknown rather than unregistered.
    if syntax != "*" && initial_value.is_none() {
        return None;
    }
    Some(m::BuiltCssRegisteredProperty {
        name: name.to_owned(),
        syntax,
        inherits,
        initial_value,
        location: file.loc(node),
    })
}
