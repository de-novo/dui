//! Expanding with the declarations of one keyframe in force.

use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

/// The attribute that tells the elements a probe is about from all others.
const ATTRIBUTE: &str = "data-dui-motion";

/// Elements that probe rules match, by expanded id.
#[derive(Clone, Debug, Default)]
pub(crate) struct Marks(BTreeMap<String, BTreeSet<String>>);

impl Marks {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Lets the rules of `token` match the element `id`.
    pub(super) fn add(&mut self, id: &str, token: &str) {
        self.0
            .entry(id.to_owned())
            .or_default()
            .insert(token.to_owned());
    }

    /// The same elements by the ids of another state.
    pub(super) fn renamed(&self, names: &BTreeMap<String, String>) -> Self {
        let marks = self.0.iter();
        Self(
            marks
                .filter_map(|(id, tokens)| Some((names.get(id)?.clone(), tokens.clone())))
                .collect(),
        )
    }

    pub(crate) fn put(&self, node: &mut sm::Node) {
        if let sm::Node::Element(element) = node {
            if let Some(tokens) = self.0.get(&element.id) {
                let tokens: Vec<&str> = tokens.iter().map(String::as_str).collect();
                let value = serde_json::Value::String(tokens.join(" "));
                let props = &mut element.props;
                props.insert(ATTRIBUTE.into(), sm::Expr::Literal { value });
            }
            let shadow = (element.shadow_root.as_mut()).and_then(|root| root.children.as_mut());
            for child in shadow.into_iter().flatten() {
                self.put(child);
            }
        }
        for child in node.children_mut() {
            self.put(child);
        }
    }
}

/// Which box of an element a rule styles.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Side {
    Own,
    Before,
    After,
}

impl Side {
    /// The element and the side of a node id of an expanded screen.
    pub(super) fn split(id: &str) -> (&str, Side) {
        if let Some(owner) = id.strip_suffix("::before") {
            return (owner, Side::Before);
        }
        if let Some(owner) = id.strip_suffix("::after") {
            return (owner, Side::After);
        }
        (id, Side::Own)
    }

    fn pseudo_element(self) -> Option<&'static str> {
        match self {
            Side::Own => None,
            Side::Before => Some("before"),
            Side::After => Some("after"),
        }
    }
}

/// Declarations for one side of the marked elements.
pub(super) struct Rule {
    pub token: String,
    pub side: Side,
    pub declarations: Vec<sm::BuiltCssDeclaration>,
}

/// `model` with the rules in force at the place of the animation origin: above every normal
/// declaration and below every important one. That is where an important declaration of the
/// lowest specificity, order and layer stands.
pub(super) fn with_rules(model: &sm::SourceModel, rules: Vec<Rule>) -> sm::SourceModel {
    let mut model = model.clone();
    let Some(table) = &mut model.built_css_cascade else {
        return model;
    };
    let mut ids = Vec::new();
    for (index, rule) in rules.into_iter().enumerate() {
        let id = format!("motion-{index:04}");
        ids.push(id.clone());
        table.rules.insert(index, built_rule(id, rule));
    }
    for set in &mut table.candidate_sets {
        set.rule_ids.extend(ids.iter().cloned());
    }
    model
}

fn built_rule(id: String, rule: Rule) -> sm::BuiltCssRule {
    let pseudo = rule.side.pseudo_element();
    let compound = sm::CssSelectorCompound {
        attributes: vec![sm::CssAttributeSelector {
            name: ATTRIBUTE.into(),
            operator: Some(sm::CssAttributeOperator::Includes),
            value: Some(rule.token.clone()),
            case_insensitive: false,
        }],
        pseudo_classes: pseudo
            .map(|name| sm::CssPseudoClass {
                name: name.into(),
                argument: None,
                element: true,
                selectors: Vec::new(),
            })
            .into_iter()
            .collect(),
        ..sm::CssSelectorCompound::default()
    };
    let suffix = pseudo.map(|name| format!("::{name}")).unwrap_or_default();
    let declarations = rule
        .declarations
        .into_iter()
        .map(|declaration| sm::BuiltCssDeclaration {
            important: true,
            ..declaration
        });
    sm::BuiltCssRule {
        id,
        selector: format!("[{ATTRIBUTE}~=\"{}\"]{suffix}", rule.token),
        selector_ast: sm::CssSelectorAst {
            compounds: vec![compound],
            combinators: Vec::new(),
            relative_combinator: None,
            parse_error: false,
        },
        specificity: [0, 0, 0],
        layer: None,
        source_order: 0,
        important: true,
        when: Vec::new(),
        containers: Vec::new(),
        match_limits: Vec::new(),
        declarations: declarations.collect(),
    }
}
