//! Lowers bounded pure project expressions to model values; it never runs code.
//!
//! `Compiler` holds the work budget and is entered through `compile_*`. `expressions` dispatches on
//! syntax and recurses through `collections`, `calls` and `functions`; a function body becomes one
//! nested expression in `statements`, a `Program` in `programs`, or the computation behind a cache
//! in `memo_cache`. `host_scope`, `project_symbols`, `environment` and `react_api` say what a name
//! means. `lexical`, `binding_patterns`, `syntax_facts`, `regex_subset`, `model_values` and
//! `opacity` depend on none of them.

mod binding_patterns;
mod calls;
mod collections;
mod environment;
mod expressions;
mod functions;
mod host_scope;
mod lexical;
mod memo_cache;
mod model_values;
mod opacity;
mod programs;
mod project_symbols;
mod react_api;
mod regex_subset;
mod statements;
mod syntax_facts;

pub(crate) use host_scope::HostScope;
pub(crate) use opacity::{has_opaque, opaque_only_in_lazy_arms};
pub(crate) use react_api::react_hook_call;

use crate::{
    symbols::Files,
    syntax::{File, children, field, unwrap_expr},
};
use dui_core::source_model as m;
use functions::is_function;
use lexical::Scope;
use opacity::is_opaque;
use project_symbols::project_function;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

const MAX_WORK: usize = 8192;
const MAX_DEPTH: usize = 128;
const MAX_STATEMENTS: usize = 64;
const MAX_RECURSION_UNROLL: usize = 3;

pub(crate) struct Compiler<'a> {
    files: &'a Files,
    host: Option<HostScope>,
    work: usize,
    active: BTreeMap<(String, String), usize>,
    export_cache: BTreeMap<(String, String), Option<m::Expr>>,
    first_visit_hooks: bool,
    element_rects: bool,
    static_html: Option<String>,
    diagnostics: Vec<m::Diagnostic>,
}

impl<'a> Compiler<'a> {
    pub(super) fn new(files: &'a Files, host: Option<HostScope>) -> Self {
        Self {
            files,
            host,
            work: MAX_WORK,
            active: BTreeMap::new(),
            export_cache: BTreeMap::new(),
            first_visit_hooks: false,
            element_rects: false,
            static_html: None,
            diagnostics: Vec::new(),
        }
    }

    pub(super) fn take_diagnostics(&mut self) -> Vec<m::Diagnostic> {
        std::mem::take(&mut self.diagnostics)
    }

    fn record_unrepresentable(&mut self, file: &File, node: Ast<'_>, message: String) {
        let diagnostic = m::Diagnostic {
            code: "unrepresentable-mutation".into(),
            message,
            location: Some(file.loc(node)),
        };
        if !self.diagnostics.contains(&diagnostic) {
            self.diagnostics.push(diagnostic);
        }
    }

    /// Enable reads of static document meta elements already present in the project HTML.
    /// This is used only by post-extraction static-data linking; ordinary render extraction
    /// keeps browser document reads opaque.
    pub(crate) fn with_static_html(mut self, html: &str) -> Self {
        self.static_html = Some(html.to_owned());
        self
    }

    /// Enable the canvas-camera measurement lowering: `getBoundingClientRect()` calls
    /// compile to an explicit `elementRect` leaf instead of failing the pure compilation.
    /// Only the versioned registry camera rule enables this, and it rewrites the leaves
    /// against the documented runtime host measurement before the expression is recorded.
    pub(super) fn with_element_rects(mut self) -> Self {
        self.element_rects = true;
        self
    }

    /// Compile a project hook for the first client render. React state reads use their
    /// source-written initial value and effects are skipped, with the same work and depth
    /// bounds as pure project code. This mode is selected only by hook extraction, never for
    /// arbitrary pure expressions.
    pub(super) fn new_first_visit_hook(files: &'a Files, host: Option<HostScope>) -> Self {
        Self {
            first_visit_hooks: true,
            ..Self::new(files, host)
        }
    }

    fn spend(&mut self) -> bool {
        if self.work == 0 {
            return false;
        }
        self.work -= 1;
        true
    }

    /// Compile a call written in the component render scope. Module functions entered
    /// from this point are compiled in their own files and lexical scopes.
    pub(super) fn compile_render_call(&mut self, file: &File, node: Ast<'_>) -> Option<m::Expr> {
        self.call_expression(Scope::render(file), node)
    }

    /// Compile one expression written in the component render scope.
    pub(super) fn compile_expression(&mut self, file: &File, node: Ast<'_>) -> Option<m::Expr> {
        let expr = self.expression(Scope::render(file), node);
        (!is_opaque(&expr)).then_some(expr)
    }

    /// Compile a zero-argument React state initializer written in the component render
    /// scope. Unlike a reusable project function, this body is the initializer itself:
    /// unresolved host reads may stay as explicit opaque leaves for the input layer.
    pub(super) fn compile_state_initializer(
        &mut self,
        file: &File,
        node: Ast<'_>,
    ) -> Option<m::Expr> {
        let takes_nothing =
            field(node, "parameters").is_some_and(|parameters| children(parameters).is_empty());
        if !is_function(node) || !takes_nothing {
            return None;
        }
        let body = self.function_body(Scope::render(file), field(node, "body")?)?;
        (!is_opaque(&body)).then(|| m::Expr::Function {
            parameters: vec![],
            body: Box::new(body),
        })
    }

    pub(super) fn compile_state_initializer_reference(
        &mut self,
        file: &File,
        node: Ast<'_>,
    ) -> Option<m::Expr> {
        let node = unwrap_expr(node);
        if is_function(node) {
            return self.compile_state_initializer(file, node);
        }
        if node.kind() != "identifier" {
            return None;
        }
        let (target, function) = project_function(self.files, file, file.text(node))?;
        self.compile_state_initializer(target, function)
    }

    /// Compile a bounded non-call expression written in the component render scope.
    /// Partially opaque results are rejected here so the ordinary opaque extractor keeps
    /// the original source text and direct runtime reads instead of losing them inside a
    /// partially modeled tree.
    pub(super) fn compile_render_expression(
        &mut self,
        file: &File,
        node: Ast<'_>,
    ) -> Option<m::Expr> {
        let expr = self.expression(Scope::render(file), node);
        (!has_opaque(&expr)).then_some(expr)
    }

    /// Compile a render expression whose opaque leaves are confined to lazy boundaries.
    /// This keeps conditional/local constant structure available to expansion without turning
    /// an untaken runtime-dependent branch into a value; if that branch is taken it is still
    /// the same explicit unknown as the ordinary opaque extractor would produce.
    pub(super) fn compile_render_expression_lazy(
        &mut self,
        file: &File,
        node: Ast<'_>,
    ) -> Option<m::Expr> {
        let expr = self.expression(Scope::render(file), node);
        opaque_only_in_lazy_arms(&expr).then_some(expr)
    }
}
