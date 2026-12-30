//! Bounded first-visit analysis for a document's own JavaScript.
//!
//! This interpreter is deliberately small and conservative. It models syntax and host
//! objects from the ECMAScript and DOM specifications; unsupported or unbounded behavior
//! produces unknown evidence rather than a guessed DOM value.

mod assignments;
mod calls;
mod constructors;
mod document_scripts;
mod expressions;
mod facts;
mod host_methods;
mod interpreter;
mod live_dom;
mod operators;
mod properties;
mod selectors;
mod statements;
mod syntax;
mod url_values;
mod value;
mod value_methods;

use super::dom::Dom;
use document_scripts::collect_scripts;
pub(crate) use document_scripts::script_type;
use dui_core::source_model as m;
pub(crate) use facts::{AttrFact, ScriptFacts, TextFact};
use interpreter::Interpreter;
use std::path::Path;
use tree_sitter::Parser;

pub(crate) fn analyze_first_visit_scripts(
    site_root: &Path,
    site_prefix: &str,
    dom: &Dom,
    diagnostics: &mut Vec<m::Diagnostic>,
) -> ScriptFacts {
    let collected = collect_scripts(site_root, site_prefix, dom, diagnostics);
    if collected.inputs.is_empty() && collected.unproven.is_none() {
        return ScriptFacts::default();
    }
    let mut parser = Parser::new();
    if parser
        .set_language(&tree_sitter_javascript::LANGUAGE.into())
        .is_err()
    {
        return ScriptFacts::default();
    }
    let mut parsed = Vec::new();
    let mut unparsed = false;
    for input in collected.inputs {
        match parser.parse(&input.source, None) {
            Some(tree) if !tree.root_node().has_error() => parsed.push((input, tree)),
            _ => {
                unparsed = true;
                diagnostics.push(m::Diagnostic {
                    code: "unparsed-script".into(),
                    message: format!(
                        "{}: script did not parse completely; its DOM effects stay unproven",
                        input.project_path
                    ),
                    location: Some(input.location.clone()),
                });
            }
        }
    }
    if parsed.is_empty() && !unparsed && collected.unproven.is_none() {
        return ScriptFacts::default();
    }
    let mut interpreter = Interpreter::new(dom);
    for (input, tree) in &parsed {
        if !input.defer {
            interpreter.run_script(tree, input.source.as_str(), input.cutoff);
        }
    }
    for (input, tree) in &parsed {
        if input.defer {
            interpreter.run_script(tree, input.source.as_str(), input.cutoff);
        }
    }
    if let Some(reason) = collected.unproven {
        interpreter.global_unknown_effect(reason);
    }
    if unparsed {
        interpreter.global_unknown_effect("a document script did not parse completely");
    }
    if parsed.iter().any(|(input, _)| input.async_script) {
        interpreter.global_unknown_effect("async script execution order is unproven");
    }
    // Event callbacks registered for parsing completion run after deferred scripts; ordinary
    // interaction listeners are never called by this first-visit interpreter.
    interpreter.finish_events();
    interpreter.facts()
}
