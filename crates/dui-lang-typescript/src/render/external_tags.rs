//! Says which package export a tag that names no project component stands for.

use super::{Context, external_exports::external_wrapper};
use crate::{
    route_outlets::{self, RouteOutletRule},
    symbols::symbol,
    syntax::field,
};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

/// A package export and how it was found.
pub(super) struct PackageExport {
    pub(super) module: String,
    pub(super) symbol: String,
    origin: m::Origin,
}

pub(super) struct ExternalTag {
    pub(super) export: Option<PackageExport>,
    /// The element a chain of wrappers in this project ends at, as module and export.
    alias: Option<(String, String)>,
    outlet: Option<&'static RouteOutletRule>,
}

impl ExternalTag {
    /// The export, where it is the place a router puts the child route.
    fn route_outlet(&self) -> Option<(&'static RouteOutletRule, &PackageExport)> {
        self.outlet.zip(self.export.as_ref())
    }

    pub(super) fn is_route_outlet(&self) -> bool {
        self.outlet.is_some()
    }
}

impl Context<'_> {
    pub(super) fn external_tag(
        &self,
        open: Ast<'_>,
        name: &str,
        component: Option<&str>,
    ) -> ExternalTag {
        if component.is_some() || self.named_read(name).is_some() {
            return ExternalTag {
                export: None,
                alias: None,
                outlet: None,
            };
        }
        let binding = self.file.bindings.get(name);
        let alias = if name.starts_with(char::is_uppercase)
            && binding.is_none_or(|(module, _)| self.files.contains_key(module))
        {
            external_wrapper(self.files, self.file, name, 0).filter(|(_, export)| export != "*")
        } else {
            None
        };
        let syntax_export = |(module, symbol): &(String, String)| PackageExport {
            module: module.clone(),
            symbol: symbol.clone(),
            origin: m::Origin::Syntax,
        };
        let export = field(open, "name")
            .and_then(|node| {
                self.file
                    .compiler_jsx_symbols
                    .get(&(node.start_byte() as u32))
            })
            .map(|resolved| PackageExport {
                module: resolved.module.clone(),
                symbol: resolved.symbol.clone(),
                origin: m::Origin::Compiler,
            })
            .or_else(|| {
                binding
                    .filter(|(module, _)| {
                        !module.starts_with('.')
                            && !module.starts_with('/')
                            && !module.starts_with("@/")
                            && !self.files.contains_key(module)
                    })
                    .or(alias.as_ref())
                    .map(syntax_export)
            });
        let outlet = export
            .as_ref()
            .and_then(|export| route_outlets::match_default(&export.module, &export.symbol));
        ExternalTag {
            export,
            alias,
            outlet,
        }
    }

    /// The element a tag starts as, before its attributes and children are read.
    pub(super) fn tagged_element(
        &self,
        name: &str,
        external: &ExternalTag,
        id: String,
        location: m::Location,
    ) -> m::Element {
        let outlet = external.route_outlet();
        let tag = match (&outlet, &external.alias) {
            (None, Some((_, export))) => export.clone(),
            _ => name.into(),
        };
        let module = outlet
            .map(|(_, export)| &export.module)
            .or(external.alias.as_ref().map(|(module, _)| module))
            .or_else(|| {
                self.file
                    .bindings
                    .get(name)
                    .map(|(module, _)| module)
                    .filter(|module| !module.starts_with('.') && !self.files.contains_key(*module))
            })
            .cloned();
        m::Element {
            prop_sources: vec![],
            id,
            tag,
            role: outlet.map(|_| m::ElementRole::RouteOutlet),
            role_provenance: outlet.map(|(rule, export)| {
                Box::new(m::ElementRoleProvenance {
                    origin: export.origin,
                    rule: Some(rule.id.clone()),
                    module: Some(export.module.clone()),
                    symbol: Some(export.symbol.clone()),
                })
            }),
            module,
            package: None,
            props: Default::default(),
            class_evidence: None,
            style: vec![],
            unresolved_style: vec![],
            unmodeled_style: vec![],
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            control: None,
            symbol: None,
            particles: None,
            embedded_document: None,
            children: vec![],
            shadow_root: None,
            location,
        }
    }

    /// A component whose built JavaScript in `node_modules` the pure compiler can call.
    pub(super) fn package_component(&self, open: Ast<'_>, name: &str) -> Option<m::Expr> {
        if !name.starts_with(char::is_uppercase) || name.contains('.') {
            return None;
        }
        let tag = field(open, "name").filter(|node| node.kind() == "identifier")?;
        let (target, _) = symbol(self.files, self.file, name)?;
        (target.path.contains("node_modules/")
            && matches!(target.path.rsplit('.').next(), Some("mjs" | "js")))
        .then(|| self.pure_expression_lazy(tag))
        .flatten()
    }
}
