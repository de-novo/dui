//! Colors of the newer color syntax, which blend in another space than the older ones.

use dui_core::source_model as sm;
use dui_css::color_syntax::{in_oklab, is_modern};
use sm::animation::ColorBlend;
use sm::{StyleDeclaration, StyleValue};
use std::collections::BTreeSet;

/// The custom properties that hold such a color, directly or through another one.
#[derive(Clone, Default)]
pub(super) struct ColorSyntax(BTreeSet<String>);

impl ColorSyntax {
    pub fn of(model: &sm::SourceModel, keyframes: &[sm::BuiltCssKeyframes]) -> Self {
        let mut found = Self::default();
        let table = model.built_css_cascade.as_ref();
        let rules = table.into_iter().flat_map(|table| &table.rules);
        let frames = keyframes.iter().flat_map(|k| &k.frames);
        let custom: Vec<(&str, &str)> = rules
            .flat_map(|rule| &rule.declarations)
            .chain(frames.flat_map(|frame| &frame.declarations))
            .filter(|declaration| declaration.css_property.starts_with("--"))
            .filter_map(|declaration| declaration.from.text.split_once(':'))
            .map(|(name, value)| (name.trim(), value))
            .collect();
        loop {
            let before = found.0.len();
            for (name, value) in &custom {
                if found.is_modern(value) {
                    found.0.insert((*name).to_owned());
                }
            }
            if found.0.len() == before {
                return found;
            }
        }
    }

    fn is_modern(&self, text: &str) -> bool {
        let variable = |part: &str| {
            let name = part.split([',', ')']).next().unwrap_or_default();
            self.0.contains(name.trim())
        };
        is_modern(text) || text.split("var(").skip(1).any(variable)
    }

    /// The declared value, with the exact form of a color that has one.
    pub fn value(&self, declaration: &StyleDeclaration) -> StyleValue {
        let value = declaration.value.clone();
        let StyleValue::Color { value: srgb, css } = &value else {
            return value;
        };
        let text = &declaration.from.text;
        if css.is_some() || !self.is_modern(text) {
            return value;
        }
        let written = text
            .split_once(':')
            .map_or(text.as_str(), |(_, value)| value);
        let written = written.trim_end_matches(';').trim();
        StyleValue::Color {
            css: in_oklab(written).or_else(|| in_oklab(srgb)),
            value: srgb.clone(),
        }
    }

    /// The space in which the colors inside another kind of value blend.
    pub fn space(&self, declaration: &StyleDeclaration) -> Option<ColorBlend> {
        self.is_modern(&declaration.from.text)
            .then_some(ColorBlend {
                space: sm::FillInterpolation {
                    space: sm::FillColorSpace::Oklab,
                    hue: None,
                },
                separate_alpha: false,
                gamma: None,
            })
    }
}
