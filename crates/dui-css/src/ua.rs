//! Embedded HTML user-agent cascade data.
//!
//! The table is clean-room data derived from the HTML Standard's Rendering section.
//! Values the standard leaves to the user agent use the versioned Chromium baseline
//! recorded beside the stylesheet. This module is data-only and performs no I/O.

use crate::cascade::{CascadeTable, parse_file};
use crate::source::StylesheetFile;
use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

pub const HTML_USER_AGENT_VERSION: u32 = 1;
pub const HTML_USER_AGENT_PATH: &str = "dui-css/rules/html-user-agent.v1.css";
pub const HTML_USER_AGENT_CSS: &str = include_str!("../rules/html-user-agent.v1.css");
pub const SVG_USER_AGENT_PATH: &str = "dui-css/rules/svg-user-agent.v1.css";
pub const SVG_USER_AGENT_CSS: &str = include_str!("../rules/svg-user-agent.v1.css");
pub const CHROMIUM_UA_BASELINE_PATH: &str = "dui-css/rules/browser-chromium-ua-baseline.v1.json";
pub const CHROMIUM_UA_BASELINE: &str =
    include_str!("../rules/browser-chromium-ua-baseline.v1.json");

fn empty_table(limit: &str) -> CascadeTable {
    CascadeTable {
        model: dui_core::source_model::BuiltCssCascade {
            version: HTML_USER_AGENT_VERSION,
            support_baseline: None,
            layers: Vec::new(),
            rules: Vec::new(),
            registered_properties: Vec::new(),
            keyframes: Vec::new(),
            candidate_sets: Vec::new(),
            match_limits: vec![limit.into()],
            unknown_sheets: Vec::new(),
        },
        ids: Default::default(),
    }
}

/// Parses one embedded user-agent sheet and prefixes its rule ids so they cannot collide
/// with project rules or with the other user-agent sheet.
fn parse_user_agent_sheet(path: &str, css: &str, id_prefix: &str) -> Option<CascadeTable> {
    let file = StylesheetFile::parse(path, css.to_owned()).ok()?;
    let mut table = parse_file(&file);
    for rule in &mut table.model.rules {
        rule.id = format!("{id_prefix}{}", rule.id);
        for declaration in &mut rule.declarations {
            declaration.from.syntax = m::StyleSyntax::UserAgent;
        }
    }
    for ids in table.ids.values_mut() {
        for id in ids {
            *id = format!("{id_prefix}{id}");
        }
    }
    Some(table)
}

/// Each specification sheet keeps its own `@namespace` default, so the HTML and SVG sheets
/// are parsed separately (CSS Namespaces 3 §2 scopes a declaration to its style sheet) and
/// then appended in one origin. Rules of the two sheets never match the same element.
fn build() -> CascadeTable {
    let (Some(mut table), Some(svg)) = (
        parse_user_agent_sheet(HTML_USER_AGENT_PATH, HTML_USER_AGENT_CSS, "ua-"),
        parse_user_agent_sheet(SVG_USER_AGENT_PATH, SVG_USER_AGENT_CSS, "ua-svg-"),
    ) else {
        return empty_table("embedded HTML user-agent stylesheet parse failure");
    };
    let offset = table
        .model
        .rules
        .iter()
        .map(|rule| rule.source_order)
        .max()
        .unwrap_or(0);
    for mut rule in svg.model.rules {
        rule.source_order += offset;
        table.model.rules.push(rule);
    }
    table.ids.extend(svg.ids);
    let mut limits: std::collections::BTreeSet<String> =
        table.model.match_limits.drain(..).collect();
    limits.extend(svg.model.match_limits);
    table.model.match_limits = limits.into_iter().collect();
    table
}

/// Parsed user-agent cascade table. Rule ids carry a `ua-` prefix so they cannot
/// collide with ids in a project stylesheet when consumers evaluate them together.
pub fn html_user_agent_cascade() -> &'static CascadeTable {
    static TABLE: OnceLock<CascadeTable> = OnceLock::new();
    TABLE.get_or_init(build)
}

