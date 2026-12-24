//! Owns lowering static methods of JavaScript globals and reads of static document metadata.

use super::Call;
use crate::pure::{
    Compiler,
    lexical::Scope,
    model_values::{builtin, literal, null},
    opacity::has_opaque,
    project_symbols::const_object_literal,
    syntax_facts::{is_identifier, pure_literal, static_member_chain},
};
use crate::render::object_key;
use crate::static_selection::{MetaRead, html_meta};
use crate::syntax::{File, children, field, unwrap_expr};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

const MAX_ENTRIES: usize = 64;

/// The name in a `meta[name="…"]` selector.
fn meta_selector_name(selector: &str) -> Option<String> {
    let inner = selector
        .trim()
        .strip_prefix("meta[name=")?
        .strip_suffix(']')?;
    if inner.len() < 2 {
        return None;
    }
    let quote = inner.as_bytes()[0];
    if !matches!(quote, b'\'' | b'"') || inner.as_bytes()[inner.len() - 1] != quote {
        return None;
    }
    let name = &inner[1..inner.len() - 1];
    (!name.is_empty() && !name.contains(['\'', '"', ']'])).then(|| name.to_owned())
}

fn static_method(object: &str, method: &str, argument_count: usize) -> Option<String> {
    match (object, method, argument_count) {
        ("Number", "isInteger" | "isFinite", 1) => Some(format!("number.{method}")),
        ("Array", "isArray", 1) => Some("array.isArray".into()),
        ("JSON", "stringify", 1) => Some("json.stringify".into()),
        ("Math", "round" | "abs" | "ceil" | "floor" | "sqrt", 1)
        | ("Math", "min" | "max" | "hypot", _) => Some(format!("math.{method}")),
        _ => None,
    }
}

/// Array-index keys sort before string keys in JavaScript, and `__proto__` has its own meaning
/// in an object literal. Such keys do not keep source order.
fn keeps_source_order(key: &str) -> bool {
    let is_index = !key.is_empty()
        && key.bytes().all(|byte| byte.is_ascii_digit())
        && (key == "0" || !key.starts_with('0'));
    key != "__proto__" && !is_index
}

pub(super) enum GlobalCall<'n> {
    /// `document.querySelector('meta[name="…"]')`
    Meta(String),
    /// `Object.entries(argument)`
    ObjectEntries(Ast<'n>),
    /// `Object.prototype.hasOwnProperty.call(object, key)`
    HasOwnProperty([Ast<'n>; 2]),
    Static(String),
}

impl<'a> Compiler<'a> {
    pub(super) fn global_call<'n>(
        &self,
        scope: Scope<'_>,
        receiver: Ast<'n>,
        method: &str,
        call: &Call<'n>,
    ) -> Option<GlobalCall<'n>> {
        let file = scope.file;
        let receiver = unwrap_expr(receiver);
        if let ("querySelector", [selector]) = (method, call.arguments.as_slice())
            && self.static_html.is_some()
            && is_identifier(file, receiver, "document")
            && let Some(selector) = pure_literal(file, *selector)
            && let Some(name) = selector.as_str().and_then(meta_selector_name)
        {
            return Some(GlobalCall::Meta(name));
        }
        if let ("call", [object, key]) = (method, call.arguments.as_slice())
            && static_member_chain(file, receiver)
                .is_some_and(|chain| chain == ["Object", "prototype", "hasOwnProperty"])
            && self.is_global(scope, "Object")
        {
            return Some(GlobalCall::HasOwnProperty([*object, *key]));
        }
        let object = file.text(receiver);
        if receiver.kind() != "identifier" || !self.is_global(scope, object) {
            return None;
        }
        match (object, method, call.arguments.as_slice()) {
            ("Object", "entries", [argument]) => Some(GlobalCall::ObjectEntries(*argument)),
            (_, _, arguments) => {
                static_method(object, method, arguments.len()).map(GlobalCall::Static)
            }
        }
    }

    pub(super) fn lower_global_call(
        &mut self,
        scope: Scope<'_>,
        global: GlobalCall<'_>,
        call: &Call<'_>,
    ) -> Option<m::Expr> {
        match global {
            GlobalCall::Meta(name) => {
                match html_meta(self.static_html.as_deref().unwrap_or(""), &name) {
                    MetaRead::Value(content) => Some(m::Expr::Object {
                        properties: BTreeMap::from([("content".into(), literal(content))]),
                    }),
                    MetaRead::Absent => Some(null()),
                    MetaRead::Competing => None,
                }
            }
            GlobalCall::ObjectEntries(argument) => self.object_entries(scope, argument),
            // This is the static, own-key predicate from ECMA-262 OrdinaryHasOwnProperty.
            // Pure-runtime objects are closed data graphs, so field membership is exact; open
            // host objects evaluate unknown.
            // https://tc39.es/ecma262/#sec-object.prototype.hasownproperty
            // https://tc39.es/ecma262/#sec-function.prototype.call
            GlobalCall::HasOwnProperty([object, key]) => {
                let arguments = vec![self.operand(scope, object), self.operand(scope, key)];
                Some(builtin("objectHas", arguments))
            }
            GlobalCall::Static(operation) => Some(builtin(&operation, self.arguments(scope, call))),
        }
    }

    /// `[key, value]` pairs of an object literal in source order.
    fn object_entries(&mut self, scope: Scope<'_>, argument: Ast<'_>) -> Option<m::Expr> {
        let argument = unwrap_expr(argument);
        let files = self.files;
        match argument.kind() {
            "object" => self.literal_entries(scope, argument),
            "identifier" => {
                let (file, object) =
                    const_object_literal(files, scope.file, scope.file.text(argument))?;
                let declared = Scope {
                    host_active: scope.host_active,
                    ..Scope::module(file, scope.depth)
                };
                self.literal_entries(declared, object)
            }
            _ => None,
        }
    }

    fn literal_entries(&mut self, scope: Scope<'_>, object: Ast<'_>) -> Option<m::Expr> {
        let mut seen = BTreeSet::new();
        let mut items = Vec::new();
        for pair in children(object) {
            let key = pair_key(scope.file, pair)?;
            if !keeps_source_order(&key) || !seen.insert(key.clone()) || items.len() >= MAX_ENTRIES
            {
                return None;
            }
            let value = self.operand(scope, field(pair, "value")?);
            if has_opaque(&value) {
                return None;
            }
            items.push(m::Expr::Array {
                items: vec![literal(key), value],
            });
        }
        Some(m::Expr::Array { items })
    }
}

fn pair_key(file: &File, pair: Ast<'_>) -> Option<String> {
    let key = field(pair, "key").filter(|_| pair.kind() == "pair")?;
    if key.kind() == "computed_property_name" {
        return None;
    }
    object_key(file, key)
}
