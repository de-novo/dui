//! Owns the styles and signatures every component of one extraction is rendered with.

use crate::constants::constant_env;
use crate::render;
use crate::slots::props_object_name;
use crate::style::{built::Sheet, modules::Modules};
use crate::symbols::Files;
use crate::syntax::File;
use dui_core::source_model as m;
use std::{cell::RefCell, collections::BTreeMap};
use tree_sitter::Node as Ast;

#[derive(Clone, Copy)]
pub(crate) struct RenderScope<'a> {
    pub(crate) files: &'a Files,
    pub(crate) signatures: &'a BTreeMap<String, Vec<m::Slot>>,
    pub(crate) modules: &'a Modules,
    pub(crate) stylesheet_needs_build: bool,
    pub(crate) built: Option<&'a Sheet<'a>>,
    pub(crate) sources: &'a [Sheet<'a>],
}

impl<'a> RenderScope<'a> {
    /// Context for rendering `node` outside any component.
    pub(crate) fn context(
        &self,
        file: &'a File,
        node: Ast<'a>,
        model: &'a mut m::SourceModel,
    ) -> render::Context<'a> {
        render::Context {
            catalog_preview: None,
            message_catalog: None,
            file,
            component: None,
            files: self.files,
            slots: &[],
            props_object: None,
            class_render: false,
            stylesheet_needs_build: self.stylesheet_needs_build,
            built: self.built,
            sources: self.sources,
            modules: self.modules.bindings(file, node),
            signatures: self.signatures,
            items: vec![],
            item_types: BTreeMap::new(),
            table_template: false,
            bindings: vec![],
            constants: BTreeMap::new(),
            jsx_const_uses: Vec::new(),
            model,
            pending_diagnostics: RefCell::new(Vec::new()),
            registry: None,
            use_render_rule: None,
        }
    }

    /// Context for rendering inside the component `function` declares.
    pub(crate) fn component_context(
        &self,
        file: &'a File,
        function: Ast<'a>,
        slots: &'a [m::Slot],
        model: &'a mut m::SourceModel,
    ) -> render::Context<'a> {
        render::Context {
            component: Some(function),
            slots,
            props_object: props_object_name(file, function),
            class_render: function.kind() == "method_definition",
            constants: constant_env(file, function, slots),
            ..self.context(file, function, model)
        }
    }
}
