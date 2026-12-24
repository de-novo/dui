//! Owns the cascade candidate sets that nodes and expressions refer to.

use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};

fn collect_program_cascade_set_ids(statements: &[m::ProgramStatement], ids: &mut BTreeSet<String>) {
    for statement in statements {
        match statement {
            m::ProgramStatement::Declare { value, .. } => {
                if let Some(value) = value {
                    collect_expr_cascade_set_ids(value, ids);
                }
            }
            m::ProgramStatement::Assign { value, .. } => collect_expr_cascade_set_ids(value, ids),
            m::ProgramStatement::Evaluate { expression } => {
                collect_expr_cascade_set_ids(expression, ids)
            }
            m::ProgramStatement::If {
                condition,
                consequent,
                alternate,
            } => {
                collect_expr_cascade_set_ids(condition, ids);
                collect_program_cascade_set_ids(consequent, ids);
                collect_program_cascade_set_ids(alternate, ids);
            }
            m::ProgramStatement::ForOf { source, body, .. } => {
                collect_expr_cascade_set_ids(source, ids);
                collect_program_cascade_set_ids(body, ids);
            }
            m::ProgramStatement::For {
                init,
                condition,
                update,
                body,
            } => {
                collect_program_cascade_set_ids(init, ids);
                if let Some(condition) = condition {
                    collect_expr_cascade_set_ids(condition, ids);
                }
                collect_program_cascade_set_ids(update, ids);
                collect_program_cascade_set_ids(body, ids);
            }
            m::ProgramStatement::Continue | m::ProgramStatement::Break => {}
            m::ProgramStatement::Return { value } => {
                if let Some(value) = value {
                    collect_expr_cascade_set_ids(value, ids);
                }
            }
            m::ProgramStatement::Push { target, values } => {
                collect_expr_cascade_set_ids(target, ids);
                for value in values {
                    collect_expr_cascade_set_ids(value, ids);
                }
            }
            m::ProgramStatement::SetAdd { target, value } => {
                collect_expr_cascade_set_ids(target, ids);
                collect_expr_cascade_set_ids(value, ids);
            }
            m::ProgramStatement::MapSet { target, key, value } => {
                collect_expr_cascade_set_ids(target, ids);
                collect_expr_cascade_set_ids(key, ids);
                collect_expr_cascade_set_ids(value, ids);
            }
        }
    }
}

fn collect_expr_cascade_set_ids(expr: &m::Expr, ids: &mut BTreeSet<String>) {
    match expr {
        m::Expr::Record { base, fields } => {
            if let Some(base) = base {
                collect_expr_cascade_set_ids(base, ids);
            }
            for value in fields.values() {
                collect_expr_cascade_set_ids(value, ids);
            }
        }
        m::Expr::Array { items } => {
            for item in items {
                collect_expr_cascade_set_ids(item, ids);
            }
        }
        m::Expr::Project { source, body, .. } => {
            collect_expr_cascade_set_ids(source, ids);
            collect_expr_cascade_set_ids(body, ids);
        }
        m::Expr::SelectRows { source, equals, .. } => {
            collect_expr_cascade_set_ids(source, ids);
            collect_expr_cascade_set_ids(equals, ids);
        }
        m::Expr::MapPairs { source } | m::Expr::Entries { source } => {
            collect_expr_cascade_set_ids(source, ids);
        }
        m::Expr::Function { body, .. } => collect_expr_cascade_set_ids(body, ids),
        m::Expr::Program { statements } => collect_program_cascade_set_ids(statements, ids),
        m::Expr::Call { callee, arguments } => {
            collect_expr_cascade_set_ids(callee, ids);
            for argument in arguments {
                collect_expr_cascade_set_ids(argument, ids);
            }
        }
        m::Expr::Builtin { arguments, .. } => {
            for argument in arguments {
                collect_expr_cascade_set_ids(argument, ids);
            }
        }
        m::Expr::Template { node } | m::Expr::NodeValue { node } => {
            collect_cascade_set_ids(node, ids);
        }
        m::Expr::Object { properties } => {
            for value in properties.values() {
                collect_expr_cascade_set_ids(value, ids);
            }
        }
        m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
            collect_expr_cascade_set_ids(object, ids);
            collect_expr_cascade_set_ids(key, ids);
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            collect_expr_cascade_set_ids(condition, ids);
            collect_expr_cascade_set_ids(consequent, ids);
            collect_expr_cascade_set_ids(alternate, ids);
        }
        m::Expr::Unary { value, .. } => collect_expr_cascade_set_ids(value, ids),
        m::Expr::Binary { left, right, .. } => {
            collect_expr_cascade_set_ids(left, ids);
            collect_expr_cascade_set_ids(right, ids);
        }
        m::Expr::RegistryClass { registry_class } => {
            for argument in &registry_class.arguments {
                collect_expr_cascade_set_ids(argument, ids);
            }
        }
        m::Expr::Opaque { reads, .. } => {
            for read in reads {
                collect_expr_cascade_set_ids(read, ids);
            }
        }
        m::Expr::Context { .. }
        | m::Expr::Environment { .. }
        | m::Expr::Literal { .. }
        | m::Expr::StaticAsset { .. }
        | m::Expr::ViewportMatches { .. }
        | m::Expr::ViewportMedia { .. }
        | m::Expr::ViewportWidth
        | m::Expr::ViewportHeight
        | m::Expr::Slot { .. }
        | m::Expr::Item { .. }
        | m::Expr::Binding { .. }
        | m::Expr::Undefined => {}
    }
}

