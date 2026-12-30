//! Syntax for route discovery from the project's official TypeScript. Vite 7 has no parser.
//! The compiler's own nodes get the names and fields of their ESTree equivalents, which is what
//! the parser of Vite 8 answers.
use crate::{
    typescript::{self, At, Fields, Syntax},
    vite_routes::{Parsed, Source},
};
use serde_json::{Value, json};
use std::path::Path;

const FIELDS: Fields = &[
    (&["ArrayLiteralExpression", "NamedImports"], &["elements"]),
    (
        &[
            "AsExpression",
            "ComputedPropertyName",
            "JsxExpression",
            "ParenthesizedExpression",
            "SatisfiesExpression",
        ],
        &["expression"],
    ),
    (&["CallExpression"], &["expression", "arguments"]),
    (
        &["ElementAccessExpression", "PropertyAccessExpression"],
        &["expression"],
    ),
    (
        &[
            "Identifier",
            "NoSubstitutionTemplateLiteral",
            "StringLiteral",
            "TemplateHead",
            "TemplateMiddle",
            "TemplateTail",
        ],
        &["text"],
    ),
    (&["ImportClause"], &["namedBindings"]),
    (&["ImportDeclaration"], &["importClause", "moduleSpecifier"]),
    (&["ImportSpecifier"], &["propertyName", "name"]),
    (
        &["JsxAttribute", "PropertyAssignment", "VariableDeclaration"],
        &["name", "initializer"],
    ),
    (
        &["JsxAttributes", "ObjectLiteralExpression"],
        &["properties"],
    ),
    (&["JsxElement"], &["openingElement", "children"]),
    (
        &["JsxOpeningElement", "JsxSelfClosingElement"],
        &["tagName", "attributes"],
    ),
    (&["ShorthandPropertyAssignment"], &["name"]),
    (&["SourceFile"], &["statements"]),
    (&["TemplateExpression"], &["head", "templateSpans"]),
    (&["TemplateSpan"], &["expression", "literal"]),
    (&["VariableDeclarationList"], &["declarations", "flags"]),
    (&["VariableStatement"], &["declarationList"]),
];

/// Parses the sources of an app inside `root`.
pub(crate) fn parse(app: &Path, root: &Path, sources: &[Source]) -> Result<Vec<Parsed>, String> {
    let compiler = typescript::select(app, root)?;
    typescript::parsing(&compiler, FIELDS, |parser| {
        let mut files = Vec::with_capacity(sources.len());
        for source in sources {
            let extension = Path::new(&source.file).extension();
            let extension = extension.and_then(|e| e.to_str()).unwrap_or("ts");
            let bytes = std::fs::read(&source.path)
                .map_err(|e| format!("{}: {e}", source.path.display()))?;
            let syntax = parser.parse(extension, &String::from_utf8_lossy(&bytes))?;
            files.push(estree(&syntax, source.nodes));
        }
        Ok(files)
    })
}

fn estree(syntax: &Syntax, nodes: bool) -> Parsed {
    if syntax.invalid || !nodes {
        return Parsed {
            invalid: syntax.invalid,
            ..Parsed::default()
        };
    }
    let body = syntax.root().into_iter();
    let body = body.flat_map(|root| root.list("statements"));
    Parsed {
        invalid: false,
        body: body.map(|statement| statement.index()).collect(),
        nodes: syntax
            .nodes()
            .map(|node| match fields(node) {
                Value::Object(fields) => fields,
                _ => serde_json::Map::new(),
            })
            .collect(),
    }
}

fn link(node: Option<At>) -> Value {
    json!(node.map(|node| node.index()))
}

fn links<'t>(nodes: impl Iterator<Item = At<'t>>) -> Value {
    nodes.map(|node| json!(node.index())).collect()
}

