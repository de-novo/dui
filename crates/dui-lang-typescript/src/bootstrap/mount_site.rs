//! Recognizes one call that mounts a tree into a container.

use super::bindings::{BootstrapBindings, require_lib};
use super::specs::BootstrapSpec;
use crate::syntax::{File, children, field, unwrap_expr};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

fn call_bootstrap_method<'a>(
    file: &File,
    call: Ast<'a>,
    bindings: &BootstrapBindings,
    shadowed: &BTreeSet<String>,
) -> Option<(&'static BootstrapSpec, String, Vec<Ast<'a>>)> {
    let call = unwrap_expr(call);
    if call.kind() != "call_expression" {
        return None;
    }
    let callee = field(call, "function").map(unwrap_expr)?;
    let args = field(call, "arguments").map(children)?;
    match callee.kind() {
        "identifier" => {
            let name = file.text(callee);
            if shadowed.contains(name) {
                return None;
            }
            let (lib, method) = bindings.direct_fns.get(name)?;
            let min_args = lib.min_mount_args(method)?;
            (args.len() >= min_args).then(|| (*lib, method.clone(), args))
        }
        "member_expression" => {
            let method = file.name(callee, "property")?;
            let obj = field(callee, "object").map(unwrap_expr)?;
            let lib = if obj.kind() == "identifier" {
                let name = file.text(obj);
                if shadowed.contains(name) {
                    return None;
                }
                bindings.namespaces.get(name).copied()
            } else {
                require_lib(file, obj)
            }?;
            let min_args = lib.min_mount_args(method)?;
            (args.len() >= min_args).then(|| (lib, method.to_owned(), args))
        }
        _ => None,
    }
}

pub(super) fn root_factory_container<'a>(
    file: &File,
    expr: Ast<'a>,
    bindings: &BootstrapBindings,
    shadowed: &BTreeSet<String>,
) -> Option<Option<Ast<'a>>> {
    let (lib, method, args) = call_bootstrap_method(file, expr, bindings, shadowed)?;
    if !lib.is_root_factory(&method) {
        return None;
    }
    Some(args.first().copied())
}

#[derive(Clone, Copy)]
pub(super) struct MountSite<'a> {
    pub(super) element: Ast<'a>,
    pub(super) container: Option<Ast<'a>>,
    pub(super) call: Ast<'a>,
}

pub(super) fn match_mount_call<'a>(
    file: &File,
    expr: Ast<'a>,
    bindings: &BootstrapBindings,
    shadowed: &BTreeSet<String>,
    root_vars: &BTreeMap<String, Option<Ast<'a>>>,
) -> Option<MountSite<'a>> {
    let call = unwrap_expr(expr);
    if call.kind() != "call_expression" {
        return None;
    }
    // 1. Direct mount call (`hydrateRoot(container, el)`, `ReactDOM.render(el, container)`, etc.)
    if let Some((lib, method, args)) = call_bootstrap_method(file, call, bindings, shadowed)
        && let Some(arg_index) = lib.element_arg_index(&method)
        && let Some(&element) = args.get(arg_index)
    {
        let container_index = if arg_index == 0 { 1 } else { 0 };
        return Some(MountSite {
            element,
            container: args.get(container_index).copied(),
            call,
        });
    }
    // 2. Root handle `.render(element)` on either `createRoot(container).render(el)` or `root.render(el)`
    let callee = field(call, "function").map(unwrap_expr)?;
    if callee.kind() != "member_expression" || file.name(callee, "property") != Some("render") {
        return None;
    }
    let args = field(call, "arguments").map(children)?;
    let &element = args.first()?;
    let receiver = field(callee, "object").map(unwrap_expr)?;
    if let Some(container) = root_factory_container(file, receiver, bindings, shadowed) {
        return Some(MountSite {
            element,
            container,
            call,
        });
    }
    if receiver.kind() == "identifier"
        && let Some(&container) = root_vars.get(file.text(receiver))
    {
        return Some(MountSite {
            element,
            container,
            call,
        });
    }
    None
}
