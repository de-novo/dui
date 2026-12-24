//! Merges a `useRender` element with its default props.

use super::{
    Context,
    nodes::truthy_branch,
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

impl<'tree> UseRenderProps<'tree> {
    fn record(&mut self, key: String, node: Ast<'tree>, expr: m::Expr) {
        match key.as_str() {
            "className" => self.class_name = Some((node, expr.clone())),
            "style" => self.style = Some((node, expr.clone())),
            "children" => self.children = Some(expr.clone()),
            _ => {}
        }
        self.values.insert(key.clone(), expr.clone());
        self.trailing_props.insert(key, expr);
    }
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

/// The rendered element's own props win, except that classes join, styles merge and event
/// handlers both run.
fn merge_element_props(el: &mut m::Element, hook: &UseRenderProps<'_>) {
    let render_class = el.props.get("className").cloned();
    let render_style = el.props.get("style").cloned();
    let render_has_children = !el.children.is_empty() || el.props.contains_key("children");
    for (key, value) in &hook.values {
        let merged = match (key.as_str(), el.props.get(key)) {
            ("className" | "style", _) => continue,
            ("children", _) if render_has_children => continue,
            ("ref", _) => {
                let mut reads = Vec::new();
                push_direct_reads(value, &mut reads);
                m::Expr::Opaque {
                    text: "useRender ref merging is unresolved".into(),
                    reads,
                }
            }
            (key, Some(render)) if is_event_prop(key) => event_merge_expr(render, value),
            (_, Some(_)) => continue,
            (_, None) => value.clone(),
        };
        el.props.insert(key.clone(), merged);
    }
    if let Some(class_name) = joined_class_expr(render_class, hook.values.get("className").cloned())
    {
        el.props.insert("className".into(), class_name);
    }
    if let Some(internal) = hook.values.get("style") {
        let style = match render_style {
            Some(render) => object_merge_expr(internal, &render),
            None => internal.clone(),
        };
        el.props.insert("style".into(), style);
    }
}

fn is_event_prop(key: &str) -> bool {
    key.strip_prefix("on")
        .is_some_and(|event| event.starts_with(char::is_uppercase))
}

/// A component decides itself what its handlers and ref mean, so only its classes and style merge.
fn merge_instance_props(instance: &mut m::Instance, hook: &UseRenderProps<'_>) {
    let render_has_children =
        !instance.children.is_empty() || instance.props.contains_key("children");
    for (key, value) in &hook.values {
        let merged = match (key.as_str(), instance.props.get(key)) {
            ("children", _) if render_has_children => continue,
            ("className", Some(render)) => m::Expr::Array {
                items: vec![render.clone(), value.clone()],
            },
            ("style", Some(render)) => object_merge_expr(value, render),
            (_, Some(_)) => continue,
            (_, None) => value.clone(),
        };
        instance.props.insert(key.clone(), merged);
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
                    out.record(key, value, expr);
                }
                "shorthand_property_identifier" => {
                    let key = self.file.text(member).to_owned();
                    let expr = if key == "className" {
                        self.class_input(member)
                    } else {
                        self.expr(member)
                    };
                    out.record(key, member, expr);
                }
                "spread_element" => {
                    out.open_class = true;
                    if let Some(value) = first(member) {
                        if !out.trailing_props.is_empty() {
                            out.prop_sources.push(m::Expr::Object {
                                properties: std::mem::take(&mut out.trailing_props),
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
            control: None,
            symbol: None,
            particles: None,
            embedded_document: None,
            children: vec![],
            shadow_root: None,
            location: location.clone(),
        };
        if let Some((value, _)) = &hook.style {
            self.apply_hook_value(false, *value, &mut el);
        }
        if let Some((value, _)) = &hook.class_name {
            self.apply_hook_value(true, *value, &mut el);
        }
        let class_text = if hook.open_class {
            None
        } else {
            match &hook.class_name {
                None => Some(String::new()),
                Some((_, expr)) => static_class_text(expr),
            }
        };
        self.apply_hook_classes(open, &mut el, hook, class_text, "useRender props className");
        m::Node::Element(el)
    }

    fn apply_hook_value(&self, class: bool, value: Ast<'_>, el: &mut m::Element) {
        style::value_attribute(
            self.file,
            class,
            Some(value),
            self.file.text(value),
            self.file.loc(value),
            self.stylesheet_needs_build,
            el,
        );
    }

    /// Stylesheet rules for the merged classes; without their text the element keeps one
    /// unresolved class, named after `missing` where the hook has no class of its own.
    fn apply_hook_classes(
        &mut self,
        open: Ast<'_>,
        el: &mut m::Element,
        hook: &UseRenderProps<'_>,
        class_text: Option<String>,
        missing: &str,
    ) {
        if class_text.is_none() {
            let (text, location) = hook.class_name.as_ref().map_or_else(
                || (missing, el.location.clone()),
                |(value, _)| (self.file.text(*value), self.file.loc(*value)),
            );
            self.ensure_unresolved_class(el, text, location);
        }
        self.apply_sheet_classes(open, el, class_text.as_deref());
        if class_text.is_some() {
            el.unresolved_style
                .retain(|item| item.syntax != m::StyleSyntax::Class);
        }
        el.style
            .sort_by_key(|decl| decl.from.syntax == m::StyleSyntax::Inline);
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
            self.apply_hook_value(false, *value, el);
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
            self.apply_hook_value(true, *value, el);
        }
        let class_text = if hook.open_class {
            None
        } else {
            match el.props.get("className") {
                None => Some(String::new()),
                Some(expr) => static_class_text(expr),
            }
        };
        self.apply_hook_classes(open, el, hook, class_text, "useRender merged className");
    }

    fn merge_rendered_node(
        &mut self,
        source: Ast<'_>,
        node: m::Node,
        hook: &UseRenderProps<'_>,
    ) -> m::Node {
        match node {
            m::Node::Element(mut el) => {
                merge_element_props(&mut el, hook);
                if el.module.is_none() && el.tag.starts_with(char::is_lowercase) {
                    self.reapply_intrinsic_merge_styles(source, &mut el, hook);
                }
                m::Node::Element(el)
            }
            m::Node::Instance(mut instance) => {
                merge_instance_props(&mut instance, hook);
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
        let config = self.use_render_config(n)?;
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
        let Ok(hook) = self.use_render_props(object_property(self.file, config, "props"), &id)
        else {
            return Some(self.placeholder(n, id, "useRender props are unresolved"));
        };
        let render = object_property(self.file, config, "render");
        let on = render
            .map(|value| self.expr(value))
            .unwrap_or(m::Expr::Undefined);
        let default_element = self.default_element(n, config, &hook, &id);
        let rendered = self.rendered_element(n, render, &hook, format!("{id}.rendered"));
        Some(truthy_branch(
            id,
            location,
            on,
            vec![rendered],
            vec![default_element],
        ))
    }

    /// The options object of a `useRender` call.
    fn use_render_config<'t>(&self, n: Ast<'t>) -> Option<Ast<'t>> {
        self.use_render_rule.as_ref()?;
        let function = field(n, "function").filter(|f| f.kind() == "identifier")?;
        let (module, symbol) = self.file.bindings.get(self.file.text(function))?;
        if module != "@base-ui/react/use-render" || symbol != "useRender" {
            return None;
        }
        first(field(n, "arguments")?)
            .map(unwrap_expr)
            .filter(|config| config.kind() == "object")
    }

    /// The element for a call without `render`. Its children get identifiers of their own.
    fn default_element(
        &mut self,
        n: Ast<'_>,
        config: Ast<'_>,
        hook: &UseRenderProps<'_>,
        id: &str,
    ) -> m::Node {
        let mut values = hook.trailing_props.clone();
        let mut sources = hook.prop_sources.clone();
        let old_prefix = format!("{id}.prop.children");
        let new_prefix = format!("{id}.default.prop.children");
        reidentify_values(&mut values, &old_prefix, &new_prefix);
        for source in &mut sources {
            reidentify_expr(source, &old_prefix, &new_prefix);
        }
        let id = format!("{id}.default");
        let location = self.file.loc(n);
        let tag = object_property(self.file, config, "defaultTagName");
        let literal_tag = tag
            .and_then(|value| literal(self.file, value))
            .and_then(|value| value.as_str().map(str::to_owned));
        if let Some(tag) = literal_tag {
            return self.default_render_element(n, (id, tag), sources, values, hook, &location);
        }
        m::Node::CreateElement(m::CreateElement {
            id,
            render_delegate: false,
            tag: tag
                .map(|value| self.expr(value))
                .unwrap_or(m::Expr::Undefined),
            props: if sources.is_empty() {
                values
            } else {
                hook.values.clone()
            },
            children: vec![],
            location,
        })
    }

    /// The element passed as `render`, with the hook's props merged into it.
    fn rendered_element(
        &mut self,
        n: Ast<'_>,
        render: Option<Ast<'_>>,
        hook: &UseRenderProps<'_>,
        id: String,
    ) -> m::Node {
        const UNRESOLVED: &str = "useRender render value is unresolved";
        let Some(value) = render.map(unwrap_expr) else {
            return self.placeholder(n, id, UNRESOLVED);
        };
        if matches!(value.kind(), "jsx_element" | "jsx_self_closing_element") {
            let lowered = self.node(value, id);
            return self.merge_rendered_node(value, lowered, hook);
        }
        let tag = self.expr(value);
        if !matches!(&tag, m::Expr::Slot { path, .. } if path.is_empty()) {
            return self.placeholder(value, id, UNRESOLVED);
        }
        m::Node::CreateElement(m::CreateElement {
            id,
            render_delegate: true,
            tag,
            props: hook.values.clone(),
            children: vec![],
            location: self.file.loc(n),
        })
    }
}
