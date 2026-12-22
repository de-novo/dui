//! Reads which row of a JSON collection a query parameter selects.

use super::{
    super::{
        symbols::{Files, literal},
        syntax::{File, children, unwrap_expr},
    },
    json_fetch::{awaited_value, fetched_argument, json_receiver, json_wrapper},
    manifests::{Manifest, load_spec, load_url},
    syntax_queries::{
        call_node, callee_name, first_arg, locally_shadowed, sole_argument, unwrap_await,
    },
    url_folding::fold_string,
};
use crate::syntax::{field, first};
use dui_core::source_model as m;
use std::{collections::BTreeMap, path::Path};
use tree_sitter::Node as Ast;

/// The row a selection shows without a query.
pub(super) enum DefaultRow {
    IndexZero,
    Key(String),
}

pub(super) struct Selection {
    pub(super) query: String,
    pub(super) key_field: String,
    pub(super) default: DefaultRow,
    pub(super) collection: String,
}

pub(super) struct Binding<'a> {
    pub(super) value: Ast<'a>,
    pub(super) file: &'a File,
}

pub(super) fn binding_loc(
    file: &File,
    name: &str,
    bindings: &BTreeMap<String, Binding<'_>>,
) -> m::Location {
    bindings
        .get(name)
        .map(|binding| binding.file.loc(binding.value))
        .unwrap_or_else(|| file.loc(file.tree.root_node()))
}

pub(super) fn program_bindings<'a>(file: &'a File) -> BTreeMap<String, Binding<'a>> {
    let mut out = BTreeMap::new();
    walk_program(file.tree.root_node(), &mut |node| match node.kind() {
        "import_statement" => {
            if let Some((name, source)) = json_import(file, node) {
                out.insert(
                    name,
                    Binding {
                        value: source,
                        file,
                    },
                );
            }
        }
        "variable_declarator" => {
            if let Some(name) = file.name(node, "name")
                && let Some(value) = field(node, "value")
            {
                out.insert(name.to_owned(), Binding { value, file });
            }
        }
        "assignment_expression" => {
            if let Some(left) = field(node, "left").filter(|left| left.kind() == "identifier")
                && let Some(value) = field(node, "right")
            {
                out.insert(file.text(left).to_owned(), Binding { value, file });
            }
        }
        _ => {}
    });
    out
}

fn json_import<'a>(file: &'a File, statement: Ast<'a>) -> Option<(String, Ast<'a>)> {
    let source = field(statement, "source")?;
    let spec = literal(file, source)?.as_str()?.to_owned();
    if !spec.ends_with(".json") {
        return None;
    }
    let clause = children(statement)
        .into_iter()
        .find(|node| node.kind() == "import_clause")?;
    let name = if clause.kind() == "identifier" {
        file.text(clause)
    } else {
        let nested = children(clause)
            .into_iter()
            .find(|node| node.kind() == "identifier")?;
        file.text(nested)
    };
    Some((name.to_owned(), source))
}

pub(super) fn walk_program<'a>(node: Ast<'a>, visit: &mut impl FnMut(Ast<'a>)) {
    if matches!(
        node.kind(),
        "function_declaration"
            | "function_expression"
            | "arrow_function"
            | "generator_function"
            | "generator_function_declaration"
            | "method_definition"
            | "class_declaration"
    ) {
        return;
    }
    visit(node);
    for child in children(node) {
        walk_program(child, visit);
    }
}

pub(super) fn manifest_for(
    project: &Path,
    files: &Files,
    file: &File,
    value: Ast<'_>,
    html: &str,
) -> Option<Manifest> {
    let node = unwrap_expr(value);
    if let Some(import) = node
        .parent()
        .filter(|parent| parent.kind() == "import_statement")
        && field(import, "source") == Some(node)
    {
        let mut tokens = import.walk();
        if import
            .children(&mut tokens)
            .any(|token| token.kind() == "type")
        {
            return None;
        }
        let spec = literal(file, node)?;
        let mut manifest = load_spec(project, &file.path, spec.as_str()?)?;
        manifest.imported = true;
        return Some(manifest);
    }
    let call = awaited_value(node)?;
    if call.kind() != "call_expression" {
        return None;
    }
    let argument = if let Some(receiver) = json_receiver(file, call) {
        fetched_argument(file, receiver)?
    } else {
        let name = callee_name(file, call)?;
        if locally_shadowed(file, call, name) || !json_wrapper(files, file, name) {
            return None;
        }
        sole_argument(call)?
    };
    let url = fold_string(files, file, argument, &BTreeMap::new(), html, 0)?;
    load_url(project, &url)
}

pub(super) fn selection_for(
    file: &File,
    value: Ast<'_>,
    bindings: &BTreeMap<String, Binding<'_>>,
) -> Option<Selection> {
    let node = unwrap_await(value);
    if node.kind() != "ternary_expression" {
        return None;
    }
    // The local holding the query (`key`) and the parameter (`"run"`) are different names.
    let (null_name, query) = query_binding(file, field(node, "condition")?, bindings)?;
    let (collection, key_field, compared) = find_arm(file, field(node, "alternative")?)?;
    if compared != Compared::Name(null_name) {
        return None;
    }
    let default = match default_arm(file, field(node, "consequence")?)? {
        DefaultArm::Index { collection: name } if name == collection => DefaultRow::IndexZero,
        DefaultArm::Find {
            collection: name,
            key_field: field_name,
            compared: Compared::Literal(key),
        } if name == collection && field_name == key_field => DefaultRow::Key(key),
        _ => return None,
    };
    Some(Selection {
        query,
        key_field,
        default,
        collection,
    })
}

