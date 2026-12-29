//! The process that holds the project's compiler. Its nodes, symbols and types stay there. This
//! side reads the syntax as rows and calls the checker through handles.
use super::*;
use serde::{Deserialize, de::DeserializeOwned};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, ChildStdout, Stdio},
};

pub(super) type Step<T> = Result<T, (u8, Value)>;

pub(super) fn error(e: impl std::fmt::Display) -> (u8, Value) {
    failure(3, &e.to_string())
}

/// The fields that the extractor reads from each kind of node.
pub(super) const FIELDS: super::parse::Fields = &[
    (
        &[
            "Identifier",
            "PrivateIdentifier",
            "StringLiteral",
            "NumericLiteral",
            "BigIntLiteral",
            "NoSubstitutionTemplateLiteral",
        ],
        &["text"],
    ),
    (
        &["CallExpression", "NewExpression"],
        &["expression", "arguments"],
    ),
    (&["PropertyAccessExpression"], &["expression", "name"]),
    (&["BinaryExpression"], &["left", "operatorToken", "right"]),
    (&["PrefixUnaryExpression"], &["operator", "operand"]),
    (
        &["ConditionalExpression"],
        &["condition", "whenTrue", "whenFalse"],
    ),
    (
        &[
            "ParenthesizedExpression",
            "NonNullExpression",
            "AwaitExpression",
            "ReturnStatement",
            "JsxExpression",
        ],
        &["expression"],
    ),
    (
        &[
            "AsExpression",
            "SatisfiesExpression",
            "TypeAssertionExpression",
        ],
        &["expression", "type"],
    ),
    (
        &["IfStatement"],
        &["expression", "thenStatement", "elseStatement"],
    ),
    (&["Block"], &["statements"]),
    (
        &["ObjectLiteralExpression", "JsxAttributes"],
        &["properties"],
    ),
    (
        &["PropertyAssignment", "JsxAttribute"],
        &["name", "initializer"],
    ),
    (
        &[
            "ShorthandPropertyAssignment",
            "Parameter",
            "BindingElement",
            "JsxNamespacedName",
            "MetaProperty",
        ],
        &["name"],
    ),
    (
        &[
            "ArrowFunction",
            "FunctionExpression",
            "FunctionDeclaration",
            "MethodDeclaration",
        ],
        &["name", "parameters", "type", "body"],
    ),
    (&["VariableDeclaration"], &["name", "type", "initializer"]),
    (
        &["ArrayBindingPattern", "ObjectBindingPattern"],
        &["elements"],
    ),
    (
        &["JsxOpeningElement", "JsxSelfClosingElement"],
        &["tagName", "attributes"],
    ),
    (
        &["ImportDeclaration", "ExportDeclaration"],
        &["moduleSpecifier"],
    ),
];

/// A live object of the compiler: a type, a symbol, a signature or a declaration.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Handle {
    #[serde(rename = "ref")]
    pub id: u64,
    pub flags: u64,
    pub name: Option<String>,
    pub value: Value,
    pub path: Option<String>,
    pub value_declaration: Option<Box<Handle>>,
    pub declarations: Vec<Handle>,
}
impl Handle {
    /// The file of the first declaration.
    pub fn declared_in(&self) -> Option<&str> {
        self.declarations.first()?.path.as_deref()
    }
}

/// Where a declaration is written.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Declaration {
    #[serde(rename = "ref")]
    pub id: u64,
    pub kind: u32,
    pub start: usize,
    pub file: String,
    #[serde(default)]
    pub list_flags: u64,
}

#[derive(Default, Deserialize)]
pub(super) struct Opened {
    pub files: Vec<String>,
    pub codes: Vec<u64>,
}

