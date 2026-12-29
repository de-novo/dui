//! Walks the program of a project and records what the rules can use. The compiler answers every
//! question about a name or a type.
use super::{
    controls::{LITERALS, attributes},
    host::{Arg, Handle, Host, Step, error},
    responses, shapes,
    syntax::{At, Tree, relative},
};
use crate::Reply;
use serde_json::{Map, Value, json};
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    path::Path,
};

const FIELD_LIMIT: usize = 32;

/// An object without the entries that have no value.
pub(super) fn row<const N: usize>(entries: [(&str, Option<Value>); N]) -> Value {
    let entries = entries.into_iter();
    let entries = entries.filter_map(|(key, value)| Some((key.to_owned(), value?)));
    Value::Object(entries.collect())
}

/// One file under inspection.
pub(super) struct Scan<'h> {
    pub host: &'h Host,
    pub root: &'h Path,
    symbols: RefCell<HashMap<u64, Option<Handle>>>,
}

/// What the extractor looks for.
struct Search<'r> {
    rules: &'r [Value],
    controls: Vec<&'r str>,
    attributes: BTreeSet<&'static str>,
}

impl Scan<'_> {
    fn symbol_at(&self, node: At<'_>) -> Step<Option<Handle>> {
        self.host
            .checker("getSymbolAtLocation", &[Arg::Ref(node.id())])
    }
    /// The symbol of a name. An import leads to what it imports.
    pub fn symbol(&self, node: At<'_>) -> Step<Option<Handle>> {
        if let Some(known) = self.symbols.borrow().get(&node.id()) {
            return Ok(known.clone());
        }
        let found = self.host.symbols(&[node.id()])?.pop().flatten();
        self.symbols.borrow_mut().insert(node.id(), found.clone());
        Ok(found)
    }
    /// Asks for every name that the rules look at in one request. A request for each is slow.
    fn prepare(&self, tree: &Tree) -> Step<()> {
        let names = tree.nodes(&self.host.enums).flat_map(|node| {
            let called = match node.kind() {
                "CallExpression" => node.get("expression"),
                "JsxOpeningElement" | "JsxSelfClosingElement" => node.get("tagName"),
                _ => None,
            };
            let last = called.map(|called| called.get("name").unwrap_or(called));
            let whole = called.filter(|_| !node.is("CallExpression"));
            let module = node.get("moduleSpecifier");
            let module = module.filter(|module| module.is("StringLiteral"));
            [last, whole, module]
        });
        let names: BTreeSet<u64> = names.flatten().map(|name| name.id()).collect();
        let names = Vec::from_iter(names);
        let found = self.host.symbols(&names)?;
        self.symbols
            .borrow_mut()
            .extend(names.into_iter().zip(found));
        Ok(())
    }
    /// The symbol of the last name in an expression such as `React.useState`.
    pub fn named(&self, node: At<'_>) -> Step<Option<Handle>> {
        self.symbol(node.get("name").unwrap_or(node))
    }
    /// Where the same file declares a name.
    pub fn binding(&self, node: At<'_>) -> Step<Value> {
        let mut symbol = self.symbol_at(node)?;
        let shorthand = node
            .parent()
            .filter(|parent| parent.is("ShorthandPropertyAssignment"))
            .filter(|parent| {
                parent
                    .get("name")
                    .is_some_and(|name| name.id() == node.id())
            });
        if let Some(parent) = shorthand {
            let method = "getShorthandAssignmentValueSymbol";
            symbol = self
                .host
                .checker(method, &[Arg::Ref(parent.id())])?
                .or(symbol);
        }
        let declaration = symbol.and_then(|symbol| symbol.value_declaration);
        let found = self.host.declaration(declaration.as_deref())?;
        let found = found.filter(|found| found.file == node.file());
        Ok(json!(found.map(|found| found.start)))
    }
    /// The value of a literal.
    pub fn literal(&self, node: At<'_>) -> Step<Option<Value>> {
        Ok(match node.kind() {
            "TrueKeyword" => Some(true.into()),
            "FalseKeyword" => Some(false.into()),
            "NullKeyword" => Some(Value::Null),
            _ => {
                let ty = self.host.type_at(node.id())?;
                let mut shape = shapes::shape(self.host, ty.as_ref(), 0)?;
                (shape["kind"] == "literal").then(|| shape["value"].take())
            }
        })
    }

    fn condition(&self, node: At<'_>) -> Step<Option<Value>> {
        if node.is("Identifier") {
            return Ok(Some(json!({"identifier":self.binding(node)?})));
        }
        let (Some(left), Some(right)) = (node.get("left"), node.get("right")) else {
            return Ok(None);
        };
        if !node.is("BinaryExpression") || !left.is("Identifier") {
            return Ok(None);
        }
        let literal = LITERALS.contains(&right.kind());
        let binding = self.binding(left)?;
        let shape = if literal {
            let ty = self.host.type_at(right.id())?;
            Some(shapes::shape(self.host, ty.as_ref(), 0)?)
        } else {
            None
        };
        Ok(Some(row([
            ("left", Some(binding)),
            (
                "operator",
                node.get("operatorToken").map(|token| token.listed().into()),
            ),
            ("right", literal.then(|| right.kind().into())),
            ("shape", shape),
        ])))
    }

    fn branch(&self, node: At<'_>) -> Step<Option<(String, Value, Value)>> {
        let guard = node.is("BinaryExpression")
            && matches!(node.operator(), "AmpersandAmpersandToken" | "BarBarToken")
            && node
                .parent()
                .is_some_and(|parent| parent.is("JsxExpression"));
        let test = match node.kind() {
            "IfStatement" => node.get("expression"),
            "ConditionalExpression" => node.get("condition"),
            _ if guard => node.get("left"),
            _ => None,
        };
        let Some(test) = test else {
            return Ok(None);
        };
        let span = |field: &str| node.get(field).map(|part| part.span());
        let text = |field: &str| node.get(field).and_then(rendered_text).map(Value::from);
        let token = node.get("operatorToken").filter(|_| guard);
        let site = row([
            ("test", self.condition(test)?),
            ("operator", token.map(|token| token.listed().into())),
            ("right", span("right")),
            ("rightText", text("right")),
            ("thenStatement", span("thenStatement")),
            ("elseStatement", span("elseStatement")),
            ("yes", span("whenTrue")),
            ("yesText", text("whenTrue")),
            ("no", span("whenFalse")),
            ("noText", text("whenFalse")),
        ]);
        Ok(Some((test.code(), test.span(), site)))
    }

    /// `params.get("name")` and `params.has("name")` of an address.
    fn parameter(&self, call: At<'_>) -> Step<Option<Value>> {
        let Some(access) = call.get("expression") else {
            return Ok(None);
        };
        let method = access.get("name").and_then(|name| name.text());
        let (Some(method @ ("get" | "has")), true) =
            (method, access.is("PropertyAccessExpression"))
        else {
            return Ok(None);
        };
        let key = call.list("arguments").next();
        let key = key
            .filter(|key| key.is("StringLiteral"))
            .and_then(|key| key.text());
        let (Some(key), Some(object)) =
            (key.filter(|key| !key.is_empty()), access.get("expression"))
        else {
            return Ok(None);
        };
        let owner = self.host.type_at(object.id())?;
        let owner = owner.map(|ty| self.host.on::<Handle>(&ty, "getSymbol"));
        let owner = owner.transpose()?.flatten();
        if owner.and_then(|owner| owner.name).as_deref() != Some("URLSearchParams") {
            return Ok(None);
        }
        let get = method == "get";
        let compared = call.parent().filter(|parent| {
            get && matches!(
                parent.operator(),
                "EqualsEqualsEqualsToken" | "ExclamationEqualsEqualsToken"
            )
        });
        let sides = compared.map(|parent| [parent.get("left"), parent.get("right")]);
        let other = sides.into_iter().flatten().flatten();
        let literal = other
            .filter(|side| side.id() != call.id())
            .find(|side| matches!(side.kind(), "StringLiteral" | "NumericLiteral"));
        let mut holder = call.parent();
        while let Some(node) = holder.filter(|node| {
            matches!(
                node.kind(),
                "AsExpression" | "ParenthesizedExpression" | "NonNullExpression"
            ) || matches!(node.operator(), "QuestionQuestionToken" | "BarBarToken")
        }) {
            holder = node.parent();
        }
        let variable = holder.filter(|node| node.is("VariableDeclaration"));
        let variable = variable.and_then(|node| node.get("name"));
        let typed = literal.or(variable).unwrap_or(call);
        let ty = self.host.type_at(typed.id())?;
        Ok(Some(row([
            ("method", Some(method.into())),
            ("key", Some(key.into())),
            ("comparison", Some(literal.is_some().into())),
            (
                "binding",
                variable.map(|name| self.binding(name)).transpose()?,
            ),
            ("type", self.text(ty.as_ref())?),
            (
                "shape",
                get.then(|| shapes::shape(self.host, ty.as_ref(), 0))
                    .transpose()?,
            ),
        ])))
    }

    fn text(&self, ty: Option<&Handle>) -> Step<Option<Value>> {
        let text = ty.map(|ty| self.host.type_text(ty)).transpose()?;
        Ok(text.flatten().map(Value::from))
    }

    /// `const [value, setValue] = useState(…)`.
    fn slot(&self, call: At<'_>) -> Step<Option<Value>> {
        let declaration = call.parent().filter(|node| node.is("VariableDeclaration"));
        let pattern = declaration.and_then(|node| node.get("name"));
        let element = |at: usize| pattern?.list("elements").nth(at)?.get("name");
        let statement = declaration.and_then(|node| node.parent()?.parent());
        let (Some(name), Some(statement)) = (element(0), statement) else {
            return Ok(None);
        };
        let ty = self.host.type_at(name.id())?;
        let block = statement.parent();
        let owner = block.and_then(|block| block.parent());
        let setter = element(1).filter(|setter| setter.is("Identifier"));
        let block = block.filter(|block| block.is("Block"));
        Ok(Some(row([
            ("variable", Some(statement.is("VariableStatement").into())),
            ("start", Some(statement.start().into())),
            ("end", Some(statement.end().into())),
            ("block", block.map(|block| block.start().into())),
            ("owner", owner.map(|owner| owner.listed().into())),
            ("identifier", Some(name.is("Identifier").into())),
            ("binding", Some(self.binding(name)?)),
            ("setter", setter.map(|setter| setter.code().into())),
            ("name", Some(name.code().into())),
            ("type", self.text(ty.as_ref())?),
            ("shape", Some(shapes::shape(self.host, ty.as_ref(), 0)?)),
            ("count", Some(call.count("arguments").into())),
            (
                "first",
                call.list("arguments").next().map(|first| first.span()),
            ),
        ])))
    }

    fn query(&self, call: At<'_>, symbol: &Handle) -> Step<Value> {
        let ty = self.host.type_at(call.id())?;
        let data = |ty: Handle| {
            let args = [Arg::Ref(ty.id), Arg::Text("data")];
            self.host.checker::<Handle>("getPropertyOfType", &args)
        };
        let shape = match ty.map(data).transpose()?.flatten() {
            Some(data) => {
                let ty = self.host.property_type(&data, call.id())?;
                Some(shapes::shape(self.host, ty.as_ref(), 0)?)
            }
            None => None,
        };
        Ok(row([
            ("symbol", Some(json!(symbol.name))),
            ("shape", shape),
        ]))
    }

    /// The members of what a store, a machine, a form or an address search gives.
    fn fields(&self, call: At<'_>, symbol: &Handle, rule: &Value) -> Step<Value> {
        let host = self.host;
        let search = rule["kind"] == "search";
        let ty = host.type_at(call.id())?;
        let properties = ty.as_ref().map(|ty| host.properties(ty)).transpose()?;
        let properties = properties.filter(|list| list.len() <= FIELD_LIMIT);
        let optional = host.enums.flag("SymbolFlags", "Optional");
        let mut fields = Vec::new();
        for property in properties.unwrap_or_default() {
            let Some(member) = host.property_type(&property, call.id())? else {
                continue;
            };
            if !host.signatures(&member, "Call")?.is_empty() {
                continue;
            }
            fields.push(row([
                ("name", Some(json!(property.name))),
                ("optional", Some((property.flags & optional != 0).into())),
                ("type", self.text(Some(&member))?),
                ("shape", Some(shapes::shape(host, Some(&member), 0)?)),
            ]));
        }
        let variable = call.parent().filter(|node| node.is("VariableDeclaration"));
        let variable = variable.and_then(|node| node.get("name"));
        let variable = variable.filter(|name| name.is("Identifier"));
        let whole = ty.as_ref().filter(|_| !search);
        Ok(row([
            ("rule", Some(rule.clone())),
            ("symbol", Some(json!(symbol.name))),
            ("variable", variable.map(|name| name.code().into())),
            ("type", self.text(whole)?),
            (
                "shape",
                (!search)
                    .then(|| shapes::shape(host, whole, 0))
                    .transpose()?,
            ),
            ("fields", Some(fields.into())),
        ]))
    }

    fn call(&self, call: At<'_>, search: &Search, base: &Base, facts: &mut Vec<Value>) -> Step<()> {
        if let Some(site) = responses::contract(self, call)? {
            facts.push(base.fact("responseObservation", site));
        }
        if let Some(site) = self.parameter(call)? {
            facts.push(base.fact("paramObservation", site));
        }
        let Some(symbol) = call
            .get("expression")
            .map(|f| self.named(f))
            .transpose()?
            .flatten()
        else {
            return Ok(());
        };
        let path = symbol.declared_in().unwrap_or_default();
        if symbol.name.as_deref() == Some("usePrimitive")
            && path.contains("/node_modules/@ui-sdk/react/")
            && let Some(site) = self.instance(call)?
        {
            facts.push(base.fact("instanceObservation", site));
        }
        let rule = search.rules.iter().find(|rule| {
            let paths = rule["paths"].as_array().into_iter().flatten();
            symbol.name.as_deref() == rule["symbol"].as_str()
                && paths
                    .filter_map(Value::as_str)
                    .any(|part| path.contains(part))
        });
        let Some(rule) = rule else {
            return Ok(());
        };
        match rule["kind"].as_str().unwrap_or_default() {
            "primitive" => facts.push(self.primitive(call, base, &rule["package"])?),
            "query" => facts.push(base.fact("queryObservation", self.query(call, &symbol)?)),
            "store" | "machine" | "form" | "search" => {
                facts.push(base.fact("fieldsObservation", self.fields(call, &symbol, rule)?));
            }
            kind => {
                if kind == "slot"
                    && let Some(site) = self.slot(call)?
                {
                    facts.push(base.fact("slotObservation", site));
                    return Ok(());
                }
                let first = call.list("arguments").next();
                let literal = first.filter(|first| first.is("StringLiteral"));
                let site = row([
                    ("rule", Some(rule.clone())),
                    ("symbol", Some(json!(symbol.name))),
                    (
                        "literal",
                        literal.and_then(|node| node.text()).map(Value::from),
                    ),
                ]);
                facts.push(base.fact("callObservation", site));
            }
        }
        Ok(())
    }

    fn element(&self, node: At<'_>, search: &Search) -> Step<Option<Value>> {
        let Some(tag) = node.get("tagName") else {
            return Ok(None);
        };
        let symbol = self.named(tag)?;
        let name = symbol.as_ref().and_then(|symbol| symbol.name.as_deref());
        let requested = name.is_some_and(|name| search.controls.contains(&name));
        let mut observed = Vec::new();
        let attributes = node.get("attributes");
        for attribute in attributes.iter().flat_map(|list| list.list("properties")) {
            let Some(name) = attribute
                .get("name")
                .filter(|_| attribute.is("JsxAttribute"))
            else {
                continue;
            };
            let name = name.code();
            if !search.attributes.contains(name.as_str()) {
                continue;
            }
            let initializer = attribute.get("initializer");
            let braces = initializer.filter(|value| value.is("JsxExpression"));
            let expression = braces.and_then(|braces| braces.get("expression"));
            let value = if braces.is_some() {
                expression
            } else {
                initializer
            };
            let inner = value.and_then(|value| value.inside(&["ParenthesizedExpression"]));
            let syntax = inner.map(|inner| inner.kind());
            let syntax = syntax.filter(|kind| LITERALS.contains(kind));
            let typed = value.filter(|_| requested || (expression.is_some() && syntax.is_none()));
            let ty = typed
                .map(|value| self.host.type_at(value.id()))
                .transpose()?;
            let ty = ty.flatten();
            let shape = ty.as_ref().map(|ty| shapes::shape(self.host, Some(ty), 0));
            let literal = value.filter(|value| value.is("StringLiteral"));
            observed.push(row([
                ("name", Some(name.into())),
                ("expr", expression.map(|expression| expression.span())),
                ("syntax", syntax.map(Value::from)),
                (
                    "literal",
                    literal.and_then(|value| value.text()).map(Value::from),
                ),
                ("type", self.text(ty.as_ref())?),
                ("shape", shape.transpose()?),
            ]));
        }
        if !requested && observed.is_empty() {
            return Ok(None);
        }
        let path = symbol.as_ref().and_then(Handle::declared_in);
        Ok(Some(row([
            ("tag", Some(tag.code().into())),
            ("tagEnd", Some(tag.end().into())),
            ("symbol", name.map(Value::from)),
            ("declaration", Some(path.unwrap_or_default().into())),
            ("attributes", Some(observed.into())),
        ])))
    }

    /// The facts of one file, and the files that it needs.
    fn file(&self, tree: &Tree, name: &str, search: &Search, found: &mut Found) -> Step<()> {
        self.prepare(tree)?;
        let mut owners: HashMap<u64, String> = HashMap::new();
        for node in tree.nodes(&self.host.enums) {
            let parent = node.parent();
            let named = match node.kind() {
                "FunctionDeclaration" | "MethodDeclaration" => node.get("name"),
                "ArrowFunction" => parent
                    .filter(|parent| parent.is("VariableDeclaration"))
                    .and_then(|parent| parent.get("name")),
                _ => None,
            };
            let outer = parent.and_then(|parent| owners.get(&parent.id()));
            let owner = named.map(|name| name.code()).or_else(|| outer.cloned());
            let owner = owner.unwrap_or_else(|| "(module)".into());
            owners.insert(node.id(), owner.clone());
            let base = Base {
                file: name,
                owner,
                node,
            };
            let mut depends = |path: &str| {
                let target = relative(self.root, path);
                found.dependencies.push(json!([name, path, target]));
            };
            let module = node.get("moduleSpecifier").filter(|module| {
                module.is("StringLiteral")
                    && matches!(node.kind(), "ImportDeclaration" | "ExportDeclaration")
            });
            if let Some(symbol) = module
                .map(|module| self.symbol(module))
                .transpose()?
                .flatten()
                && let Some(path) = symbol.declared_in()
            {
                depends(path);
            }
            if let Some((label, condition, site)) = self.branch(node)? {
                let mut fact = base.fact("branchObservation", site);
                fact["label"] = label.into();
                fact["condition"] = condition;
                found.facts.push(fact);
            }
            match node.kind() {
                "CallExpression" => self.call(node, search, &base, &mut found.facts)?,
                "JsxOpeningElement" | "JsxSelfClosingElement" => {
                    let tag = node.get("tagName").map(|tag| self.symbol(tag));
                    let symbol = tag.transpose()?.flatten().unwrap_or_default();
                    if let Some(path) = symbol.value_declaration.and_then(|value| value.path) {
                        depends(&path);
                        let file = relative(self.root, &path);
                        let site = json!({"symbol":symbol.name,"path":path,"file":file});
                        found.facts.push(base.fact("renderObservation", site));
                    }
                    if let Some(site) = self.element(node, search)? {
                        found.facts.push(base.fact("jsxObservation", site));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// The text of an element that has only text.
fn rendered_text(node: At<'_>) -> Option<String> {
    // Between its opening and closing tag.
    let mut children = node.children();
    let text = children.nth(1).filter(|_| node.is("JsxElement"))?;
    (children.len() == 1 && text.is("JsxText")).then(|| text.code())
}

/// What every fact says about its place.
pub(super) struct Base<'t> {
    file: &'t str,
    owner: String,
    node: At<'t>,
}
impl Base<'_> {
    pub fn fact(&self, kind: &str, site: Value) -> Value {
        json!({
            "file":self.file, "owner":self.owner, "start":self.node.start(),
            "end":self.node.end(), "line":self.node.line(), "kind":kind, "site":site,
        })
    }
}

#[derive(Default)]
struct Found {
    facts: Vec<Value>,
    diagnostics: Vec<Value>,
    dependencies: Vec<Value>,
}

/// Reads the selected files of every scope.
pub(super) fn run(host: &Host, root: &Path, report: &Value) -> Reply {
    let rules = report["rules"].as_array().map(Vec::as_slice);
    let rules = rules.unwrap_or_default();
    let controls = rules.iter().filter(|rule| rule["kind"] == "control");
    let search = Search {
        rules,
        controls: controls
            .filter_map(|rule| rule["symbol"].as_str())
            .collect(),
        attributes: attributes(),
    };
    let (mut found, mut graph) = (Found::default(), Value::Object(Map::new()));
    for scope in report["scopes"].as_array().into_iter().flatten() {
        let config = scope["tsconfig"].as_str().unwrap_or("tsconfig.json");
        let opened = host.open(config)?;
        let config = relative(root, &root.join(config).to_string_lossy());
        let codes = opened.codes.into_iter();
        found
            .diagnostics
            .extend(codes.map(|code| json!({"file":config,"code":code})));
        let files = opened.files.iter();
        let files: Vec<_> = files
            .map(|file| json!([file, relative(root, file)]))
            .collect();
        let files = super::sources::select(scope, &files.into(), &mut graph)?;
        for name in files
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let Some((tree, codes)) = Tree::file(host, name)? else {
                return Err(error(format!("not in compiler project: {name}")));
            };
            let codes = codes
                .into_iter()
                .map(|code| json!({"file":name,"code":code}));
            found.diagnostics.extend(codes);
            let symbols = RefCell::default();
            let scan = Scan {
                host,
                root,
                symbols,
            };
            scan.file(&tree, name, &search, &mut found)?;
        }
    }
    let mut result = json!({
        "compiler":host.compiler, "facts":found.facts,
        "diagnostics":found.diagnostics, "dependencies":found.dependencies,
    });
    super::sources::attach(&mut result, graph)?;
    Ok(result)
}
