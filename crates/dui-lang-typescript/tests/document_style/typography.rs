//! The size, the line height and the family of the document font.

use super::{TOKENS, project};
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};
use dui_lang_typescript::extract;
use std::path::Path;

pub(super) fn extract_document(root: &Path) -> m::DocumentStyle {
    let model = extract(root, Path::new("src/App.tsx")).expect("extract");
    model.document_style.expect("document style")
}

pub(super) fn declarations(
    style: &m::DocumentElementStyle,
    property: P,
) -> Vec<&m::StyleDeclaration> {
    style
        .style
        .iter()
        .filter(|declaration| declaration.property == property)
        .collect()
}

#[test]
fn escaped_utility_selectors_do_not_make_the_document_font_size_uncertain() {
    let dir = tempfile::tempdir().expect("temp");
    project(
        dir.path(),
        concat!(
            ":root { --text-body: 13px; --foreground: #111111; }\n",
            "html, body { font-size: var(--text-body); color: var(--foreground); }\n",
            ".text-\\[17px\\] { font-size: 17px; }\n",
            ".leading-\\[18px\\] { line-height: 18px; }\n",
        ),
        TOKENS,
    );
    let document = extract_document(dir.path());
    for part in [&document.root, &document.body] {
        let part = part.as_ref().expect("root or body");
        let font_sizes = declarations(part, P::FontSize);
        assert_eq!(font_sizes.len(), 1, "{font_sizes:#?}");
        assert_eq!(
            font_sizes[0].value,
            V::Length {
                value: 13.0,
                unit: m::LengthUnit::Px,
            }
        );
    }
}

#[test]
fn viewport_conditional_document_font_sizes_keep_their_when_conditions() {
    let dir = tempfile::tempdir().expect("temp");
    project(
        dir.path(),
        concat!(
            "html { font-size: 14px; }\n",
            "@media (min-width: 768px) { html { font-size: 15px; } }\n",
            "@media (min-width: 1024px) { html { font-size: 16px; } }\n",
        ),
        TOKENS,
    );
    let document = extract_document(dir.path());
    let root = document.root.as_ref().expect("root");
    let font_sizes = declarations(root, P::FontSize);
    assert_eq!(font_sizes.len(), 3, "{font_sizes:#?}");
    assert!(font_sizes.iter().any(|declaration| {
        declaration.when.is_none()
            && declaration.value
                == V::Length {
                    value: 14.0,
                    unit: m::LengthUnit::Px,
                }
    }));
    for (width, size) in [(768.0, 15.0), (1024.0, 16.0)] {
        assert!(font_sizes.iter().any(|declaration| {
            declaration
                .when
                .as_ref()
                .and_then(|when| when.min_width.as_ref())
                .is_some_and(|min| min.value == width && min.unit == m::LengthUnit::Px)
                && declaration.value
                    == V::Length {
                        value: size,
                        unit: m::LengthUnit::Px,
                    }
        }));
    }
}

#[test]
fn font_shorthand_proves_body_size_line_height_and_family() {
    let dir = tempfile::tempdir().expect("temp");
    project(
        dir.path(),
        "body { font: .875rem/1.45 system-ui, sans-serif; }\n",
        TOKENS,
    );
    let document = extract_document(dir.path());
    let body = document.body.as_ref().expect("body");
    assert!(declarations(body, P::FontSize).iter().any(|declaration| {
        declaration.value
            == V::Length {
                value: 0.875,
                unit: m::LengthUnit::Rem,
            }
    }));
    assert!(
        declarations(body, P::LineHeight)
            .iter()
            .any(|declaration| { declaration.value == V::Number { value: 1.45 } })
    );
    assert!(declarations(body, P::FontFamily).iter().any(|declaration| {
        declaration.value
            == V::Keyword {
                value: "system-ui, sans-serif".into(),
            }
    }));
}

#[test]
fn nested_tailwind_var_fallback_proves_document_line_height() {
    let dir = tempfile::tempdir().expect("temp");
    project(
        dir.path(),
        concat!(
            "@layer properties { *, :before, :after, ::backdrop { --tw-leading: initial; } }\n",
            ":root { --text-body--line-height: 18px; }\n",
            "html, body { line-height: var(--tw-leading, var(--text-body--line-height)); }\n",
        ),
        TOKENS,
    );
    let document = extract_document(dir.path());
    for part in [&document.root, &document.body] {
        let part = part.as_ref().expect("root or body");
        assert!(declarations(part, P::LineHeight).iter().any(|declaration| {
            declaration.value
                == V::Length {
                    value: 18.0,
                    unit: m::LengthUnit::Px,
                }
        }));
    }
}
