//! The names that route discovery and its host agree on: syntax kinds and child fields.
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

macro_rules! kinds {
    ($($name:ident),* $(,)?) => {
        /// The syntax kinds that route discovery reads. Their numbers differ between compilers.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(super) enum Kind { Other, $($name),* }
        const KINDS: &[(&str, Kind)] = &[$((stringify!($name), Kind::$name)),*];
    };
}

kinds!(
    AmpersandAmpersandToken,
    ArrayLiteralExpression,
    ArrowFunction,
    AsExpression,
    BarBarToken,
    BinaryExpression,
    Block,
    CallExpression,
    ClassDeclaration,
    ConditionalExpression,
    DefaultKeyword,
    EqualsEqualsEqualsToken,
    EqualsEqualsToken,
    ExclamationEqualsEqualsToken,
    ExclamationEqualsToken,
    ExclamationToken,
    ExportAssignment,
    ExportDeclaration,
    ExportKeyword,
    FalseKeyword,
    FunctionDeclaration,
    FunctionExpression,
    Identifier,
    IfStatement,
    ImportDeclaration,
    JsxAttribute,
    JsxElement,
    JsxExpression,
    JsxSelfClosingElement,
    NamespaceImport,
    NoSubstitutionTemplateLiteral,
    NonNullExpression,
    ObjectBindingPattern,
    ObjectLiteralExpression,
    ParenthesizedExpression,
    PlusToken,
    PrefixUnaryExpression,
    PropertyAccessExpression,
    PropertyAssignment,
    ReturnStatement,
    SatisfiesExpression,
    ShorthandPropertyAssignment,
    SpreadAssignment,
    StringLiteral,
    TemplateExpression,
    TrueKeyword,
    TypeAssertionExpression,
    VariableDeclaration,
    VariableStatement,
);

macro_rules! fields {
    ($($name:ident = $text:literal),* $(,)?) => {
        /// The named children that the host links for every node that has them.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        #[repr(u8)]
        pub(super) enum Field { $($name),* }
        pub(super) const FIELDS: &[&str] = &[$($text),*];
    };
}

fields!(
    Arguments = "arguments",
    Attributes = "attributes",
    Body = "body",
    Children = "children",
    Condition = "condition",
    DeclarationList = "declarationList",
    Declarations = "declarations",
    Elements = "elements",
    ElseStatement = "elseStatement",
    ExportClause = "exportClause",
    Expression = "expression",
    Head = "head",
    ImportClause = "importClause",
    Initializer = "initializer",
    Left = "left",
    Literal = "literal",
    Modifiers = "modifiers",
    ModuleSpecifier = "moduleSpecifier",
    Name = "name",
    NamedBindings = "namedBindings",
    OpeningElement = "openingElement",
    Operand = "operand",
    OperatorToken = "operatorToken",
    Parameters = "parameters",
    Properties = "properties",
    PropertyName = "propertyName",
    Right = "right",
    Statements = "statements",
    TagName = "tagName",
    TemplateSpans = "templateSpans",
    ThenStatement = "thenStatement",
    WhenFalse = "whenFalse",
    WhenTrue = "whenTrue",
);

/// How the installed compiler numbers its kinds and marks a `const` declaration list.
pub(super) struct Numbers {
    kinds: HashMap<u32, Kind>,
    pub(super) const_flag: u32,
}

impl Numbers {
    pub(super) fn new(kinds: &BTreeMap<String, Value>, const_flag: u32) -> Self {
        let number = |name: &str| kinds.get(name)?.as_u64()?.try_into().ok();
        Self {
            kinds: KINDS
                .iter()
                .filter_map(|(name, kind)| Some((number(name)?, *kind)))
                .collect(),
            const_flag,
        }
    }

    pub(super) fn kind(&self, number: u32) -> Kind {
        self.kinds.get(&number).copied().unwrap_or(Kind::Other)
    }
}
