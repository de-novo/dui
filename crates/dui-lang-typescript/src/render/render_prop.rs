//! Merges a `useRender` element with its default props.

use super::{
    Context,
    reads::push_direct_reads,
    reidentify::{reidentify_expr, reidentify_values},
    syntax_values::{object_key, object_property, tag},
};
use crate::{
    style,
    symbols::literal,
    syntax::{children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

#[derive(Default)]
struct UseRenderProps<'tree> {
    values: BTreeMap<String, m::Expr>,
    /// Ordered object-spread sources up to the final run of explicit properties.
    prop_sources: Vec<m::Expr>,
    /// Explicit properties after the last spread, in source-model object form.
    trailing_props: BTreeMap<String, m::Expr>,
    class_name: Option<(Ast<'tree>, m::Expr)>,
    style: Option<(Ast<'tree>, m::Expr)>,
    children: Option<m::Expr>,
    open_class: bool,
}

fn object_merge_expr(base: &m::Expr, overlay: &m::Expr) -> m::Expr {
    match (base, overlay) {
        (
            m::Expr::Object {
                properties: base_properties,
            },
            m::Expr::Object {
                properties: overlay_properties,
            },
        ) => {
            let mut properties = base_properties.clone();
            properties.extend(overlay_properties.clone());
            m::Expr::Object { properties }
        }
        _ => {
            let mut reads = Vec::new();
            push_direct_reads(base, &mut reads);
            push_direct_reads(overlay, &mut reads);
            m::Expr::Opaque {
                text: "useRender merged style".into(),
                reads,
            }
        }
    }
}

fn event_merge_expr(render: &m::Expr, internal: &m::Expr) -> m::Expr {
    let mut reads = Vec::new();
    push_direct_reads(render, &mut reads);
    push_direct_reads(internal, &mut reads);
    m::Expr::Opaque {
        text: "useRender merged event handler".into(),
        reads,
    }
}

fn joined_class_expr(render: Option<m::Expr>, internal: Option<m::Expr>) -> Option<m::Expr> {
    match (render, internal) {
        (Some(render), Some(internal)) => Some(m::Expr::Array {
            items: vec![render, internal],
        }),
        (Some(render), None) => Some(render),
        (None, Some(internal)) => Some(internal),
        (None, None) => None,
    }
}

fn static_class_text(expr: &m::Expr) -> Option<String> {
    match expr {
        m::Expr::Literal { value } => value.as_str().map(str::to_owned),
        m::Expr::Array { items } => {
            let mut out = Vec::new();
            for item in items {
                match item {
                    m::Expr::Literal { value }
                        if value.is_null() || value.as_bool() == Some(false) => {}
                    m::Expr::Literal { value } => {
                        out.push(value.as_str()?.to_owned());
                    }
                    m::Expr::Undefined => {}
                    m::Expr::Array { .. } => out.push(static_class_text(item)?),
                    _ => return None,
                }
            }
            Some(out.join(" "))
        }
        _ => None,
    }
}

impl Context<'_> {
    fn use_render_props<'tree>(
        &mut self,
        input: Option<Ast<'tree>>,
        id: &str,
    ) -> Result<UseRenderProps<'tree>, ()> {
        let mut out = UseRenderProps::default();
        let Some(input) = input else {
            return Ok(out);
        };
        if input.kind() != "object" {
            return Err(());
        }
        let mut spreads = 0usize;
        let mut trailing = BTreeMap::new();
        for member in children(input) {
            match member.kind() {
                "pair" => {
                    let Some(key) = field(member, "key").and_then(|key| object_key(self.file, key))
                    else {
                        return Err(());
                    };
                    let Some(value) = field(member, "value") else {
                        return Err(());
                    };
                    let value = unwrap_expr(value);
                    let expr = if key == "children" {
                        self.jsx_prop_template(value, format!("{id}.prop.children"))
                            .unwrap_or_else(|| self.expr(value))
                    } else if key == "className" {
                        self.class_input(value)
                    } else {
                        self.expr(value)
                    };
                    if key == "className" {
                        out.class_name = Some((value, expr.clone()));
                    } else if key == "style" {
                        out.style = Some((value, expr.clone()));
                    } else if key == "children" {
                        out.children = Some(expr.clone());
                    }
                    out.values.insert(key.clone(), expr.clone());
                    trailing.insert(key, expr);
                }
                "shorthand_property_identifier" => {
                    let key = self.file.text(member).to_owned();
                    let expr = if key == "className" {
                        self.class_input(member)
                    } else {
                        self.expr(member)
                    };
                    if key == "className" {
                        out.class_name = Some((member, expr.clone()));
                    } else if key == "style" {
                        out.style = Some((member, expr.clone()));
                    } else if key == "children" {
                        out.children = Some(expr.clone());
                    }
                    out.values.insert(key.clone(), expr.clone());
                    trailing.insert(key, expr);
                }
                "spread_element" => {
                    out.open_class = true;
                    if let Some(value) = first(member) {
                        if !trailing.is_empty() {
                            out.prop_sources.push(m::Expr::Object {
                                properties: std::mem::take(&mut trailing),
                            });
                        }
                        let spread = self.spread_arm(value);
                        out.values.insert(format!("...{spreads}"), spread.clone());
                        out.prop_sources.push(spread);
                        spreads += 1;
                    }
                }
                _ => return Err(()),
            }
        }
        out.trailing_props = trailing;
        Ok(out)
    }

    fn default_render_element(
        &mut self,
        open: Ast<'_>,
        (id, tag): (String, String),
        prop_sources: Vec<m::Expr>,
        values: BTreeMap<String, m::Expr>,
        hook: &UseRenderProps<'_>,
        location: &m::Location,
    ) -> m::Node {
        let mut el = m::Element {
            prop_sources,
            id,
            tag,
            role: None,
            role_provenance: None,
            module: None,
            package: None,
            class_evidence: None,
            props: values,
            style: vec![],
            unresolved_style: vec![],
            unmodeled_style: vec![],
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            children: vec![],
            shadow_root: None,
            location: location.clone(),
        };
        if let Some((value, _)) = &hook.style {
            style::value_attribute(
                self.file,
                false,
                Some(*value),
                self.file.text(*value),
                self.file.loc(*value),
                self.stylesheet_needs_build,
                &mut el,
            );
        }
        if let Some((value, _)) = &hook.class_name {
            style::value_attribute(
                self.file,
                true,
                Some(*value),
                self.file.text(*value),
                self.file.loc(*value),
                self.stylesheet_needs_build,
                &mut el,
            );
        }
        let class_text = if hook.open_class {
            None
        } else {
            match &hook.class_name {
                None => Some(String::new()),
                Some((_, expr)) => static_class_text(expr),
            }
        };
        if class_text.is_none() {
            let (text, location) = hook.class_name.as_ref().map_or_else(
                || ("useRender props className".to_owned(), location.clone()),
                |(value, _)| (self.file.text(*value).to_owned(), self.file.loc(*value)),
            );
            self.ensure_unresolved_class(&mut el, &text, location);
        }
        self.apply_sheet_classes(open, &mut el, class_text.as_deref());
        if class_text.is_some() {
            el.unresolved_style
                .retain(|item| item.syntax != m::StyleSyntax::Class);
        }
        el.style
            .sort_by_key(|decl| decl.from.syntax == m::StyleSyntax::Inline);
        m::Node::Element(el)
    }

    fn reapply_intrinsic_merge_styles(
        &mut self,
        source: Ast<'_>,
        el: &mut m::Element,
        hook: &UseRenderProps<'_>,
    ) {
        el.style.clear();
        el.unresolved_style.clear();
        let open = tag(source);
        if let Some((value, _)) = &hook.style {
            style::value_attribute(
                self.file,
                false,
                Some(*value),
                self.file.text(*value),
                self.file.loc(*value),
                self.stylesheet_needs_build,
                el,
            );
        }
        for attribute in open.children_by_field_name("attribute", &mut open.walk()) {
            if attribute.kind() != "jsx_attribute" {
                continue;
            }
            let Some(key) = first(attribute).map(|key| self.file.text(key)) else {
                continue;
            };
            if key == "style" || key == "className" {
                style::attribute(self.file, attribute, self.stylesheet_needs_build, el);
            }
        }
        if let Some((value, _)) = &hook.class_name {
            style::value_attribute(
                self.file,
                true,
                Some(*value),
                self.file.text(*value),
                self.file.loc(*value),
                self.stylesheet_needs_build,
                el,
            );
        }
        let class_text = if hook.open_class {
            None
        } else {
            match el.props.get("className") {
                None => Some(String::new()),
                Some(expr) => static_class_text(expr),
            }
        };
        if class_text.is_none() {
            let (text, location) = hook.class_name.as_ref().map_or_else(
                || ("useRender merged className".to_owned(), el.location.clone()),
                |(value, _)| (self.file.text(*value).to_owned(), self.file.loc(*value)),
            );
            self.ensure_unresolved_class(el, &text, location);
        }
        self.apply_sheet_classes(open, el, class_text.as_deref());
        if class_text.is_some() {
            el.unresolved_style
                .retain(|item| item.syntax != m::StyleSyntax::Class);
        }
        el.style
            .sort_by_key(|decl| decl.from.syntax == m::StyleSyntax::Inline);
    }

    fn merge_rendered_node(
        &mut self,
        source: Ast<'_>,
        node: m::Node,
        hook: &UseRenderProps<'_>,
    ) -> m::Node {
        match node {
            m::Node::Element(mut el) => {
                let render_class = el.props.get("className").cloned();
                let render_style = el.props.get("style").cloned();
                let render_has_children =
                    !el.children.is_empty() || el.props.contains_key("children");
                for (key, value) in &hook.values {
                    if key == "className" {
                        continue;
                    }
                    if key == "style" {
                        continue;
                    }
                    if key == "children" {
                        if !render_has_children {
                            el.props.entry(key.clone()).or_insert_with(|| value.clone());
                        }
                        continue;
                    }
                    if key == "ref" {
                        let mut reads = Vec::new();
                        push_direct_reads(value, &mut reads);
                        let merged = m::Expr::Opaque {
                            text: "useRender ref merging is unresolved".into(),
                            reads,
                        };
                        el.props.insert(key.clone(), merged);
                        continue;
                    }
                    if key.starts_with("on")
                        && key.chars().nth(2).is_some_and(|c| c.is_uppercase())
                        && el.props.contains_key(key)
                    {
                        let render = el.props.get(key).cloned().unwrap_or_else(|| value.clone());
                        el.props
                            .insert(key.clone(), event_merge_expr(&render, value));
                        continue;
                    }
                    el.props.entry(key.clone()).or_insert_with(|| value.clone());
                }
                if let Some(class_name) =
                    joined_class_expr(render_class, hook.values.get("className").cloned())
                {
                    el.props.insert("className".into(), class_name);
                }
                match (hook.values.get("style"), render_style) {
                    (Some(internal), Some(render)) => {
                        el.props
                            .insert("style".into(), object_merge_expr(internal, &render));
                    }
                    (Some(internal), None) => {
                        el.props.insert("style".into(), internal.clone());
                    }
                    _ => {}
                }
                if el.module.is_none() && el.tag.starts_with(char::is_lowercase) {
                    self.reapply_intrinsic_merge_styles(source, &mut el, hook);
                }
                m::Node::Element(el)
            }
            m::Node::Instance(mut instance) => {
                let render_has_children =
                    !instance.children.is_empty() || instance.props.contains_key("children");
                for (key, value) in &hook.values {
                    if key == "children" {
                        if !render_has_children {
                            instance
                                .props
                                .entry(key.clone())
                                .or_insert_with(|| value.clone());
                        }
                    } else if key == "className" {
                        let render = instance.props.get(key).cloned();
                        if let Some(class_name) = joined_class_expr(render, Some(value.clone())) {
                            instance.props.insert(key.clone(), class_name);
                        }
                    } else if key == "style" {
                        if let Some(render) = instance.props.get(key).cloned() {
                            instance
                                .props
                                .insert(key.clone(), object_merge_expr(value, &render));
                        } else {
                            instance.props.insert(key.clone(), value.clone());
                        }
                    } else {
                        instance
                            .props
                            .entry(key.clone())
                            .or_insert_with(|| value.clone());
                    }
                }
                m::Node::Instance(instance)
            }
            other => other,
        }
    }

    /// Lower the documented Base UI render-delegation hook without running it. The rule
    /// covers element selection and the element-prop merge fixed by the public documentation:
    /// <https://base-ui.com/react/utils/use-render> and
    /// <https://base-ui.com/react/handbook/composition>. Callback renders, ref merging and
    /// conversion of state to data attributes stay outside this syntax-only rule.
    pub(super) fn use_render(&mut self, n: Ast<'_>, id: String) -> Option<m::Node> {
        self.use_render_rule.as_ref()?;
        let function = field(n, "function")?;
        if function.kind() != "identifier" {
            return None;
        }
        let (module, symbol) = self.file.bindings.get(self.file.text(function))?;
        if module != "@base-ui/react/use-render" || symbol != "useRender" {
            return None;
        }
        let arguments = field(n, "arguments")?;
        let config = first(arguments).map(unwrap_expr)?;
        if config.kind() != "object" {
            return None;
        }
        let location = self.file.loc(n);
        if object_property(self.file, config, "enabled")
            .and_then(|value| literal(self.file, value))
            .is_some_and(|value| value == false)
        {
            return Some(m::Node::Fragment(m::Fragment {
                provides: None,
                id,
                children: vec![],
                location,
            }));
        }
        let hook = match self.use_render_props(object_property(self.file, config, "props"), &id) {
            Ok(props) => props,
            Err(()) => {
                return Some(self.placeholder(n, id, "useRender props are unresolved"));
            }
        };
        let render_value = object_property(self.file, config, "render");
        let on = render_value
            .map(|value| self.expr(value))
            .unwrap_or(m::Expr::Undefined);
        let default_tag = object_property(self.file, config, "defaultTagName")
            .and_then(|value| literal(self.file, value))
            .and_then(|value| value.as_str().map(str::to_owned));
        let mut default_values = hook.trailing_props.clone();
        let mut default_sources = hook.prop_sources.clone();
        reidentify_values(
            &mut default_values,
            &format!("{id}.prop.children"),
            &format!("{id}.default.prop.children"),
        );
        for source in &mut default_sources {
            reidentify_expr(
                source,
                &format!("{id}.prop.children"),
                &format!("{id}.default.prop.children"),
            );
        }
        let default_element = if let Some(default_tag) = default_tag {
            self.default_render_element(
                n,
                (format!("{id}.default"), default_tag),
                default_sources,
                default_values,
                &hook,
                &location,
            )
        } else {
            m::Node::CreateElement(m::CreateElement {
                id: format!("{id}.default"),
                render_delegate: false,
                tag: object_property(self.file, config, "defaultTagName")
                    .map(|value| self.expr(value))
                    .unwrap_or(m::Expr::Undefined),
                props: if default_sources.is_empty() {
                    default_values
                } else {
                    hook.values.clone()
                },
                children: vec![],
                location: location.clone(),
            })
        };
        let rendered = match render_value.map(unwrap_expr) {
            Some(value) if matches!(value.kind(), "jsx_element" | "jsx_self_closing_element") => {
                let lowered = self.node(value, format!("{id}.rendered"));
                self.merge_rendered_node(value, lowered, &hook)
            }
            Some(value) => {
                let expr = self.expr(value);
                if let m::Expr::Slot { path, .. } = &expr
                    && path.is_empty()
                {
                    m::Node::CreateElement(m::CreateElement {
                        id: format!("{id}.rendered"),
                        render_delegate: true,
                        tag: expr,
                        props: hook.values.clone(),
                        children: vec![],
                        location: location.clone(),
                    })
                } else {
                    self.placeholder(
                        value,
                        format!("{id}.rendered"),
                        "useRender render value is unresolved",
                    )
                }
            }
            None => self.placeholder(
                n,
                format!("{id}.rendered"),
                "useRender render value is unresolved",
            ),
        };
        Some(m::Node::Branch(m::Branch {
            id,
            on,
            arms: vec![
                m::Arm {
                    when: m::Match::Truthy(true),
                    children: vec![rendered],
                },
                m::Arm {
                    when: m::Match::Otherwise,
                    children: vec![default_element],
                },
            ],
            location,
        }))
    }
}
