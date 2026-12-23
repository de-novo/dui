//! Where the selector of a rule applies: the root, the body or a theme.

use super::{Scope, Target};
use dui_core::source_model as m;

pub(super) struct Placement {
    pub(super) target: Target,
    pub(super) specificity: u32,
    pub(super) uncertain: bool,
    pub(super) scheme: Option<m::ColorScheme>,
    pub(super) scope: Scope,
}

pub(super) fn style_placements(selector: &str) -> Vec<Placement> {
    split_selector_list(selector)
        .into_iter()
        .filter_map(style_placement)
        .collect()
}

pub(super) fn var_placements(selector: &str) -> Vec<Placement> {
    split_selector_list(selector)
        .into_iter()
        .filter_map(var_placement)
        .collect()
}

fn style_placement(selector: &str) -> Option<Placement> {
    let selector = selector.trim();
    if selector.is_empty() {
        return None;
    }
    if let Some(scheme) = theme_scheme(selector) {
        let target = if selector.starts_with("body") {
            Target::Body
        } else if selector == ".dark" || selector == ".light" {
            return None;
        } else {
            Target::Root
        };
        return Some(Placement {
            target,
            specificity: 2048,
            uncertain: false,
            scheme: Some(scheme),
            scope: scope_for(scheme),
        });
    }
    match document_selector(selector) {
        Some((target, true, specificity)) => Some(Placement {
            target,
            specificity,
            uncertain: false,
            scheme: None,
            scope: if target == Target::Body {
                Scope::Body
            } else {
                Scope::Root
            },
        }),
        Some((target, false, specificity)) => Some(Placement {
            target,
            specificity,
            uncertain: true,
            scheme: None,
            scope: if target == Target::Body {
                Scope::Body
            } else {
                Scope::Root
            },
        }),
        None => None,
    }
}

fn var_placement(selector: &str) -> Option<Placement> {
    let selector = selector.trim();
    if let Some(scheme) = theme_scheme(selector) {
        let on_body = selector.starts_with("body");
        return Some(Placement {
            target: if on_body { Target::Body } else { Target::Root },
            specificity: if on_body { 1025 } else { 1024 },
            uncertain: false,
            scheme: Some(scheme),
            scope: scope_for(scheme),
        });
    }
    match document_selector(selector) {
        Some((Target::Body, certain, specificity)) => Some(Placement {
            target: Target::Body,
            specificity,
            uncertain: !certain,
            scheme: None,
            scope: Scope::Body,
        }),
        Some((Target::Root, certain, specificity)) => Some(Placement {
            target: Target::Root,
            specificity,
            uncertain: !certain,
            scheme: None,
            scope: Scope::Root,
        }),
        None => None,
    }
}

pub(super) fn scope_for(scheme: m::ColorScheme) -> Scope {
    match scheme {
        m::ColorScheme::Dark => Scope::Dark,
        m::ColorScheme::Light => Scope::Light,
    }
}

fn theme_scheme(selector: &str) -> Option<m::ColorScheme> {
    for (name, scheme) in [
        ("dark", m::ColorScheme::Dark),
        ("light", m::ColorScheme::Light),
    ] {
        let variants = [
            format!(".{name}"),
            format!(":root.{name}"),
            format!("html.{name}"),
            format!(":host.{name}"),
            format!("body.{name}"),
            format!("[data-theme={name}]"),
            format!(":root[data-theme={name}]"),
            format!("html[data-theme={name}]"),
            format!("[data-theme=\"{name}\"]"),
            format!("[data-theme='{name}']"),
            format!(":root[data-theme=\"{name}\"]"),
            format!(":root[data-theme='{name}']"),
            format!("html[data-theme=\"{name}\"]"),
            format!("html[data-theme='{name}']"),
        ];
        if variants.iter().any(|variant| variant == selector) {
            return Some(scheme);
        }
    }
    None
}

/// `(target, certain, specificity)`. Unknown extra conditions stay in the cascade as challenges.
fn document_selector(selector: &str) -> Option<(Target, bool, u32)> {
    let selector = selector.trim();
    let certain = |target, specificity| Some((target, true, specificity));
    match selector {
        "body" => return certain(Target::Body, 1),
        "html" => return certain(Target::Root, 1),
        ":root" | ":host" => return certain(Target::Root, 1024),
        "html body" | "html > body" => return certain(Target::Body, 2),
        ":root body" | ":root > body" | ":host body" | ":host > body" => {
            return certain(Target::Body, 1025);
        }
        _ => {}
    }
    let subject = selector.split_whitespace().last().unwrap_or(selector);
    let target = if subject.starts_with("body") {
        Target::Body
    } else if subject.starts_with("html")
        || subject.starts_with(":root")
        || subject.starts_with(":host")
    {
        Target::Root
    } else {
        return None;
    };
    Some((target, false, 2048))
}

fn split_selector_list(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    let tail = text[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}
