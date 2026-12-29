//! One component body: its parameters, variables, static props and the branches they decide.
use super::{
    modules::{Graph, Module},
    resolve::{Decl, Locals, Scope},
    text::collapse,
    tree::{Field, Kind, NodeId, Tree},
    values::{Conditions, not, with},
};
use std::{collections::BTreeMap, rc::Rc};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Prop {
    Flag(bool),
    Text(String),
}

/// Props whose value stands in the JSX of the parent.
pub(super) type Props = BTreeMap<String, Prop>;

pub(super) struct Component<'a> {
    pub(super) graph: &'a Graph,
    pub(super) module: Rc<Module>,
    pub(super) node: NodeId,
    /// The components and helpers between the screen and this body.
    pub(super) via: Vec<String>,
    pub(super) scope: Scope,
    /// The name of the whole props object.
    props_name: Option<String>,
    /// Local names of destructured props.
    aliases: BTreeMap<String, String>,
    props: Props,
}

/// The names that an object pattern binds, each with the property that it reads.
pub(super) fn bound(tree: &Tree, pattern: NodeId) -> Vec<(&str, &str)> {
    tree.many(pattern, Field::Elements)
        .iter()
        .filter_map(|element| {
            let name = tree.one(*element, Field::Name)?;
            let property = tree.one(*element, Field::PropertyName).unwrap_or(name);
            Some((tree.identifier(name)?, tree.text(property)?))
        })
        .collect()
}

pub(super) fn first_parameter(tree: &Tree, function: NodeId) -> Option<NodeId> {
    tree.one(tree.one(function, Field::Parameters)?, Field::Name)
}

fn locals(tree: &Tree, function: NodeId) -> Locals {
    let body = tree
        .one(function, Field::Body)
        .filter(|body| tree.is(*body, Kind::Block));
    let Some(body) = body else {
        return Locals::new();
    };
    tree.many(body, Field::Statements)
        .iter()
        .filter(|statement| tree.is(**statement, Kind::VariableStatement))
        .filter_map(|statement| tree.one(*statement, Field::DeclarationList))
        .flat_map(|list| tree.many(list, Field::Declarations))
        .filter_map(|declaration| {
            let name = tree.identifier(tree.one(*declaration, Field::Name)?)?;
            let value = tree.unwrap(tree.one(*declaration, Field::Initializer))?;
            Some((name.to_owned(), value))
        })
        .collect()
}

/// What a function returns itself, without the functions inside it.
pub(super) fn returned(tree: &Tree, function: NodeId) -> Vec<NodeId> {
    let Some(body) = tree.one(function, Field::Body) else {
        return Vec::new();
    };
    if !tree.is(body, Kind::Block) {
        return if tree.is(function, Kind::ArrowFunction) {
            vec![body]
        } else {
            Vec::new()
        };
    }
    let mut found = Vec::new();
    let mut open = vec![body];
    while let Some(node) = open.pop() {
        if tree.is_function(node) {
            continue;
        }
        if tree.is(node, Kind::ReturnStatement) {
            found.extend(tree.one(node, Field::Expression));
        }
        open.extend(tree.children(node).iter().rev());
    }
    found
}

/// The opening part of a JSX element or a self-closing element.
pub(super) fn opening(tree: &Tree, node: NodeId) -> Option<NodeId> {
    if tree.is(node, Kind::JsxElement) {
        return tree.one(node, Field::OpeningElement);
    }
    tree.is(node, Kind::JsxSelfClosingElement).then_some(node)
}

pub(super) fn attributes(tree: &Tree, element: NodeId) -> &[NodeId] {
    tree.one(element, Field::Attributes)
        .map_or(&[], |list| tree.many(list, Field::Properties))
}

/// The value of the first attribute with this name, without the braces around it.
pub(super) fn attribute(tree: &Tree, element: NodeId, name: &str) -> Option<NodeId> {
    let attribute = attributes(tree, element)
        .iter()
        .find(|attribute| tree.name(**attribute) == Some(name))?;
    let value = tree.one(*attribute, Field::Initializer)?;
    Some(tree.one(value, Field::Expression).unwrap_or(value))
}

