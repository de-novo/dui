//! The longhands a shorthand sets and the ones it resets.

use super::targets::shorthand_targets;
use crate::cascade::typed_value::longhand;
use crate::cascade::typed_value::typed_value;
use crate::cascade::unresolved::raw_unresolved;
use dui_core::source_model as m;

const FAILURE: &str = "Cannot decompose CSS shorthand locally";

/// One shorthand value while it is expanded.
pub(super) struct Expansion<'v> {
    pub(super) value: &'v str,
    pub(super) longhands: Vec<m::BuiltCssLonghand>,
    pub(super) resets: Vec<m::BuiltCssLonghand>,
}

impl<'v> Expansion<'v> {
    pub(super) fn new(value: &'v str) -> Self {
        Self {
            value,
            longhands: Vec::new(),
            resets: Vec::new(),
        }
    }

    pub(super) fn set(&mut self, property: &str, token: &str) {
        self.longhands.push(longhand(property, token));
    }

    pub(super) fn set_value(&mut self, property: &str, value: m::StyleValue) {
        self.longhands.push(m::BuiltCssLonghand {
            css_property: property.into(),
            value,
        });
    }

    pub(super) fn set_unresolved(&mut self, property: &str, reason: &str) {
        self.set_value(property, raw_unresolved(self.value, reason));
    }

    pub(super) fn set_all<T: AsRef<str>>(
        &mut self,
        parts: impl IntoIterator<Item = (&'static str, T)>,
    ) {
        for (property, token) in parts {
            self.set(property, token.as_ref());
        }
    }

    pub(super) fn reset(&mut self, property: &str, initial: &str) {
        self.reset_value(property, typed_value(property, initial));
    }

    pub(super) fn reset_value(&mut self, property: &str, value: m::StyleValue) {
        self.resets.push(m::BuiltCssLonghand {
            css_property: property.into(),
            value,
        });
    }

    /// Sets the longhand when the shorthand names it and resets it otherwise.
    pub(super) fn set_or_reset(&mut self, property: &str, found: Option<&str>, initial: &str) {
        match found {
            Some(token) => self.set(property, token),
            None => self.reset(property, initial),
        }
    }

    /// Keeps the whole value as evidence on every longhand that it cannot be split into.
    pub(super) fn fail<T: AsRef<str>>(&mut self, properties: impl IntoIterator<Item = T>) {
        for property in properties {
            self.set_unresolved(property.as_ref(), FAILURE);
        }
    }

    /// [`Self::fail`] on every longhand of the shorthand.
    pub(super) fn fail_shorthand(&mut self, name: &str) {
        self.fail(shorthand_targets(name).unwrap_or_default());
    }

    pub(super) fn finish(
        mut self,
        name: &str,
        important: bool,
        from: m::StyleSource,
    ) -> m::BuiltCssDeclaration {
        if self.longhands.is_empty() {
            self.fail([name]);
        }
        m::BuiltCssDeclaration {
            css_property: name.into(),
            important,
            longhands: self.longhands,
            omitted_longhand_resets: self.resets,
            from,
        }
    }
}
