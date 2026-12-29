//! Syntax nodes from the project's parser, in the order in which a visitor enters them.
//! Vite 8 answers with ESTree nodes. The official TypeScript compiler, used for Vite 7, answers
//! with its own nodes, which are renamed to the same ESTree fields here.
use serde::Deserialize;
use serde_json::{Map, Value, json};

/// A node is a set of fields. A number refers to another node by its index.
type Fields = Map<String, Value>;

#[derive(Deserialize)]
pub(super) struct Parsed {
    pub(super) invalid: bool,
    #[serde(default)]
    typescript: bool,
    #[serde(default)]
    body: Vec<usize>,
    #[serde(default)]
    nodes: Vec<Fields>,
}

/// The TypeScript nodes that matter and the fields to read from each, in visit order. Any other
/// node answers with its children.
pub(super) fn typescript_fields() -> Value {
    json!({
        "ArrayLiteralExpression": ["elements"],
        "AsExpression": ["expression"],
        "CallExpression": ["expression", "arguments"],
        "ComputedPropertyName": ["expression"],
        "ElementAccessExpression": ["expression", "argumentExpression"],
        "FalseKeyword": [],
        "Identifier": ["text"],
        "ImportClause": ["namedBindings"],
        "ImportDeclaration": ["importClause", "moduleSpecifier"],
        "ImportSpecifier": ["propertyName", "name"],
        "JsxAttribute": ["name", "initializer"],
        "JsxAttributes": ["properties"],
        "JsxElement": ["openingElement", "children"],
        "JsxExpression": ["expression"],
        "JsxOpeningElement": ["tagName", "attributes"],
        "JsxSelfClosingElement": ["tagName", "attributes"],
        "NamedImports": ["elements"],
        "NoSubstitutionTemplateLiteral": ["text"],
        "ObjectLiteralExpression": ["properties"],
        "ParenthesizedExpression": ["expression"],
        "PropertyAccessExpression": ["expression", "name"],
        "PropertyAssignment": ["name", "initializer"],
        "SatisfiesExpression": ["expression"],
        "ShorthandPropertyAssignment": ["name"],
        "StringLiteral": ["text"],
        "TemplateExpression": ["head", "templateSpans"],
        "TemplateHead": ["text"],
        "TemplateMiddle": ["text"],
        "TemplateSpan": ["expression", "literal"],
        "TemplateTail": ["text"],
        "TrueKeyword": [],
        "VariableDeclaration": ["name", "initializer"],
        "VariableDeclarationList": ["declarations"],
        "VariableStatement": ["declarationList"],
    })
}

pub(super) struct Tree {
    body: Vec<usize>,
    nodes: Vec<Fields>,
    unvisited: Vec<bool>,
}

#[derive(Clone, Copy)]
pub(super) struct Node<'a> {
    tree: &'a Tree,
    pub(super) id: usize,
}

impl Tree {
    pub(super) fn new(parsed: Parsed) -> Self {
        let Parsed {
            typescript,
            body,
            nodes,
            invalid: _,
        } = parsed;
        if !typescript {
            return Self {
                body,
                unvisited: vec![false; nodes.len()],
                nodes,
            };
        }
        Self {
            body,
            unvisited: unvisited(&nodes),
            nodes: (0..nodes.len()).map(|id| estree(&nodes, id)).collect(),
        }
    }

    pub(super) fn body(&self) -> impl Iterator<Item = Node<'_>> {
        self.body.iter().filter_map(|id| self.node(*id))
    }

    /// Every node in the order in which a visitor enters it.
    pub(super) fn visit(&self) -> impl Iterator<Item = Node<'_>> {
        (0..self.nodes.len())
            .filter(|id| !self.unvisited[*id])
            .map(|id| Node { tree: self, id })
    }

    fn node(&self, id: usize) -> Option<Node<'_>> {
        (id < self.nodes.len()).then_some(Node { tree: self, id })
    }
}

impl<'a> Node<'a> {
    fn field(self, name: &str) -> Option<&'a Value> {
        self.tree.nodes[self.id].get(name)
    }

    fn link(self, value: &Value) -> Option<Self> {
        self.tree.node(usize::try_from(value.as_u64()?).ok()?)
    }

    pub(super) fn kind(self) -> &'a str {
        self.text("type").unwrap_or_default()
    }

    pub(super) fn text(self, name: &str) -> Option<&'a str> {
        self.field(name)?.as_str()
    }

    pub(super) fn is(self, name: &str) -> bool {
        self.field(name) == Some(&Value::Bool(true))
    }

    pub(super) fn child(self, name: &str) -> Option<Self> {
        self.link(self.field(name)?)
    }

    /// The nodes of a list. An array hole is `None`. A missing list is empty.
    pub(super) fn list(self, name: &str) -> Vec<Option<Self>> {
        let list = self.field(name).and_then(Value::as_array);
        list.into_iter().flatten().map(|v| self.link(v)).collect()
    }

    /// The text of one fixed part of a template literal.
    pub(super) fn cooked(self) -> Option<&'a str> {
        self.child("value")?.text("cooked")
    }
}

