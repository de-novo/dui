//! Conditions that compare a value with itself or with a proven one.

use dui_core::source_model as sm;

/// A proven literal equality condition is no longer conditional: a matching equality
/// constraint simplifies away, and a mismatching one proves the declaration never applies.
/// Instance expansion binds variant choices at every use site, but some declarations reach
/// the final tree through paths that never re-evaluate the bound condition. Normalizing here
/// keeps the output honest either way: unproven (non-literal) conditions stay explicit.
pub(crate) fn simplify_proven_equality_conditions(node: &mut sm::Node) {
    match node {
        sm::Node::Element(element) => {
            element.style.retain_mut(|declaration| {
                let mut drop = false;
                if let Some(when) = &mut declaration.when
                    && let (Some(sm::Expr::Literal { value }), Some(equals)) =
                        (&when.expr, &when.equals)
                {
                    if value == equals {
                        when.expr = None;
                        when.equals = None;
                        if when.min_width.is_none()
                            && when.max_width.is_none()
                            && when.interaction.is_none()
                            && when.color_scheme.is_none()
                            && when.highlight.is_none()
                        {
                            declaration.when = None;
                        }
                    } else {
                        drop = true;
                    }
                }
                !drop
            });
            for child in &mut element.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::Layer(layer) => {
            for child in &mut layer.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::Instance(instance) => {
            for child in &mut instance.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    simplify_proven_equality_conditions(child);
                }
            }
        }
        sm::Node::List(list) => {
            for child in &mut list.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &mut function.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &mut create.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}