fn collect_cascade_set_ids(node: &m::Node, ids: &mut BTreeSet<String>) {
    let mut children: &[m::Node] = &[];
    match node {
        m::Node::Fragment(fragment) => {
            if let Some(provides) = &fragment.provides {
                collect_expr_cascade_set_ids(&provides.value, ids);
            }
            children = &fragment.children;
        }
        m::Node::Element(element) => {
            for declaration in &element.style {
                if let Some(cascade) = &declaration.cascade {
                    ids.insert(cascade.candidate_set_id.clone());
                }
            }
            for expr in element.props.values() {
                collect_expr_cascade_set_ids(expr, ids);
            }
            children = &element.children;
        }
        m::Node::Layer(layer) => {
            for declaration in &layer.style {
                if let Some(cascade) = &declaration.cascade {
                    ids.insert(cascade.candidate_set_id.clone());
                }
            }
            children = &layer.children;
        }
        m::Node::Instance(instance) => {
            for expr in instance.prop_sources.iter().chain(instance.props.values()) {
                collect_expr_cascade_set_ids(expr, ids);
            }
            children = &instance.children;
        }
        m::Node::Branch(branch) => {
            collect_expr_cascade_set_ids(&branch.on, ids);
            for arm in &branch.arms {
                for child in &arm.children {
                    collect_cascade_set_ids(child, ids);
                }
            }
        }
        m::Node::List(list) => {
            collect_expr_cascade_set_ids(&list.source, ids);
            if let Some(key) = &list.key {
                collect_expr_cascade_set_ids(key, ids);
            }
            children = &list.children;
        }
        m::Node::RenderFunction(function) => children = &function.children,
        m::Node::CreateElement(create) => {
            collect_expr_cascade_set_ids(&create.tag, ids);
            for expr in create.props.values() {
                collect_expr_cascade_set_ids(expr, ids);
            }
            children = &create.children;
        }
        m::Node::Text(text) => {
            for part in &text.parts {
                collect_expr_cascade_set_ids(part, ids);
            }
        }
        m::Node::Invoke(invoke) => {
            collect_expr_cascade_set_ids(&invoke.callee, ids);
            for argument in &invoke.arguments {
                collect_expr_cascade_set_ids(argument, ids);
            }
        }
        m::Node::Outlet(_) | m::Node::Placeholder(_) => {}
    }
    for child in children {
        collect_cascade_set_ids(child, ids);
    }
}