/// The compiler path has never looked for routes inside property and attribute values. Vite 8's
/// visitor does. Kept until both are meant to agree.
fn unvisited(nodes: &[Fields]) -> Vec<bool> {
    let mut out = vec![false; nodes.len()];
    for (id, node) in nodes.iter().enumerate() {
        let kind = node.get("kind").and_then(Value::as_str);
        let holds_value = matches!(kind, Some("PropertyAssignment" | "JsxAttribute"));
        for (name, value) in node {
            let list = value
                .as_array()
                .map_or(std::slice::from_ref(value), Vec::as_slice);
            for child in list.iter().filter_map(Value::as_u64) {
                if let Some(slot) = usize::try_from(child)
                    .ok()
                    .and_then(|c| out.get(c).map(|_| c))
                {
                    out[slot] = out[id] || (holds_value && name == "initializer");
                }
            }
        }
    }
    out
}

/// One compiler node with the names and fields of its ESTree equivalent.
fn estree(nodes: &[Fields], id: usize) -> Fields {
    let get = |id: &Value, name: &str| -> Value {
        id.as_u64()
            .and_then(|id| nodes.get(usize::try_from(id).ok()?))
            .and_then(|node| node.get(name))
            .cloned()
            .unwrap_or_default()
    };
    let this = json!(id);
    let own = |name: &str| get(&this, name);
    let each = |list: &Value, name: &str| -> Vec<Value> {
        let list = list.as_array().into_iter().flatten();
        list.map(|item| get(item, name)).collect()
    };
    let kind = own("kind");
    let node = match kind.as_str().unwrap_or_default() {
        "ImportDeclaration" => json!({
            "type": "ImportDeclaration",
            "specifiers": get(&get(&own("importClause"), "namedBindings"), "elements"),
            "source": own("moduleSpecifier"),
        }),
        "ImportSpecifier" => {
            let imported = own("propertyName");
            json!({
                "type": "ImportSpecifier",
                "imported": if imported.is_null() { own("name") } else { imported },
                "local": own("name"),
            })
        }
        "VariableStatement" => {
            let list = own("declarationList");
            json!({
                "type": "VariableDeclaration",
                "kind": if get(&list, "const") == true { "const" } else { "" },
                "declarations": get(&list, "declarations"),
            })
        }
        "VariableDeclaration" => json!({
            "type": "VariableDeclarator", "id": own("name"), "init": own("initializer"),
        }),
        "CallExpression" => json!({
            "type": "CallExpression", "callee": own("expression"), "arguments": own("arguments"),
        }),
        "Identifier" => json!({"type": "Identifier", "name": own("text")}),
        "StringLiteral" | "NoSubstitutionTemplateLiteral" => {
            json!({"type": "Literal", "value": own("text")})
        }
        literal @ ("TrueKeyword" | "FalseKeyword") => {
            json!({"type": "Literal", "value": literal == "TrueKeyword"})
        }
        "ArrayLiteralExpression" => {
            json!({"type": "ArrayExpression", "elements": own("elements")})
        }
        "ObjectLiteralExpression" => {
            json!({"type": "ObjectExpression", "properties": own("properties")})
        }
        "PropertyAssignment" => {
            let name = own("name");
            let computed = get(&name, "kind") == "ComputedPropertyName";
            json!({
                "type": "Property",
                "computed": computed,
                "key": if computed { get(&name, "expression") } else { name },
                "value": own("initializer"),
            })
        }
        "ShorthandPropertyAssignment" => json!({
            "type": "Property", "computed": false, "key": own("name"), "value": own("name"),
        }),
        "ElementAccessExpression" => json!({
            "type": "MemberExpression", "computed": true, "object": own("expression"),
        }),
        "PropertyAccessExpression" => json!({
            "type": "MemberExpression", "computed": false, "object": own("expression"),
        }),
        "TemplateExpression" => {
            let spans = own("templateSpans");
            let mut quasis = vec![own("head")];
            quasis.extend(each(&spans, "literal"));
            json!({
                "type": "TemplateLiteral",
                "quasis": quasis,
                "expressions": each(&spans, "expression"),
            })
        }
        // A template part is its own `value`.
        "TemplateHead" | "TemplateMiddle" | "TemplateTail" => {
            json!({"value": this, "cooked": own("text")})
        }
        "AsExpression" => json!({"type": "TSAsExpression", "expression": own("expression")}),
        "SatisfiesExpression" => {
            json!({"type": "TSSatisfiesExpression", "expression": own("expression")})
        }
        "ParenthesizedExpression" => {
            json!({"type": "ParenthesizedExpression", "expression": own("expression")})
        }
        "JsxExpression" => {
            json!({"type": "JSXExpressionContainer", "expression": own("expression")})
        }
        "JsxElement" => json!({
            "type": "JSXElement",
            "openingElement": own("openingElement"),
            "children": own("children"),
        }),
        "JsxOpeningElement" => json!({
            "name": own("tagName"), "attributes": get(&own("attributes"), "properties"),
        }),
        // A self-closing element is its own opening element.
        "JsxSelfClosingElement" => json!({
            "type": "JSXElement",
            "openingElement": this,
            "name": own("tagName"),
            "attributes": get(&own("attributes"), "properties"),
        }),
        "JsxAttribute" => json!({
            "type": "JSXAttribute", "name": own("name"), "value": own("initializer"),
        }),
        _ => Value::Null,
    };
    match node {
        Value::Object(fields) => fields,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Fields::new()
        }
    }
}
