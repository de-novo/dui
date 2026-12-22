//! Helpers shared by the stylesheet tests.

use dui_core::source_model as m;

pub(super) fn keyword(value: &str) -> m::StyleValue {
    m::StyleValue::Keyword {
        value: value.into(),
    }
}

pub(super) fn source(text: &str) -> m::StyleSource {
    m::StyleSource {
        syntax: m::StyleSyntax::Stylesheet,
        text: text.into(),
        location: m::Location {
            file: "bundle.css".into(),
            line: 1,
            column: 1,
            start: 0,
            end: text.len() as u32,
        },
    }
}