/// Versioned synthetic source-file fact for the embedded user-agent data. Expansion adds
/// this entry only to expanded artifacts so UA declaration locations resolve like other facts.
pub fn html_user_agent_source_file() -> m::SourceFile {
    m::SourceFile {
        path: HTML_USER_AGENT_PATH.to_owned(),
        language: m::Language::Css,
        sha256: format!("{:x}", Sha256::digest(HTML_USER_AGENT_CSS.as_bytes())),
        imports: Vec::new(),
    }
}

/// Versioned synthetic source-file fact for the embedded SVG user-agent data.
pub fn svg_user_agent_source_file() -> m::SourceFile {
    m::SourceFile {
        path: SVG_USER_AGENT_PATH.to_owned(),
        language: m::Language::Css,
        sha256: format!("{:x}", Sha256::digest(SVG_USER_AGENT_CSS.as_bytes())),
        imports: Vec::new(),
    }
}

/// Versioned synthetic source-file fact for the measured Chromium UA baseline.
pub fn chromium_ua_baseline_source_file() -> m::SourceFile {
    m::SourceFile {
        path: CHROMIUM_UA_BASELINE_PATH.to_owned(),
        language: m::Language::Json,
        sha256: format!("{:x}", Sha256::digest(CHROMIUM_UA_BASELINE.as_bytes())),
        imports: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_user_agent_table_is_versioned_supported_and_attributed() {
        let table = html_user_agent_cascade();
        assert!(!table.model.rules.is_empty());
        assert!(
            table.model.match_limits.is_empty(),
            "{:?}",
            table.model.match_limits
        );
        assert!(
            table
                .model
                .rules
                .iter()
                .all(|rule| rule.id.starts_with("ua-r") || rule.id.starts_with("ua-svg-r"))
        );
        assert!(table.model.rules.iter().all(|rule| {
            rule.declarations
                .iter()
                .all(|declaration| declaration.from.syntax == m::StyleSyntax::UserAgent)
        }));
        assert!(CHROMIUM_UA_BASELINE.contains("\"engine\": \"chromium\""));
        assert!(CHROMIUM_UA_BASELINE.contains("getComputedStyle"));
    }

    #[test]
    fn svg_text_user_agent_defaults_are_present() {
        let table = html_user_agent_cascade();
        let rule = table
            .model
            .rules
            .iter()
            .find(|rule| rule.selector == "text")
            .expect("SVG text user-agent rule");
        for (css_property, expected) in [("display", "block"), ("white-space", "nowrap")] {
            assert!(
                rule.declarations.iter().any(|declaration| {
                    declaration.longhands.iter().any(|longhand| {
                        longhand.css_property == css_property
                            && matches!(
                                &longhand.value,
                                m::StyleValue::Keyword { value } if value == expected
                            )
                    })
                }),
                "text {css_property} must be {expected}: {rule:#?}"
            );
        }
    }

    #[test]
    fn form_control_overflow_clip_defaults_are_important() {
        let table = html_user_agent_cascade();
        for selector in [
            r#"input:not([type="checkbox"]):not([type="radio"]):not([type="range"])"#,
            "select",
        ] {
            let rules: Vec<_> = table
                .model
                .rules
                .iter()
                .filter(|rule| rule.selector == selector)
                .collect();
            assert!(!rules.is_empty(), "missing user-agent rule {selector}");
            for css_property in ["overflow-x", "overflow-y"] {
                assert!(
                    rules.iter().any(|rule| {
                        rule.declarations.iter().any(|declaration| {
                            declaration.important
                                && declaration.longhands.iter().any(|longhand| {
                                    longhand.css_property == css_property
                                        && matches!(
                                            &longhand.value,
                                            m::StyleValue::Keyword { value } if value == "clip"
                                        )
                                })
                        })
                    }),
                    "{selector} {css_property} must be clip !important"
                );
            }
        }
    }
}
