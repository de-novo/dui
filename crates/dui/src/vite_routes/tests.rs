use super::{Found, RouteRule, declarations, is_test, manifest, registry, syntax, url_path};
use serde_json::{Value, json};
use std::fs;

const ROUTER: &str = "react-router";

/// Append `value` as linked nodes, the way the binding lists them.
fn put(value: &Value, nodes: &mut Vec<Value>) -> Value {
    match value {
        Value::Object(fields) => {
            let id = nodes.len();
            nodes.push(Value::Null);
            let mut node = json!({});
            for (name, field) in fields {
                node[name] = put(field, nodes);
            }
            nodes[id] = node;
            json!(id)
        }
        Value::Array(items) => items.iter().map(|item| put(item, nodes)).collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
    }
}

fn read(body: &Value, typescript: bool, profile: &Value) -> Found {
    let mut nodes = Vec::new();
    let body = put(body, &mut nodes);
    let parsed = json!({
        "invalid": false, "typescript": typescript, "body": body, "nodes": nodes,
    });
    let tree = syntax::Tree::new(serde_json::from_value(parsed).expect("nodes"));
    let rules = ["createBrowserRouter", "Route"].map(|symbol| RouteRule {
        package: ROUTER.into(),
        symbol: symbol.into(),
    });
    let mut found = Found::default();
    declarations::read(&tree, "app.tsx", &rules, false, profile, &mut found).expect("routes");
    found
}

fn patterns(found: &Found) -> Vec<&str> {
    found.routes.iter().map(|r| r.pattern.as_str()).collect()
}

fn id(name: &str) -> Value {
    json!({"type": "Identifier", "name": name})
}

fn text(value: &str) -> Value {
    json!({"type": "Literal", "value": value})
}

fn object(fields: &[(&str, Value)]) -> Value {
    let property = |(name, value): &(&str, Value)| json!({"type": "Property", "computed": false, "key": id(name), "value": value});
    json!({"type": "ObjectExpression", "properties": fields.iter().map(property).collect::<Value>()})
}

fn array(elements: &[Value]) -> Value {
    json!({"type": "ArrayExpression", "elements": elements})
}

fn import(names: &[&str]) -> Value {
    let specifier =
        |name: &&str| json!({"type": "ImportSpecifier", "imported": id(name), "local": id(name)});
    json!({
        "type": "ImportDeclaration",
        "specifiers": names.iter().map(specifier).collect::<Value>(),
        "source": text(ROUTER),
    })
}

fn router(routes: &Value) -> Value {
    json!({"type": "ExpressionStatement", "expression": {
        "type": "CallExpression", "callee": id("createBrowserRouter"), "arguments": [routes],
    }})
}

#[test]
fn route_objects_become_screens_groups_and_redirects() {
    let navigate = json!({"type": "JSXElement", "openingElement": {
        "name": {"type": "JSXIdentifier", "name": "Navigate"},
        "attributes": [{
            "type": "JSXAttribute",
            "name": {"type": "JSXIdentifier", "name": "to"},
            "value": text("../new/"),
        }],
    }});
    let page = || ("element", id("page"));
    let routes = array(&[
        object(&[
            ("path", text("group")),
            (
                "children",
                array(&[
                    object(&[("index", json!({"type": "Literal", "value": true})), page()]),
                    object(&[("path", text("leaf")), page()]),
                ]),
            ),
        ]),
        Value::Null,
        object(&[("path", text("/old")), ("element", navigate)]),
        object(&[("path", text("far")), page(), ("children", id("elsewhere"))]),
    ]);
    let body = json!([
        import(&["createBrowserRouter", "Navigate"]),
        router(&routes)
    ]);
    let found = read(&body, false, &json!({}));
    assert_eq!(patterns(&found), ["/group", "/group/leaf", "/far"]);
    assert_eq!(found.layouts.keys().collect::<Vec<_>>(), ["/group"]);
    assert_eq!(found.redirects["/old"].to, "/new");
    assert_eq!(found.unresolved.iter().collect::<Vec<_>>(), ["/far/*"]);
}

#[test]
fn a_route_list_that_contains_itself_is_an_error() {
    let list = array(&[object(&[("path", text("a")), ("children", id("list"))])]);
    let body = json!([
        import(&["createBrowserRouter"]),
        {"type": "VariableDeclaration", "kind": "const", "declarations": [
            {"type": "VariableDeclarator", "id": id("list"), "init": list}]},
        router(&id("list")),
    ]);
    let mut nodes = Vec::new();
    let body = put(&body, &mut nodes);
    let parsed = json!({"invalid": false, "body": body, "nodes": nodes});
    let tree = syntax::Tree::new(serde_json::from_value(parsed).expect("nodes"));
    let rules = [RouteRule {
        package: ROUTER.into(),
        symbol: "createBrowserRouter".into(),
    }];
    let mut found = Found::default();
    let error = declarations::read(&tree, "app.tsx", &rules, false, &json!({}), &mut found);
    assert_eq!(error, Err("app.tsx: a route contains itself".into()));
}

