//! The style of a text, shared by its characters, segments and tokens. It holds strings and
//! lists, and a copy for each character took more time than breaking the lines.

use crate::measure::TextStyle;
use std::{
    ops::Deref,
    sync::{Arc, OnceLock},
};

#[derive(Clone, Debug)]
pub(in crate::engine) struct SharedStyle(Arc<Styles>);

#[derive(Debug)]
struct Styles {
    own: TextStyle,
    natural: OnceLock<TextStyle>,
    preserved: OnceLock<TextStyle>,
}

impl SharedStyle {
    /// The style with the line height of its font.
    pub(in crate::engine) fn natural(&self) -> &TextStyle {
        if self.line_height.is_none() {
            return self;
        }
        self.0.natural.get_or_init(|| TextStyle {
            line_height: None,
            ..self.0.own.clone()
        })
    }

    /// The style with `white-space: pre`, in which a space at an end has a width.
    pub(in crate::engine) fn preserved(&self) -> &TextStyle {
        if self.white_space == "pre" {
            return self;
        }
        self.0.preserved.get_or_init(|| TextStyle {
            white_space: "pre".to_owned(),
            ..self.0.own.clone()
        })
    }

    /// Changes this style; whoever shares it keeps the old one.
    pub(in crate::engine) fn change(&mut self, change: impl FnOnce(&mut TextStyle)) {
        let mut style = self.0.own.clone();
        change(&mut style);
        *self = style.into();
    }
}

impl From<TextStyle> for SharedStyle {
    fn from(own: TextStyle) -> Self {
        Self(Arc::new(Styles {
            own,
            natural: OnceLock::new(),
            preserved: OnceLock::new(),
        }))
    }
}

impl Deref for SharedStyle {
    type Target = TextStyle;

    fn deref(&self) -> &TextStyle {
        &self.0.own
    }
}

impl PartialEq for SharedStyle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || **self == **other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_derived_styles_differ_in_one_value_and_a_change_reaches_no_other_holder() {
        let style: SharedStyle = TextStyle {
            line_height: Some(20.0),
            white_space: "normal".to_owned(),
            ..TextStyle::default()
        }
        .into();
        assert_eq!(style.natural().line_height, None);
        assert_eq!(style.natural().white_space, "normal");
        assert_eq!(style.preserved().white_space, "pre");
        assert_eq!(style.preserved().line_height, Some(20.0));
        let mut changed = style.clone();
        assert_eq!(changed, style);
        changed.change(|style| style.line_height = Some(10.0));
        assert_eq!(style.line_height, Some(20.0));
        assert_eq!(changed.preserved().line_height, Some(10.0));
    }
}
