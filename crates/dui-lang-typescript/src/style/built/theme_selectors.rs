//! Owns selectors that apply a rule in one color theme.

use super::selector_text::split_selector_list;
use dui_core::source_model as m;
use dui_css::value::css_ident;

pub(super) fn theme_rule_selector(selectors: &str, class: &str) -> bool {
    let plain = format!(".{class}");
    let root = format!(":root.{class}");
    let html = format!("html.{class}");
    let host = format!(":host.{class}");
    let attr = format!("[data-theme={class}]");
    let root_attr = format!(":root[data-theme={class}]");
    let html_attr = format!("html[data-theme={class}]");
    split_selector_list(selectors).into_iter().any(|selector| {
        matches!(selector, s if s == plain || s == root || s == html || s == host || s == attr || s == root_attr || s == html_attr)
    })
}

pub(super) fn theme_variant_class(selector: &str) -> Option<String> {
    selector_theme_scope(selector)?;
    let end = [":is(", ":where("]
        .into_iter()
        .filter_map(|needle| selector.find(needle))
        .min()
        .unwrap_or(selector.len());
    let prefix = selector[..end].trim();
    css_ident(prefix.strip_prefix('.')?)
}

pub(super) fn selector_theme_scope(selectors: &str) -> Option<m::ColorScheme> {
    fn scoped(selector: &str, name: &str) -> bool {
        let class = format!(".{name}");
        let data = format!("[data-theme={name}");
        let quoted = format!("[data-theme='{name}'");
        let double = format!("[data-theme=\"{name}\"");
        selector.contains(&data)
            || selector.contains(&quoted)
            || selector.contains(&double)
            || selector.contains(&format!(":is({class} "))
            || selector.contains(&format!(":where({class} "))
            || selector.starts_with(&format!("{class} "))
            || selector.contains(&format!(" {class} "))
            || selector.contains(&format!("html{class}"))
            || selector.contains(&format!(":root{class}"))
    }
    let mut found = None;
    for selector in split_selector_list(selectors) {
        let dark = scoped(selector, "dark");
        let light = scoped(selector, "light");
        let current = match (dark, light) {
            (true, false) => m::ColorScheme::Dark,
            (false, true) => m::ColorScheme::Light,
            _ => return None,
        };
        if found.is_some_and(|scheme| scheme != current) {
            return None;
        }
        found = Some(current);
    }
    found
}