pub(crate) fn cascade_candidate_sets_for(
    model: &m::SourceModel,
    components: &[m::Component],
) -> Vec<m::BuiltCssCandidateSet> {
    let mut ids = BTreeSet::new();
    for component in components {
        for slot in &component.slots {
            if let Some(initial) = &slot.initial {
                collect_expr_cascade_set_ids(initial, &mut ids);
            }
        }
        collect_cascade_set_ids(&component.root, &mut ids);
    }
    model
        .built_css_cascade
        .as_ref()
        .map(|table| {
            table
                .candidate_sets
                .iter()
                .filter(|set| ids.contains(&set.id))
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn for_each_program_cascade_reference_mut(
    statements: &mut [m::ProgramStatement],
    visit: &mut impl FnMut(&mut m::BuiltCssCascadeReference),
) {
    for statement in statements {
        match statement {
            m::ProgramStatement::Declare { value, .. } => {
                if let Some(value) = value {
                    for_each_expr_cascade_reference_mut(value, visit);
                }
            }
            m::ProgramStatement::Assign { value, .. } => {
                for_each_expr_cascade_reference_mut(value, visit)
            }
            m::ProgramStatement::Evaluate { expression } => {
                for_each_expr_cascade_reference_mut(expression, visit)
            }
            m::ProgramStatement::If {
                condition,
                consequent,
                alternate,
            } => {
                for_each_expr_cascade_reference_mut(condition, visit);
                for_each_program_cascade_reference_mut(consequent, visit);
                for_each_program_cascade_reference_mut(alternate, visit);
            }
            m::ProgramStatement::ForOf { source, body, .. } => {
                for_each_expr_cascade_reference_mut(source, visit);
                for_each_program_cascade_reference_mut(body, visit);
            }
            m::ProgramStatement::For {
                init,
                condition,
                update,
                body,
            } => {
                for_each_program_cascade_reference_mut(init, visit);
                if let Some(condition) = condition {
                    for_each_expr_cascade_reference_mut(condition, visit);
                }
                for_each_program_cascade_reference_mut(update, visit);
                for_each_program_cascade_reference_mut(body, visit);
            }
            m::ProgramStatement::Continue | m::ProgramStatement::Break => {}
            m::ProgramStatement::Return { value } => {
                if let Some(value) = value {
                    for_each_expr_cascade_reference_mut(value, visit);
                }
            }
            m::ProgramStatement::Push { target, values } => {
                for_each_expr_cascade_reference_mut(target, visit);
                for value in values {
                    for_each_expr_cascade_reference_mut(value, visit);
                }
            }
            m::ProgramStatement::SetAdd { target, value } => {
                for_each_expr_cascade_reference_mut(target, visit);
                for_each_expr_cascade_reference_mut(value, visit);
            }
            m::ProgramStatement::MapSet { target, key, value } => {
                for_each_expr_cascade_reference_mut(target, visit);
                for_each_expr_cascade_reference_mut(key, visit);
                for_each_expr_cascade_reference_mut(value, visit);
            }
        }
    }
}

fn for_each_expr_cascade_reference_mut(
    expr: &mut m::Expr,
    visit: &mut impl FnMut(&mut m::BuiltCssCascadeReference),
) {
    match expr {
        m::Expr::Record { base, fields } => {
            if let Some(base) = base {
                for_each_expr_cascade_reference_mut(base, visit);
            }
            for value in fields.values_mut() {
                for_each_expr_cascade_reference_mut(value, visit);
            }
        }
        m::Expr::Array { items } => {
            for item in items {
                for_each_expr_cascade_reference_mut(item, visit);
            }
        }
        m::Expr::Project { source, body, .. } => {
            for_each_expr_cascade_reference_mut(source, visit);
            for_each_expr_cascade_reference_mut(body, visit);
        }
        m::Expr::SelectRows { source, equals, .. } => {
            for_each_expr_cascade_reference_mut(source, visit);
            for_each_expr_cascade_reference_mut(equals, visit);
        }
        m::Expr::MapPairs { source } | m::Expr::Entries { source } => {
            for_each_expr_cascade_reference_mut(source, visit);
        }
        m::Expr::Function { body, .. } => for_each_expr_cascade_reference_mut(body, visit),
        m::Expr::Program { statements } => {
            for_each_program_cascade_reference_mut(statements, visit)
        }
        m::Expr::Call { callee, arguments } => {
            for_each_expr_cascade_reference_mut(callee, visit);
            for argument in arguments {
                for_each_expr_cascade_reference_mut(argument, visit);
            }
        }
        m::Expr::Builtin { arguments, .. } => {
            for argument in arguments {
                for_each_expr_cascade_reference_mut(argument, visit);
            }
        }
        m::Expr::Template { node } | m::Expr::NodeValue { node } => {
            for_each_cascade_reference_mut(node, visit);
        }
        m::Expr::Object { properties } => {
            for value in properties.values_mut() {
                for_each_expr_cascade_reference_mut(value, visit);
            }
        }
        m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
            for_each_expr_cascade_reference_mut(object, visit);
            for_each_expr_cascade_reference_mut(key, visit);
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            for_each_expr_cascade_reference_mut(condition, visit);
            for_each_expr_cascade_reference_mut(consequent, visit);
            for_each_expr_cascade_reference_mut(alternate, visit);
        }
        m::Expr::Unary { value, .. } => for_each_expr_cascade_reference_mut(value, visit),
        m::Expr::Binary { left, right, .. } => {
            for_each_expr_cascade_reference_mut(left, visit);
            for_each_expr_cascade_reference_mut(right, visit);
        }
        m::Expr::RegistryClass { registry_class } => {
            for argument in &mut registry_class.arguments {
                for_each_expr_cascade_reference_mut(argument, visit);
            }
        }
        m::Expr::Opaque { reads, .. } => {
            for read in reads {
                for_each_expr_cascade_reference_mut(read, visit);
            }
        }
        m::Expr::Context { .. }
        | m::Expr::Environment { .. }
        | m::Expr::Literal { .. }
        | m::Expr::StaticAsset { .. }
        | m::Expr::ViewportMatches { .. }
        | m::Expr::ViewportMedia { .. }
        | m::Expr::ViewportWidth
        | m::Expr::ViewportHeight
        | m::Expr::Slot { .. }
        | m::Expr::Item { .. }
        | m::Expr::Binding { .. }
        | m::Expr::Undefined => {}
    }
}

pub(crate) fn for_each_cascade_reference_mut(
    node: &mut m::Node,
    visit: &mut impl FnMut(&mut m::BuiltCssCascadeReference),
) {
    let mut children: &mut [m::Node] = &mut [];
    match node {
        m::Node::Fragment(fragment) => {
            if let Some(provides) = &mut fragment.provides {
                for_each_expr_cascade_reference_mut(&mut provides.value, visit);
            }
            children = &mut fragment.children;
        }
        m::Node::Element(element) => {
            for declaration in &mut element.style {
                if let Some(cascade) = &mut declaration.cascade {
                    visit(cascade);
                }
            }
            for expr in element.props.values_mut() {
                for_each_expr_cascade_reference_mut(expr, visit);
            }
            children = &mut element.children;
        }
        m::Node::Layer(layer) => {
            for declaration in &mut layer.style {
                if let Some(cascade) = &mut declaration.cascade {
                    visit(cascade);
                }
            }
            children = &mut layer.children;
        }
        m::Node::Instance(instance) => {
            for expr in instance
                .prop_sources
                .iter_mut()
                .chain(instance.props.values_mut())
            {
                for_each_expr_cascade_reference_mut(expr, visit);
            }
            children = &mut instance.children;
        }
        m::Node::Branch(branch) => {
            for_each_expr_cascade_reference_mut(&mut branch.on, visit);
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    for_each_cascade_reference_mut(child, visit);
                }
            }
        }
        m::Node::List(list) => {
            for_each_expr_cascade_reference_mut(&mut list.source, visit);
            if let Some(key) = &mut list.key {
                for_each_expr_cascade_reference_mut(key, visit);
            }
            children = &mut list.children;
        }
        m::Node::RenderFunction(function) => children = &mut function.children,
        m::Node::CreateElement(create) => {
            for_each_expr_cascade_reference_mut(&mut create.tag, visit);
            for expr in create.props.values_mut() {
                for_each_expr_cascade_reference_mut(expr, visit);
            }
            children = &mut create.children;
        }
        m::Node::Text(text) => {
            for part in &mut text.parts {
                for_each_expr_cascade_reference_mut(part, visit);
            }
        }
        m::Node::Invoke(invoke) => {
            for_each_expr_cascade_reference_mut(&mut invoke.callee, visit);
            for argument in &mut invoke.arguments {
                for_each_expr_cascade_reference_mut(argument, visit);
            }
        }
        m::Node::Outlet(_) | m::Node::Placeholder(_) => {}
    }
    for child in children {
        for_each_cascade_reference_mut(child, visit);
    }
}