/// Whether a tag starts with a capital letter, so it is a component and no host element.
pub(super) fn is_component_tag(tree: &Tree, tag: NodeId) -> bool {
    tree.source(tag)
        .starts_with(|c: char| c.is_ascii_uppercase())
}

impl<'a> Component<'a> {
    pub(super) fn new(graph: &'a Graph, decl: Decl, via: Vec<String>, props: Props) -> Self {
        let Decl { module, node, .. } = decl;
        let tree = &module.tree;
        let parameter = first_parameter(tree, node);
        let props_name = parameter.and_then(|name| tree.identifier(name));
        let aliases = parameter
            .filter(|name| tree.is(*name, Kind::ObjectBindingPattern))
            .map(|pattern| bound(tree, pattern))
            .unwrap_or_default()
            .into_iter()
            .map(|(name, property)| (name.to_owned(), property.to_owned()))
            .collect();
        Self {
            graph,
            node,
            via,
            scope: Scope::new(&module, &Rc::new(locals(tree, node))),
            props_name: props_name.map(str::to_owned),
            aliases,
            props,
            module,
        }
    }

    /// The path of names to a component or helper that this body uses.
    pub(super) fn via_next(&self, name: &str) -> Vec<String> {
        let mut via = self.via.clone();
        via.push(name.to_owned());
        via
    }

    /// The props of a JSX element that have a static value here.
    pub(super) fn static_props(&self, element: NodeId) -> Props {
        let tree = &self.module.tree;
        let mut props = Props::new();
        for attribute in attributes(tree, element) {
            let Some(name) = tree
                .name(*attribute)
                .filter(|_| tree.is(*attribute, Kind::JsxAttribute))
            else {
                continue;
            };
            let value = match tree.one(*attribute, Field::Initializer) {
                None => Some(Prop::Flag(true)),
                Some(value) if tree.is(value, Kind::JsxExpression) => {
                    self.constant_prop(tree.one(value, Field::Expression))
                }
                Some(value) => self.constant_prop(Some(value)),
            };
            if let Some(value) = value {
                props.insert(name.to_owned(), value);
            }
        }
        props
    }

    fn constant_prop(&self, expr: Option<NodeId>) -> Option<Prop> {
        let tree = &self.module.tree;
        let expr = tree.unwrap(expr)?;
        let kind = tree.kind(expr);
        if kind == Kind::TrueKeyword || kind == Kind::FalseKeyword {
            return Some(Prop::Flag(kind == Kind::TrueKeyword));
        }
        self.graph.literal(&self.scope, Some(expr)).map(Prop::Text)
    }

    /// The static value of a prop of this component that the expression reads.
    pub(super) fn prop(&self, expr: Option<NodeId>) -> Option<&Prop> {
        if self.props.is_empty() {
            return None;
        }
        let tree = &self.module.tree;
        let expr = tree.unwrap(expr)?;
        if let Some(property) = tree
            .identifier(expr)
            .and_then(|name| self.aliases.get(name))
        {
            return self.props.get(property);
        }
        let (object, property) = tree.property_of_name(expr)?;
        (self.props_name.as_deref() == Some(object)).then(|| self.props.get(property))?
    }

    fn value(&self, expr: Option<NodeId>) -> Option<Prop> {
        let tree = &self.module.tree;
        let expr = tree.unwrap(expr)?;
        let kind = tree.kind(expr);
        if kind == Kind::TrueKeyword || kind == Kind::FalseKeyword {
            return Some(Prop::Flag(kind == Kind::TrueKeyword));
        }
        match self.prop(Some(expr)) {
            Some(prop) => Some(prop.clone()),
            None => self.constant_prop(Some(expr)),
        }
    }

