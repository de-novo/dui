//! Owns the slots of locals a call initializes: React state, queries and other hooks.

use super::{
    patterns::{destructured_props, is_name},
    reader::SlotReader,
};
use crate::context_values::context_object_initial;
use crate::declared_types::{type_ref, unknown};
use crate::mutation::MutationSites;
use crate::render::{object_key, static_literal};
use crate::symbols::{Files, literal, returned, symbol};
use crate::syntax::{File, children, field, first};
use crate::{
    compiled_display, external_store, hook_record, hook_scalar, initial_media_query, measurement,
    provider, pure, query_samples,
};
use dui_core::source_model as m;
use serde_json::Value;
use tree_sitter::Node as Ast;

#[derive(Clone, Copy, PartialEq)]
enum HookKind {
    State,
    Query,
    Other,
}

/// `const <pattern> = <callee>(…)` in a component body.
pub(super) struct HookCall<'a> {
    declarator: Ast<'a>,
    pattern: Ast<'a>,
    call: Ast<'a>,
    callee: Ast<'a>,
    kind: HookKind,
}

impl<'a> HookCall<'a> {
    pub(super) fn new(
        files: &Files,
        file: &File,
        declarator: Ast<'a>,
        pattern: Ast<'a>,
        call: Ast<'a>,
    ) -> Option<Self> {
        let callee = field(call, "function")?;
        let kind = if is_use_state(file, callee) {
            HookKind::State
        } else if is_query(files, file, file.text(callee)) {
            HookKind::Query
        } else {
            HookKind::Other
        };
        Some(Self {
            declarator,
            pattern,
            call,
            callee,
            kind,
        })
    }

    fn first_argument(&self) -> Option<Ast<'a>> {
        field(self.call, "arguments").and_then(first)
    }

    fn slot_kind(&self) -> m::SlotKind {
        match self.kind {
            HookKind::State => m::SlotKind::Local,
            HookKind::Query => m::SlotKind::Query,
            HookKind::Other => m::SlotKind::External,
        }
    }

    /// The identifier that names the whole result: the first element of a state pair.
    fn result_name(&self) -> Option<Ast<'a>> {
        match (self.kind, self.pattern.kind()) {
            (HookKind::State, "array_pattern") => {
                self.pattern.child(1).filter(|c| c.kind() == "identifier")
            }
            (HookKind::Query | HookKind::Other, "identifier") => Some(self.pattern),
            _ => None,
        }
    }
}

fn is_use_state(file: &File, callee: Ast<'_>) -> bool {
    file.bindings
        .get(file.text(callee))
        .is_some_and(|(module, name)| module == "react" && name == "useState")
        || (callee.kind() == "member_expression"
            && file.name(callee, "property") == Some("useState")
            && field(callee, "object").is_some_and(|object| {
                file.bindings
                    .get(file.text(object))
                    .is_some_and(|(module, _)| module == "react")
            }))
}

fn is_query(files: &Files, file: &File, callee: &str) -> bool {
    ["useQuery", "useInfiniteQuery", "useSWR"]
        .iter()
        .any(|hook| callee.ends_with(hook))
        || returns_query_result(files, file, callee)
}

// A project hook can expose a query result directly. Preserve its result as one
// injectable query slot without attempting to execute the adapter or its queryFn.
fn returns_query_result(files: &Files, file: &File, callee: &str) -> bool {
    if !callee.starts_with("use") {
        return false;
    }
    let Some((target, name)) = symbol(files, file, callee) else {
        return false;
    };
    let Some(result) = target
        .declarations()
        .into_iter()
        .find(|n| n.kind() == "function_declaration" && target.name(*n, "name") == Some(name))
        .and_then(returned)
    else {
        return false;
    };
    result.kind() == "call_expression"
        && target
            .name(result, "function")
            .and_then(|hook| target.bindings.get(hook))
            .is_some_and(|(module, export)| {
                module == "@tanstack/react-query"
                    && matches!(export.as_str(), "useQuery" | "useInfiniteQuery")
            })
}

/// The names bound to fields whose key is only known at run time, as in `{ [key]: name }`.
fn computed_field_names<'a>(file: &File, pattern: Ast<'a>) -> Vec<Ast<'a>> {
    children(pattern)
        .into_iter()
        .filter(|bind| {
            bind.kind() == "pair_pattern"
                && field(*bind, "key").is_none_or(|key| object_key(file, key).is_none())
        })
        .filter_map(|bind| field(bind, "value"))
        .filter(|name| is_name(*name))
        .collect()
}