pub(crate) fn canonicalize_cascade_candidate_sets(model: &mut m::SourceModel) {
    let Some(table) = model.built_css_cascade.as_mut() else {
        return;
    };
    let known: BTreeMap<String, Vec<String>> = table
        .candidate_sets
        .iter()
        .map(|set| (set.id.clone(), set.rule_ids.clone()))
        .collect();
    let mut canonical_ids: BTreeMap<Vec<String>, String> = BTreeMap::new();
    let mut canonical_sets: Vec<m::BuiltCssCandidateSet> = Vec::new();
    let mut rewrite = |reference: &mut m::BuiltCssCascadeReference| {
        let Some(rule_ids) = known.get(&reference.candidate_set_id).cloned() else {
            return;
        };
        let id = if let Some(id) = canonical_ids.get(&rule_ids) {
            id.clone()
        } else {
            let id = format!("c{:06}", canonical_sets.len() + 1);
            canonical_ids.insert(rule_ids.clone(), id.clone());
            canonical_sets.push(m::BuiltCssCandidateSet {
                id: id.clone(),
                rule_ids,
            });
            id
        };
        reference.candidate_set_id = id;
    };
    for component in &mut model.components {
        for slot in &mut component.slots {
            if let Some(initial) = &mut slot.initial {
                for_each_expr_cascade_reference_mut(initial, &mut rewrite);
            }
        }
        for_each_cascade_reference_mut(&mut component.root, &mut rewrite);
    }
    if let Some(document) = model.document_style.as_mut() {
        for declarations in document.display_classes.values_mut() {
            for class in declarations {
                if let Some(cascade) = &mut class.declaration.cascade {
                    rewrite(cascade);
                }
            }
        }
        for part in [&mut document.root, &mut document.body]
            .into_iter()
            .filter_map(Option::as_mut)
        {
            for declaration in &mut part.style {
                if let Some(cascade) = &mut declaration.cascade {
                    rewrite(cascade);
                }
            }
        }
    }
    if let Some(table) = model.built_css_cascade.as_mut() {
        table.candidate_sets = canonical_sets;
    }
}