/// Returns the local compared with null, and the literal `URLSearchParams` key it reads.
fn query_binding(
    file: &File,
    condition: Ast<'_>,
    bindings: &BTreeMap<String, Binding<'_>>,
) -> Option<(String, String)> {
    let condition = unwrap_expr(condition);
    if condition.kind() != "binary_expression" {
        return None;
    }
    let operator = file.name(condition, "operator")?;
    if operator != "===" && operator != "==" {
        return None;
    }
    let left = unwrap_expr(field(condition, "left")?);
    let right = unwrap_expr(field(condition, "right")?);
    let (name, null_side) = if left.kind() == "identifier" {
        (file.text(left), right)
    } else if right.kind() == "identifier" {
        (file.text(right), left)
    } else {
        return None;
    };
    if null_side.kind() != "null" {
        return None;
    }
    let binding = bindings.get(name)?;
    let call = call_node(unwrap_await(binding.value))?;
    let function = field(call, "function")?;
    if function.kind() != "member_expression"
        || binding.file.name(function, "property") != Some("get")
    {
        return None;
    }
    let object = unwrap_expr(field(function, "object")?);
    let constructor = field(object, "constructor")?;
    if object.kind() != "new_expression" || binding.file.text(constructor) != "URLSearchParams" {
        return None;
    }
    let param = literal(binding.file, first_arg(call)?)?
        .as_str()?
        .to_owned();
    Some((name.to_owned(), param))
}

#[derive(PartialEq, Eq)]
enum Compared {
    Name(String),
    Literal(String),
}

enum DefaultArm {
    Index {
        collection: String,
    },
    Find {
        collection: String,
        key_field: String,
        compared: Compared,
    },
}

fn default_arm(file: &File, node: Ast<'_>) -> Option<DefaultArm> {
    let node = unwrap_expr(node);
    if node.kind() == "subscript_expression" {
        let object = unwrap_expr(field(node, "object")?);
        if object.kind() != "identifier" {
            return None;
        }
        let index = literal(file, field(node, "index")?)?;
        if index.as_u64()? != 0 {
            return None;
        }
        return Some(DefaultArm::Index {
            collection: file.text(object).to_owned(),
        });
    }
    let (collection, key_field, compared) = find_arm(file, node)?;
    Some(DefaultArm::Find {
        collection,
        key_field,
        compared,
    })
}

fn find_arm(file: &File, node: Ast<'_>) -> Option<(String, String, Compared)> {
    let node = unwrap_expr(node);
    if node.kind() != "call_expression" {
        return None;
    }
    let function = field(node, "function")?;
    if function.kind() != "member_expression" || file.name(function, "property") != Some("find") {
        return None;
    }
    let object = unwrap_expr(field(function, "object")?);
    if object.kind() != "identifier" {
        return None;
    }
    let collection = file.text(object).to_owned();
    let arrow = first_arg(node).map(unwrap_expr)?;
    if arrow.kind() != "arrow_function" {
        return None;
    }
    let parameter = arrow_parameter(file, arrow)?;
    let body = field(arrow, "body")?;
    let body = if body.kind() == "statement_block" {
        let ret = children(body)
            .into_iter()
            .find(|child| child.kind() == "return_statement")?;
        first(ret)?
    } else {
        body
    };
    let body = unwrap_expr(body);
    if body.kind() != "binary_expression" || file.name(body, "operator") != Some("===") {
        return None;
    }
    let left = unwrap_expr(field(body, "left")?);
    let right = unwrap_expr(field(body, "right")?);
    let (member, other) = if left.kind() == "member_expression" {
        (left, right)
    } else if right.kind() == "member_expression" {
        (right, left)
    } else {
        return None;
    };
    let member_object = unwrap_expr(field(member, "object")?);
    if member_object.kind() != "identifier" || file.text(member_object) != parameter {
        return None;
    }
    let key_field = file.name(member, "property")?.to_owned();
    let compared = if other.kind() == "identifier" {
        Compared::Name(file.text(other).to_owned())
    } else {
        Compared::Literal(literal(file, other)?.as_str()?.to_owned())
    };
    Some((collection, key_field, compared))
}

fn arrow_parameter<'a>(file: &'a File, arrow: Ast<'a>) -> Option<&'a str> {
    if let Some(parameter) = field(arrow, "parameter") {
        return (parameter.kind() == "identifier").then(|| file.text(parameter));
    }
    let params = field(arrow, "parameters")?;
    if params.kind() == "identifier" {
        return Some(file.text(params));
    }
    let parts = children(params);
    let only = parts.first().copied()?;
    if parts.len() != 1 {
        return None;
    }
    match only.kind() {
        "identifier" => Some(file.text(only)),
        "required_parameter" => file.name(only, "pattern"),
        _ => None,
    }
}