/// The numbers that this compiler gives to its syntax kinds and flags.
#[derive(Default)]
pub(super) struct Enums {
    table: Value,
    /// The name of each kind, and the name that the enumeration itself answers for its number.
    kinds: BTreeMap<u32, (String, String)>,
}
impl Enums {
    fn new(table: Value) -> Self {
        let rows = table["SyntaxKind"].as_object();
        let mut kinds = BTreeMap::new();
        for (name, value) in rows.into_iter().flatten() {
            let Some(number) = value.as_u64() else {
                continue;
            };
            let number = number as u32;
            let own = table["SyntaxKind"][number.to_string()].as_str();
            let own = own.unwrap_or(name).to_owned();
            let marker = name.starts_with("First") || name.starts_with("Last");
            let entry = kinds.entry(number).or_insert_with(|| (name.clone(), own));
            if !marker {
                entry.0 = name.clone();
            }
        }
        Self { table, kinds }
    }
    pub fn flag(&self, group: &str, name: &str) -> u64 {
        self.table[group][name].as_u64().unwrap_or_default()
    }
    /// The name of a syntax kind. Markers of a range, such as `FirstLiteralToken`, are not used.
    pub fn kind(&self, number: u32) -> &str {
        self.kinds.get(&number).map_or("", |names| &names.0)
    }
    /// The name that `SyntaxKind[number]` gives, which can be a marker.
    pub fn listed(&self, number: u32) -> &str {
        self.kinds.get(&number).map_or("", |names| &names.1)
    }
}

pub(super) enum Arg<'a> {
    Ref(u64),
    Text(&'a str),
    Number(u64),
}