#[test]
fn compiler_nodes_read_like_estree_nodes() {
    let id = |name: &str| json!({"kind": "Identifier", "text": name});
    let text = |value: &str| json!({"kind": "StringLiteral", "text": value});
    let route = json!({
        "kind": "JsxSelfClosingElement",
        "tagName": id("Route"),
        "attributes": {"kind": "JsxAttributes", "properties": [
            {"kind": "JsxAttribute", "name": id("path"), "initializer": text("/jsx")}]},
    });
    let table = json!({"kind": "ObjectLiteralExpression", "properties": [
        {"kind": "PropertyAssignment", "name": id("a"), "initializer": text("one")},
        {"kind": "PropertyAssignment", "name": id("b"), "initializer": text("two")}]});
    let link = json!({
        "kind": "TemplateExpression",
        "head": {"kind": "TemplateHead", "text": "/lib/"},
        "templateSpans": [
            {"kind": "TemplateSpan", "expression": id("id"),
             "literal": {"kind": "TemplateMiddle", "text": "/"}},
            {"kind": "TemplateSpan",
             "expression": {"kind": "ElementAccessExpression", "expression": id("tabs"),
                            "argumentExpression": id("tab")},
             "literal": {"kind": "TemplateTail", "text": ""}}],
    });
    let body = json!([
        {"kind": "ImportDeclaration", "moduleSpecifier": text(ROUTER),
         "importClause": {"kind": "ImportClause", "namedBindings": {
            "kind": "NamedImports", "elements": [{"kind": "ImportSpecifier", "name": id("Route")}]}}},
        {"kind": "VariableStatement", "declarationList": {
            "kind": "VariableDeclarationList", "const": true,
            "declarations": [{"kind": "VariableDeclaration", "name": id("tabs"),
                              "initializer": table}]}},
        {"children": [route, link]},
    ]);
    let found = read(&body, true, &json!({"routeParams": {"id": "a b"}}));
    assert_eq!(patterns(&found), ["/jsx"]);
    let urls: Vec<_> = found.candidates.iter().map(|(url, _)| url).collect();
    assert_eq!(urls, ["/lib/a%20b/one", "/lib/a%20b/two"]);
}

#[test]
fn generated_registries_list_the_routes() {
    let app = tempfile::tempdir().expect("app");
    let root = app.path();
    fs::write(
        root.join("routeTree.gen.ts"),
        "interface FileRoutesByTo {\n  '/a': { nested: {\n    '/no': 1\n  } }\n  \"/b/$id\": 1\r\n}\ninterface Other { '/z': 1 }",
    )
    .expect("tree");
    let mut routes = Vec::new();
    let files = ["routeTree.gen.ts".to_owned()];
    assert_eq!(registry::read(root, root, &files, &mut routes), Ok(true));
    let patterns: Vec<_> = routes.iter().map(|r| r.pattern.as_str()).collect();
    assert_eq!(patterns, ["/a", "/b/$id"]);
}

#[test]
fn paths_follow_url_rules() {
    assert!(url_path::is_local("/a/%20b"));
    for path in ["a", "/a b", "/é", "/a//b", "/../a", "/%2e", "/a?b", "/a^b"] {
        assert!(!url_path::is_local(path), "{path}");
    }
    let redirect = |to| url_path::redirect(to, "/a/b");
    assert_eq!(redirect("../c^/").as_deref(), Some("/a/c%5E"));
    assert_eq!(redirect("").as_deref(), Some("/a/b"));
    assert_eq!(redirect("/:id"), None);
    assert_eq!(url_path::join("/", "\u{feff}x "), "/x");
}

#[test]
fn the_manifest_keeps_the_profile_and_explains_the_rest() {
    let dir = tempfile::tempdir().expect("app");
    let root = dir.path();
    let mut found = Found::default();
    for pattern in ["/_group/items/:id", "/shop_/", "/lib/$", "/é"] {
        found.routes.push(super::Route {
            pattern: pattern.into(),
            source: "r.tsx".into(),
        });
    }
    found.candidates.push(("/lib/x/".into(), "l.tsx".into()));
    let profile = json!({
        "routeParams": {"id": "4 2"},
        "routeOptions": {"/shop": {"readySelector": "h1"}},
        "scenarios": [{"path": "/shop"}, {"path": "/shop", "cookies": null}, {"path": "/extra"}],
        "routeSelector": false,
        "localesDir": "./x/../l",
    });
    let config = manifest::assemble(root, root, profile, found, None).expect("manifest");
    assert_eq!(config["path"], "/items/4%202");
    assert_eq!(config["localesDir"], json!(root.join("l")));
    assert_eq!(config["tsconfig"], "tsconfig.json");
    assert!(config.get("routeSelector").is_none() && config.get("linkDefaults").is_none());
    let screens: Vec<_> = config["scenarios"]
        .as_array()
        .expect("scenarios")
        .iter()
        .map(|s| (s["path"].as_str(), s["hasScreenAssertion"].as_bool()))
        .collect();
    assert_eq!(
        screens,
        [
            (Some("/lib/x"), Some(false)),
            (Some("/shop"), Some(true)),
            (Some("/shop"), Some(true)),
            (Some("/extra"), Some(false)),
        ]
    );
    let discovery = &config["screenDiscovery"];
    assert_eq!(discovery["unresolved"], json!(["/lib/$", "/é"]));
    assert_eq!(discovery["sources"]["/extra"], "dui.json");
    assert!(discovery.get("layouts").is_none() && discovery.get("devServer").is_none());
}

#[test]
fn tests_and_stories_are_not_sources() {
    assert!(is_test("src/a.test.tsx") && is_test("a.b.stories.ts"));
    assert!(!is_test("src/test.tsx") && !is_test("test/a.ts"));
}