    /// Whether the static props decide a condition. Chains of `&&`, `||` and `!` take no stack.
    fn decide(&self, expr: Option<NodeId>) -> Option<bool> {
        if self.props.is_empty() {
            return None;
        }
        let tree = &self.module.tree;
        let mut expr = tree.unwrap(expr)?;
        let mut rest = Vec::new();
        let mut known = loop {
            let operator = tree.binary_operator(expr);
            let (step, next) = match operator {
                Some(Kind::AmpersandAmpersandToken | Kind::BarBarToken) => (
                    (operator, tree.one(expr, Field::Right)),
                    tree.one(expr, Field::Left),
                ),
                None if tree.is(expr, Kind::PrefixUnaryExpression)
                    && tree.operator(expr) == Kind::ExclamationToken =>
                {
                    ((None, None), tree.one(expr, Field::Operand))
                }
                Some(_) | None => break self.decide_leaf(expr, operator),
            };
            rest.push(step);
            match tree.unwrap(next) {
                Some(next) => expr = next,
                None => break None,
            }
        };
        while let Some((operator, right)) = rest.pop() {
            let Some(operator) = operator else {
                known = known.map(|value| !value);
                continue;
            };
            // `false && x` is false and `true || x` is true, whatever `x` is.
            let decisive = operator == Kind::BarBarToken;
            let right = self.decide(right);
            known = if known == Some(decisive) || right == Some(decisive) {
                Some(decisive)
            } else {
                known.and(right)
            };
        }
        known
    }

    fn decide_leaf(&self, expr: NodeId, operator: Option<Kind>) -> Option<bool> {
        let equal = matches!(
            operator,
            Some(Kind::EqualsEqualsEqualsToken | Kind::EqualsEqualsToken)
        );
        let unequal = matches!(
            operator,
            Some(Kind::ExclamationEqualsEqualsToken | Kind::ExclamationEqualsToken)
        );
        if equal || unequal {
            let tree = &self.module.tree;
            let left = self.value(tree.one(expr, Field::Left));
            let right = self.value(tree.one(expr, Field::Right));
            return Some((left? == right?) == equal);
        }
        self.prop(Some(expr)).map(|prop| match prop {
            Prop::Flag(flag) => *flag,
            Prop::Text(text) => !text.is_empty(),
        })
    }

    /// Visit the body in source order without the branches that static props rule out. `visit`
    /// returns whether to look inside a node.
    pub(super) fn scan(&self, mut visit: impl FnMut(NodeId, &Conditions) -> bool) {
        let tree = &self.module.tree;
        let shown = |test| collapse(&tree.source(test), 80);
        let mut open = vec![(self.node, Conditions::default())];
        while let Some((node, conditions)) = open.pop() {
            let is_and = tree.binary_operator(node) == Some(Kind::AmpersandAmpersandToken);
            let fields = if tree.is(node, Kind::IfStatement) {
                (
                    Field::Expression,
                    Field::ThenStatement,
                    Field::ElseStatement,
                )
            } else if tree.is(node, Kind::ConditionalExpression) {
                (Field::Condition, Field::WhenTrue, Field::WhenFalse)
            } else if is_and {
                (Field::Left, Field::Right, Field::Left)
            } else {
                if visit(node, &conditions) {
                    let children = tree.children(node).iter().rev();
                    open.extend(children.map(|child| (*child, conditions.clone())));
                }
                continue;
            };
            let Some(test) = tree.one(node, fields.0) else {
                continue;
            };
            let when_true = tree.one(node, fields.1);
            let when_false = tree.one(node, fields.2).filter(|_| !is_and);
            match self.decide(Some(test)) {
                Some(true) => open.extend(when_true.map(|next| (next, conditions))),
                Some(false) => open.extend(when_false.map(|next| (next, conditions))),
                None => {
                    let test_text = shown(test);
                    let not_text = not(&test_text);
                    open.extend(when_false.map(|next| (next, with(&conditions, not_text))));
                    open.extend(when_true.map(|next| (next, with(&conditions, test_text))));
                    if is_and {
                        open.push((test, conditions));
                    }
                }
            }
        }
    }
}