struct Pipes {
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

pub(super) struct Host {
    pipes: RefCell<Pipes>,
    pub enums: Enums,
    pub compiler: Value,
}

impl Host {
    fn start(child: &mut Child) -> Step<Self> {
        let stdin = child.stdin.take().expect("piped compiler stdin");
        let stdout = child.stdout.take().expect("piped compiler stdout");
        let mut pipes = Pipes {
            stdin,
            stdout: BufReader::new(stdout),
        };
        let mut ready: Value = pipes.receive()?;
        Ok(Self {
            enums: Enums::new(ready["enums"].take()),
            compiler: ready["compiler"].take(),
            pipes: RefCell::new(pipes),
        })
    }
    /// Opens a configuration file of the project.
    pub fn open(&self, config: &str) -> Step<Opened> {
        let opened: Option<Opened> = self.ask(&json!({"op":"open","file":config}))?;
        opened.ok_or_else(|| error("the compiler gave no answer"))
    }
    /// Sends a request. An error is what the compiler answered.
    pub fn ask<T: DeserializeOwned>(&self, request: &Value) -> Step<Option<T>> {
        #[derive(Deserialize)]
        #[serde(bound = "T: DeserializeOwned")]
        struct Frame<T> {
            value: Option<T>,
            error: Option<String>,
        }
        let mut pipes = self.pipes.borrow_mut();
        writeln!(pipes.stdin, "{request}").map_err(error)?;
        pipes.stdin.flush().map_err(error)?;
        let frame: Frame<T> = pipes.receive()?;
        frame
            .error
            .map_or(Ok(frame.value), |reason| Err(error(reason)))
    }
    pub fn declaration(&self, handle: Option<&Handle>) -> Step<Option<Declaration>> {
        let Some(handle) = handle else {
            return Ok(None);
        };
        self.ask(&json!({"op":"declaration","on":handle.id}))
    }
    /// What the names at these nodes mean. An import leads to what it imports.
    pub fn symbols(&self, nodes: &[u64]) -> Step<Vec<Option<Handle>>> {
        let found = self.ask(&json!({"op":"symbols","nodes":nodes}))?;
        Ok(found.unwrap_or_default())
    }
    /// The members of a union type.
    pub fn members(&self, ty: &Handle) -> Step<Vec<Handle>> {
        let members: Option<Vec<Handle>> = self.ask(&json!({"op":"members","on":ty.id}))?;
        Ok(members.unwrap_or_default())
    }
    fn method<T: DeserializeOwned>(
        &self,
        on: Value,
        method: &str,
        args: &[Arg],
        optional: bool,
    ) -> Step<Option<T>> {
        let args: Vec<_> = args
            .iter()
            .map(|arg| match arg {
                Arg::Ref(id) => json!({"ref":id}),
                Arg::Text(text) => json!(text),
                Arg::Number(number) => json!(number),
            })
            .collect();
        self.ask(&json!({"op":"call","on":on,"method":method,"args":args,"optional":optional}))
    }
    /// Calls the type checker.
    pub fn checker<T: DeserializeOwned>(&self, method: &str, args: &[Arg]) -> Step<Option<T>> {
        self.method("checker".into(), method, args, false)
    }
    /// Calls a method that not every supported checker has.
    pub fn optional<T: DeserializeOwned>(&self, method: &str, args: &[Arg]) -> Step<Option<T>> {
        self.method("checker".into(), method, args, true)
    }
    /// Calls a method of a live object, if it has that method.
    pub fn on<T: DeserializeOwned>(&self, object: &Handle, method: &str) -> Step<Option<T>> {
        self.method(object.id.into(), method, &[], true)
    }
    /// How many call or construct signatures a type has.
    pub fn signatures(&self, ty: &Handle, kind: &str) -> Step<Vec<Handle>> {
        let kind = Arg::Number(self.enums.flag("SignatureKind", kind));
        let list = self.checker("getSignaturesOfType", &[Arg::Ref(ty.id), kind])?;
        Ok(list.unwrap_or_default())
    }
    pub fn properties(&self, ty: &Handle) -> Step<Vec<Handle>> {
        let list = self.checker("getPropertiesOfType", &[Arg::Ref(ty.id)])?;
        Ok(list.unwrap_or_default())
    }
    pub fn property_type(&self, property: &Handle, at: u64) -> Step<Option<Handle>> {
        self.checker(
            "getTypeOfSymbolAtLocation",
            &[Arg::Ref(property.id), Arg::Ref(at)],
        )
    }
    pub fn type_at(&self, node: u64) -> Step<Option<Handle>> {
        self.checker("getTypeAtLocation", &[Arg::Ref(node)])
    }
    pub fn type_text(&self, ty: &Handle) -> Step<Option<String>> {
        self.checker("typeToString", &[Arg::Ref(ty.id)])
    }
    /// The item type, if the type is an array. An array without one has an empty handle.
    pub fn array_item(&self, ty: &Handle) -> Step<Option<Option<Handle>>> {
        if self.checker("isArrayType", &[Arg::Ref(ty.id)])? != Some(true) {
            return Ok(None);
        }
        let list: Option<Vec<Handle>> = self.checker("getTypeArguments", &[Arg::Ref(ty.id)])?;
        Ok(Some(list.unwrap_or_default().into_iter().next()))
    }
    /// The properties of a plain object. Tuples, index signatures and functions are not one.
    pub fn plain_object(&self, ty: &Handle, limit: usize) -> Step<Option<Vec<Handle>>> {
        let properties = self.properties(ty)?;
        let indexed = || -> Step<bool> {
            let infos = self.checker::<Vec<Value>>("getIndexInfosOfType", &[Arg::Ref(ty.id)])?;
            Ok(infos.is_some_and(|infos| !infos.is_empty()))
        };
        let plain = properties.len() <= limit
            && self.optional("isTupleType", &[Arg::Ref(ty.id)])? != Some(true)
            && !indexed()?
            && self.signatures(ty, "Call")?.is_empty()
            && self.signatures(ty, "Construct")?.is_empty();
        Ok(plain.then_some(properties))
    }
}

impl Pipes {
    fn receive<T: DeserializeOwned>(&mut self) -> Step<T> {
        let mut line = String::new();
        self.stdout.read_line(&mut line).map_err(error)?;
        serde_json::from_str(&line).map_err(error)
    }
}

/// The compiler process for a project. `plan.json` in `dir` names the compiler and the fields.
pub(super) fn command(dir: &Path, root: &Path) -> std::io::Result<Command> {
    let adapter = dir.join("typescript");
    fs::create_dir_all(&adapter)?;
    let script = adapter.join("compiler-host.mjs");
    fs::write(
        &script,
        include_str!(concat!(env!("OUT_DIR"), "/typescript/compiler-host.mjs")),
    )?;
    fs::write(
        dir.join("typescript-compiler-discovery.mjs"),
        include_str!(concat!(
            env!("OUT_DIR"),
            "/typescript-compiler-discovery.mjs"
        )),
    )?;
    let mut command = Command::new("node");
    command.arg(script).arg(root).arg(dir.join("plan.json"));
    Ok(command)
}

/// Starts the compiler process for one piece of work.
pub(super) fn run<T>(
    command: &mut Command,
    dir: &Path,
    work: impl FnOnce(&Host) -> Step<T>,
) -> Step<T> {
    let stderr = dir.join("compiler.stderr");
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(fs::File::create(&stderr).map_err(error)?)
        .spawn()
        .map_err(error)?;
    let result = Host::start(&mut child).and_then(|host| work(&host));
    if result.is_err() {
        let _ = child.kill();
    }
    if !child.wait().map_err(error)?.success() {
        let reason = fs::read_to_string(stderr).unwrap_or_default();
        if !reason.is_empty() {
            return Err(error(reason));
        }
        if result.is_ok() {
            return Err(error("compiler service exited unsuccessfully"));
        }
    }
    result
}
