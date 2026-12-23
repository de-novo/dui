//! Expands elements whose tag is an expression.

use super::state::{ElementInput, Expander};
use crate::expr_label::expr_label;
use crate::runtime::js_value::runtime_string;
use crate::runtime::value::{Eval, RuntimeValue, Scope};
use dui_core::source_model as sm;

impl<'a> Expander<'a> {
    pub(super) fn expand_create_element(
        &mut self,
        create: &sm::CreateElement,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        let mut budget = 262_144;
        let tag = self.eval_expr(&create.tag, scope, None, &mut budget);
        if create.render_delegate {
            return self.expand_render_delegate(create, &tag, scope);
        }
        let name = if tag.known {
            runtime_string(&tag.value).filter(|name| is_supported_intrinsic_tag(name))
        } else {
            None
        };
        let Some(name) = name else {
            let reason = if tag.known {
                format!(
                    "{} - not expandable: does not evaluate to a supported intrinsic tag",
                    expr_label(&create.tag)
                )
            } else {
                self.unproven_expr_reason(&create.tag, scope)
            };
            return vec![self.placeholder_for_expr(reason, &create.tag, &create.location)];
        };
        self.expand_element_like(
            ElementInput {
                id: &create.id,
                tag: &name,
                role: None,
                role_provenance: None,
                module: None,
                package: None,
                prop_sources: &[],
                props: &create.props,
                class_evidence: None,
                style: &[],
                unresolved_style: &[],
                unmodeled_style: &[],
                children: &create.children,
                shadow_root: None,
                drawing: None,
                location: &create.location,
            },
            scope,
            stack,
        )
    }

    /// The element a component was given to render in place of its own.
    fn expand_render_delegate(
        &mut self,
        create: &sm::CreateElement,
        delegate: &Eval,
        scope: &Scope,
    ) -> Vec<sm::Node> {
        if delegate.known
            && let RuntimeValue::NodeContent(content) = &delegate.value
        {
            let (delegated, delegated_attrs_closed) =
                self.evaluate_element_props(&create.props, &[], scope);
            let class_unproven = create.props.get("className").is_some_and(|expr| {
                let mut budget = 262_144;
                !self.eval_expr(expr, scope, None, &mut budget).known
            });
            return self
                .expand_content(content, &scope.contexts)
                .into_iter()
                .map(|node| {
                    self.merge_delegated_node(
                        node,
                        &delegated,
                        &scope.contexts,
                        class_unproven,
                        delegated_attrs_closed,
                    )
                })
                .collect();
        }
        let reason = if delegate.known {
            "useRender render value does not evaluate to an element".to_owned()
        } else {
            self.unproven_expr_reason(&create.tag, scope)
        };
        vec![self.placeholder_for_expr(reason, &create.tag, &create.location)]
    }
}

fn is_supported_intrinsic_tag(tag: &str) -> bool {
    matches!(
        tag,
        "html"
            | "head"
            | "body"
            | "main"
            | "section"
            | "article"
            | "header"
            | "footer"
            | "nav"
            | "aside"
            | "div"
            | "span"
            | "blockquote"
            | "details"
            | "summary"
            | "strong"
            | "em"
            | "i"
            | "time"
            | "sup"
            | "sub"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "p"
            | "code"
            | "pre"
            | "a"
            | "button"
            | "label"
            | "input"
            | "textarea"
            | "select"
            | "option"
            | "progress"
            | "meter"
            | "ul"
            | "ol"
            | "li"
            | "dl"
            | "dt"
            | "dd"
            | "small"
            | "form"
            | "output"
            | "dialog"
            | "table"
            | "caption"
            | "thead"
            | "tbody"
            | "tfoot"
            | "tr"
            | "th"
            | "td"
            | "br"
            | "hr"
            | "figure"
            | "figcaption"
            | "img"
    )
}
