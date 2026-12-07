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
pub const CHROMIUM_UA_BASELINE_PATH: &str = "dui-css/rules/browser-chromium-ua-baseline.v1.json";
pub const CHROMIUM_UA_BASELINE: &str =
    include_str!("../rules/browser-chromium-ua-baseline.v1.json");

fn build() -> CascadeTable {
    let Ok(file) = StylesheetFile::parse(HTML_USER_AGENT_PATH, HTML_USER_AGENT_CSS.to_owned())
    else {
        return CascadeTable {
            model: dui_core::source_model::BuiltCssCascade {
                version: HTML_USER_AGENT_VERSION,
                support_baseline: None,
                layers: Vec::new(),
                rules: Vec::new(),
                registered_properties: Vec::new(),
                keyframes: Vec::new(),
                candidate_sets: Vec::new(),
                match_limits: vec!["embedded HTML user-agent stylesheet parse failure".into()],
            },
            ids: Default::default(),
        };
    };
    let mut table = parse_file(&file);
    for rule in &mut table.model.rules {
        rule.id = format!("ua-{}", rule.id);
        for declaration in &mut rule.declarations {
            declaration.from.syntax = m::StyleSyntax::UserAgent;
        }
    }
    for ids in table.ids.values_mut() {
        for id in ids {
            *id = format!("ua-{id}");
        }
    }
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
                .all(|rule| rule.id.starts_with("ua-r"))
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
            r#"select:not([multiple]):not([size])"#,
            r#"select[size="1"]:not([multiple])"#,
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

    #[test]
    fn align_presentational_hint_maps_to_text_align() {
        let table = html_user_agent_cascade();
        let text_align = |selector_start: &str| -> Vec<String> {
            table
                .model
                .rules
                .iter()
                .filter(|rule| rule.selector.starts_with(selector_start))
                .flat_map(|rule| rule.declarations.iter())
                .flat_map(|declaration| declaration.longhands.iter())
                .filter(|longhand| {
                    Some(longhand.css_property.as_str())
                        == crate::cascade::css_property(m::StyleProperty::TextAlign)
                })
                .map(|longhand| match &longhand.value {
                    m::StyleValue::Keyword { value } => value.clone(),
                    other => format!("{other:?}"),
                })
                .collect()
        };
        for (selector, expected) in [
            (r#"[align="center" i]:not(div)"#, "center"),
            (r#"[align="middle" i]:not(div)"#, "center"),
            (r#"[align="end" i]:not(div)"#, "end"),
            (r#"div[align="middle" i]"#, "-webkit-center"),
            (r#"td[align="left" i]"#, "-webkit-left"),
            (r#"th[align="justify" i]"#, "justify"),
        ] {
            assert_eq!(
                text_align(selector),
                vec![expected.to_owned()],
                "{selector}"
            );
        }
        assert!(
            table
                .model
                .rules
                .iter()
                .filter(|rule| rule.selector.starts_with("[align="))
                .all(|rule| ["button", "input", "img", "table", "hr", "caption"]
                    .iter()
                    .all(|tag| rule.selector.contains(&format!(":not({tag})")))),
            "form controls, replaced elements, table, hr and caption ignore align"
        );
    }

    #[test]
    fn list_box_select_scrolls_and_does_not_clip() {
        let table = html_user_agent_cascade();
        for selector in [
            "select[multiple]",
            r#"select[size]:not([size="0"]):not([size="1"])"#,
        ] {
            let rules: Vec<_> = table
                .model
                .rules
                .iter()
                .filter(|rule| rule.selector == selector)
                .collect();
            assert!(!rules.is_empty(), "missing user-agent rule {selector}");
            for (css_property, expected) in [
                ("overflow-x", "hidden"),
                ("overflow-y", "scroll"),
                ("vertical-align", "text-bottom"),
                ("white-space", "nowrap"),
            ] {
                assert!(
                    rules.iter().any(|rule| {
                        rule.declarations.iter().any(|declaration| {
                            !declaration.important
                                && declaration.longhands.iter().any(|longhand| {
                                    longhand.css_property == css_property
                                        && matches!(
                                            &longhand.value,
                                            m::StyleValue::Keyword { value } if value == expected
                                        )
                                })
                        })
                    }),
                    "{selector} {css_property} must be {expected}"
                );
            }
        }
    }
}