/// The fields of the ESTree node, with nodes as links. A node without an equivalent has none.
fn fields(node: At) -> Value {
    let own = |field: &str| link(node.get(field));
    let list = |field: &str| links(node.list(field));
    let attributes = || {
        let attributes = node.get("attributes").into_iter();
        links(attributes.flat_map(|attributes| attributes.list("properties")))
    };
    match node.kind() {
        "ImportDeclaration" => {
            let clause = node.get("importClause");
            let names = clause.and_then(|clause| clause.get("namedBindings"));
            json!({
                "type": "ImportDeclaration",
                "specifiers": links(names.into_iter().flat_map(|names| names.list("elements"))),
                "source": own("moduleSpecifier"),
            })
        }
        "ImportSpecifier" => json!({
            "type": "ImportSpecifier",
            "imported": link(node.get("propertyName").or_else(|| node.get("name"))),
            "local": own("name"),
        }),
        "VariableStatement" => {
            let list = node.get("declarationList");
            json!({
                "type": "VariableDeclaration",
                "kind": if list.is_some_and(|list| list.flagged("Const")) { "const" } else { "" },
                "declarations": links(list.into_iter().flat_map(|list| list.list("declarations"))),
            })
        }
        "VariableDeclaration" => json!({
            "type": "VariableDeclarator", "id": own("name"), "init": own("initializer"),
        }),
        "CallExpression" => json!({
            "type": "CallExpression", "callee": own("expression"), "arguments": list("arguments"),
        }),
        "Identifier" => json!({"type": "Identifier", "name": node.text()}),
        "StringLiteral" | "NoSubstitutionTemplateLiteral" => {
            json!({"type": "Literal", "value": node.text()})
        }
        literal @ ("TrueKeyword" | "FalseKeyword") => {
            json!({"type": "Literal", "value": literal == "TrueKeyword"})
        }
        "ArrayLiteralExpression" => {
            json!({"type": "ArrayExpression", "elements": list("elements")})
        }
        "ObjectLiteralExpression" => {
            json!({"type": "ObjectExpression", "properties": list("properties")})
        }
        "PropertyAssignment" => {
            let name = node.get("name");
            let computed = name.filter(|name| name.is("ComputedPropertyName"));
            json!({
                "type": "Property",
                "computed": computed.is_some(),
                "key": link(computed.map_or(name, |name| name.get("expression"))),
                "value": own("initializer"),
            })
        }
        "ShorthandPropertyAssignment" => json!({
            "type": "Property", "computed": false, "key": own("name"), "value": own("name"),
        }),
        kind @ ("ElementAccessExpression" | "PropertyAccessExpression") => json!({
            "type": "MemberExpression",
            "computed": kind == "ElementAccessExpression",
            "object": own("expression"),
        }),
        "TemplateExpression" => {
            let spans = |field: &'static str| {
                node.list("templateSpans")
                    .filter_map(move |span| span.get(field))
            };
            json!({
                "type": "TemplateLiteral",
                "quasis": links(node.get("head").into_iter().chain(spans("literal"))),
                "expressions": links(spans("expression")),
            })
        }
        // A template part is its own `value`.
        "TemplateHead" | "TemplateMiddle" | "TemplateTail" => {
            json!({"value": node.index(), "cooked": node.text()})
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
            "children": list("children"),
        }),
        "JsxOpeningElement" => json!({"name": own("tagName"), "attributes": attributes()}),
        // A self-closing element is its own opening element.
        "JsxSelfClosingElement" => json!({
            "type": "JSXElement",
            "openingElement": node.index(),
            "name": own("tagName"),
            "attributes": attributes(),
        }),
        "JsxAttribute" => json!({
            "type": "JSXAttribute", "name": own("name"), "value": own("initializer"),
        }),
        _ => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vite_routes::{Toolchain, discover};
    use std::fs;

    const SOURCE: &str = r#"import { createBrowserRouter as router, Navigate, Route } from "react-router";
const tabs = { a: "one", ["b"]: "two" } as const;
const views = { a: "one", b: "two" } satisfies object;
const app = { main: router([{ path: ("/property"), Component: Page }, , { path: "/old", element: <Navigate to="../new"/> }]) };
const link = `/lib/${id}/${views[tab]}`, computed = `/no/${tabs[tab]}`;
export const View = () => <Shell nav={<Route path="/attribute" element={<Page/>}/>}>
  <Route path="/lib/*" element={page}/><Route path={`/group`}><Route index={true}/><Route path={"leaf" as string} element={page}/></Route>
</Shell>;
"#;

    /// Vite 8 finds a route anywhere in the syntax. So does the compiler for Vite 7.
    #[test]
    fn a_vite_without_a_parser_gets_the_routes_from_the_compiler() {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        if !workspace
            .join("node_modules/typescript/package.json")
            .is_file()
        {
            return;
        }
        let temp = tempfile::tempdir_in(workspace).expect("project");
        let root = temp.path().canonicalize().expect("root");
        let write = |file: &str, text: &str| {
            let path = root.join(file);
            fs::create_dir_all(path.parent().expect("folder")).expect("folder");
            fs::write(path, text).expect("file");
        };
        write("package.json", "{}");
        write("dui.json", r#"{"routeParams":{"id":"4"}}"#);
        write("app.tsx", SOURCE);
        write("broken.ts", r#"import "react-router"; const = 1"#);
        write("node_modules/vite/package.json", r#"{"main":"index.js"}"#);
        write("node_modules/vite/index.js", "");
        let work = tempfile::tempdir().expect("work");
        fs::write(
            work.path().join("discover.mjs"),
            include_str!(concat!(env!("OUT_DIR"), "/vite/discover.mjs")),
        )
        .expect("binding");
        let tools = Toolchain {
            binding: work.path(),
            vite: &|app| crate::vite_package::find(app).map(|vite| vite.manifest),
            typescript: &|app, sources| parse(app, &root, sources),
        };
        let found = discover(&root, &tools).expect("routes");
        let discovery = &found["screenDiscovery"];
        let sources = discovery["sources"].as_object().expect("sources");
        assert_eq!(
            sources.keys().collect::<Vec<_>>(),
            [
                "/attribute",
                "/group",
                "/group/leaf",
                "/lib/4/one",
                "/lib/4/two",
                "/property"
            ]
        );
        assert_eq!(discovery["redirects"]["/old"]["to"], "/new");
        assert_eq!(discovery["parseFailures"], json!(["broken.ts"]));
    }
}
