//! The inherited values of one element while its declarations settle them.

use super::font_state::{
    FontInheritanceEnv, FontSizeState, InheritedContext, InheritedFontContext,
};
use super::initial::initial_inherited_value;
use super::user_agent::user_agent_inherited_uncertainty;
use super::value::compute_declared;
use crate::cascade::element_ctx::CascadePass;
use crate::cascade::font_size;
use crate::cascade::property_names::inherited_property_css;
use crate::options::Viewport;
use dui_core::source_model as sm;
use sm::StyleProperty::FontSize;

pub(super) struct ElementValues {
    pub(super) context: InheritedContext,
    pub(super) root_font_size: Option<FontSizeState>,
    pub(super) own_font_size: Option<FontSizeState>,
    /// What `em` in the element's own `font-size` counts from.
    pub(super) parent_font_size: Option<FontSizeState>,
    is_html: bool,
    fonts: InheritedFontContext,
    viewport: Option<Viewport>,
    /// What viewport units count from, where that is proven.
    lengths: Option<Viewport>,
}

impl ElementValues {
    /// `tag` is lower-case. `context` and `fonts` are those of the parent.
    pub(super) fn new(
        tag: &str,
        is_html: bool,
        context: InheritedContext,
        fonts: InheritedFontContext,
        pass: CascadePass<'_>,
    ) -> Self {
        let mut values = Self {
            context,
            root_font_size: fonts.root_font_size,
            own_font_size: fonts.parent_font_size,
            parent_font_size: fonts.parent_font_size,
            is_html,
            fonts,
            viewport: pass.viewport,
            lengths: pass.tree.length_viewport(pass.viewport),
        };
        if is_html {
            values.own_font_size = fonts.root_font_size;
            values.parent_font_size = font_size::initial(values.font_env(false));
        } else if user_agent_inherited_uncertainty(tag, FontSize) {
            values.own_font_size = None;
        }
        values
    }

    /// The fonts a child of this element inherits from.
    pub(super) fn child_fonts(&self) -> InheritedFontContext {
        InheritedFontContext {
            root_font_size: self.root_font_size,
            parent_font_size: self.own_font_size,
            ..self.fonts
        }
    }

    fn font_env(&self, monospace: bool) -> FontInheritanceEnv {
        FontInheritanceEnv {
            root_font_size: self.root_font_size,
            base_initial_font_size: self.fonts.base_initial_font_size,
            viewport: self.lengths,
            minimums: self.fonts.font_minimums,
            monospace,
        }
    }

    pub(super) fn env(&self, property: sm::StyleProperty) -> FontInheritanceEnv {
        let mut env =
            self.font_env(property == FontSize && font_size::only_monospace(&self.context));
        if self.is_html && property == FontSize {
            // rem in the document element's own font-size uses the
            // initial size, even if other properties have a known basis.
            env.root_font_size = self.parent_font_size;
        }
        env
    }

    /// The font size of the document element is also the one `rem` counts from.
    pub(super) fn set_font_size(&mut self, size: Option<FontSizeState>) {
        self.own_font_size = size;
        if self.is_html && !self.fonts.root_is_proven {
            self.root_font_size = size;
        }
    }

    pub(super) fn forget(&mut self, property: sm::StyleProperty) {
        self.context.remove(&property);
        if property == FontSize {
            self.set_font_size(None);
        }
    }

    pub(super) fn computed(
        &self,
        property: sm::StyleProperty,
        value: &sm::StyleValue,
        from: &sm::StyleSource,
        env: FontInheritanceEnv,
    ) -> (sm::StyleValue, Option<FontSizeState>) {
        let reference = if property == FontSize {
            self.parent_font_size
        } else {
            self.own_font_size
        };
        compute_declared(property, value, from, reference, env)
    }

    /// Reset a property to its initial value. `None` when that value is unknown.
    pub(super) fn set_initial(
        &mut self,
        property: sm::StyleProperty,
        from: &sm::StyleSource,
        env: FontInheritanceEnv,
    ) -> Option<sm::StyleValue> {
        let mut initial = inherited_property_css(property)
            .and_then(|css_property| initial_inherited_value(css_property, self.viewport));
        if property == FontSize {
            let size = font_size::initial(env);
            if let Some(size) = size {
                initial = initial.map(|_| font_size::pixels(size));
            }
            self.set_font_size(size);
        }
        match &initial {
            Some(value) => {
                self.context.insert(property, (value.clone(), from.clone()));
            }
            None => {
                self.context.remove(&property);
            }
        }
        initial
    }
}