impl SlotReader<'_> {
    pub(super) fn add_hook_call(&mut self, hook: &HookCall<'_>, mutated: &MutationSites) {
        if hook.kind != HookKind::State && hook.pattern.kind() == "object_pattern" {
            self.add_result_fields(hook);
        } else if let Some(name) = hook.result_name() {
            self.add_result(hook, self.file.text(name), mutated);
        }
    }

    fn add_result_fields(&mut self, hook: &HookCall<'_>) {
        let (files, file) = (self.files, self.file);
        let props = destructured_props(file, hook.pattern);
        let keys: Vec<_> = props.iter().map(|prop| prop.key.clone()).collect();
        let context_initials = context_object_initial(files, file, hook.call, self.id, &keys);
        let record =
            hook_record::initial(files, file, self.component, hook.call, self.id, &self.slots);
        let result = self.pure(hook.call);
        for prop in props {
            let recorded = match &record {
                Some(m::Expr::Record { fields, .. }) => fields.get(&prop.key).cloned(),
                _ => None,
            };
            let known = context_initials
                .get(&prop.local)
                .cloned()
                .or(recorded)
                .or_else(|| {
                    result.as_ref().map(|result| m::Expr::Index {
                        object: Box::new(result.clone()),
                        key: Box::new(m::Expr::Literal {
                            value: prop.key.into(),
                        }),
                    })
                });
            let slot = m::Slot {
                initial: known.map(|value| match value {
                    m::Expr::Literal { .. } => value,
                    value => self.with_default(value, prop.default),
                }),
                source: Some(file.text(hook.call).into()),
                ..self.bare_slot(&prop.local, hook.slot_kind(), prop.name_node)
            };
            self.slots.push(slot);
        }
        for name in computed_field_names(file, hook.pattern) {
            let slot = m::Slot {
                source: Some(file.text(hook.call).into()),
                ..self.bare_slot(file.text(name), hook.slot_kind(), name)
            };
            self.slots.push(slot);
        }
    }

    fn add_result(&mut self, hook: &HookCall<'_>, name: &str, mutated: &MutationSites) {
        let (files, file) = (self.files, self.file);
        let mut initial = if hook.kind == HookKind::State {
            Some(match hook.first_argument() {
                Some(argument) => self.state_initial(hook, argument),
                None => m::Expr::Undefined,
            })
        } else if self.reports_mutation(name, mutated) {
            None
        } else if is_use_memo(file, hook.callee) {
            self.memo_initial(hook)
        } else {
            self.hook_initial(hook)
        };
        let mut origin = m::Origin::Syntax;
        if hook.kind == HookKind::Query
            && let Some(sample) = query_samples::for_call(files, file, self.component, hook.call)
        {
            self.diagnostics.push(m::Diagnostic {
                code: "static-query-sample".into(),
                message: sample.evidence,
                location: Some(file.loc(hook.call)),
            });
            initial = Some(m::Expr::Literal {
                value: sample.value,
            });
            origin = m::Origin::Inferred;
        }
        let is_state = hook.kind == HookKind::State;
        let slot = m::Slot {
            ty: if is_state {
                self.state_type(hook, initial.as_ref())
            } else {
                self.result_type(hook)
            },
            initial,
            first_visit: if is_state {
                None
            } else {
                external_store::first_visit_expr(files, file, hook.call)
            },
            measurement: measurement::evidence(files, self.reads(), hook.call),
            source: (!is_state).then(|| file.text(hook.call).into()),
            origin,
            ..self.bare_slot(name, hook.slot_kind(), hook.declarator)
        };
        self.slots.push(slot);
    }

    fn state_initial(&mut self, hook: &HookCall<'_>, argument: Ast<'_>) -> m::Expr {
        let (files, file) = (self.files, self.file);
        let is_arrow = argument.kind() == "arrow_function";
        if let Some(value) =
            initial_media_query::lazy_initializer(file, self.component, hook.callee, argument)
        {
            return value;
        }
        if is_arrow
            && has_no_parameters(argument)
            && let Some(value) = field(argument, "body")
                .and_then(|body| provider::initial(files, file, body, &self.slots))
        {
            return value;
        }
        if (is_arrow || argument.kind() == "function_expression")
            && let Some(value) = initial_media_query::initializer_expression(
                self.reads(),
                self.component,
                hook.callee,
                argument,
            )
        {
            return value;
        }
        self.pure_initializer(argument)
            .or_else(|| static_literal(file, argument).map(|value| m::Expr::Literal { value }))
            .or_else(|| self.derived(argument))
            .unwrap_or_else(|| m::Expr::Opaque {
                text: file.text(argument).into(),
                reads: vec![],
            })
    }

    /// A parameterless useMemo callback runs once before the first render completes.
    /// Expression bodies keep the historical direct projection; block bodies are
    /// admitted only when the bounded pure compiler can account for every statement.
    fn memo_initial(&mut self, hook: &HookCall<'_>) -> Option<m::Expr> {
        let callback = hook.first_argument().filter(|callback| {
            callback.kind() == "arrow_function" && has_no_parameters(*callback)
        })?;
        let body = field(callback, "body")?;
        if body.kind() == "statement_block" {
            self.pure_initializer(callback)
        } else {
            self.derived(body).or_else(|| self.pure(body))
        }
    }

    fn hook_initial(&mut self, hook: &HookCall<'_>) -> Option<m::Expr> {
        let (files, file, call) = (self.files, self.file, hook.call);
        hook_record::initial(files, file, self.component, call, self.id, &self.slots)
            .or_else(|| self.first_visit_expression(call))
            .or_else(|| self.reads().empty_object_values_slice(call))
            .or_else(|| self.pure(call))
            .or_else(|| compiled_display::hook(files, file, call))
            .or_else(|| measurement::measurement_call_expr(files, self.reads(), call))
            .or_else(|| hook_scalar::initial(files, file, call, 0))
            .or_else(|| self.derived(call))
            .or_else(|| provider::consumer(files, file, call, &self.slots))
    }

    /// What a `useName(…)` call returns on the first visit.
    fn first_visit_expression(&self, call: Ast<'_>) -> Option<m::Expr> {
        let callee = field(call, "function").filter(|callee| callee.kind() == "identifier")?;
        self.file
            .text(callee)
            .strip_prefix("use")?
            .starts_with(|next: char| next.is_ascii_uppercase())
            .then_some(())?;
        pure::Compiler::new_first_visit_hook(self.files, Some(self.reads().host_scope()))
            .compile_render_call(self.file, call)
    }

    fn state_type(&self, hook: &HookCall<'_>, initial: Option<&m::Expr>) -> m::TypeRef {
        if let Some(declared) = field(hook.call, "type_arguments").and_then(first) {
            return type_ref(self.files, self.file, Some(declared));
        }
        if matches!(
            initial,
            Some(m::Expr::ViewportMatches { .. } | m::Expr::ViewportMedia { .. })
        ) {
            return m::TypeRef::Boolean;
        }
        if matches!(
            initial,
            Some(m::Expr::ViewportWidth | m::Expr::ViewportHeight)
        ) {
            return m::TypeRef::Number;
        }
        match hook
            .first_argument()
            .and_then(|argument| literal(self.file, argument))
        {
            Some(Value::Bool(_)) => m::TypeRef::Boolean,
            Some(Value::String(_)) => m::TypeRef::String,
            Some(Value::Number(_)) => m::TypeRef::Number,
            _ => unknown(),
        }
    }

    /// The type the local declares, else the return type the hook declares.
    fn result_type(&self, hook: &HookCall<'_>) -> m::TypeRef {
        let declared = field(hook.declarator, "type");
        if declared.is_none()
            && let Some((target, name)) = symbol(self.files, self.file, self.file.text(hook.callee))
            && let Some(declaration) = target.declarations().into_iter().find(|n| {
                matches!(n.kind(), "function_signature" | "function_declaration")
                    && target.name(*n, "name") == Some(name)
            })
        {
            return type_ref(self.files, target, field(declaration, "return_type"));
        }
        type_ref(self.files, self.file, declared)
    }
}

fn is_use_memo(file: &File, callee: Ast<'_>) -> bool {
    file.bindings
        .get(file.text(callee))
        .is_some_and(|(module, name)| module == "react" && name == "useMemo")
}

fn has_no_parameters(function: Ast<'_>) -> bool {
    field(function, "parameters").is_some_and(|parameters| children(parameters).is_empty())
}
