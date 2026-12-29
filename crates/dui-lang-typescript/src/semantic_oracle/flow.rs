//! Prove storage consumption through bounded, value-preserving syntax only.
//! The checker supplies every type, symbol identity and signature predicate.
use super::{binding::*, resolutions, shapes, source::Source};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn declaration(symbol: &Value) -> &Value {
    symbol
        .get("valueDeclaration")
        .filter(|v| !v.is_null())
        .unwrap_or(&symbol["declarations"][0])
}
pub(super) fn key(symbol: &Value) -> Id {
    id(symbol
        .get("id")
        .filter(|v| !v.is_null())
        .unwrap_or(&symbol["ref"]))
}
impl Api<'_> {
    fn library(&self, d: &Value) -> bool {
        let Some(path) = d["path"].as_str().or_else(|| d["fileName"].as_str()) else {
            return false;
        };
        if let Some(v) = self.libraries.borrow().get(path) {
            return *v;
        }
        let answer = self
            .try_call("metadata", 0, json!({"path":path}))
            .is_ok_and(|m| {
                m["isDefaultLibrary"].as_bool().unwrap_or_else(|| {
                    let file = self
                        .try_call("sourceFile", 0, json!({"path":path}))
                        .unwrap_or_default();
                    !file.is_null() && self.optional("library", id(&file["ref"])) == true
                })
            });
        self.libraries.borrow_mut().insert(path.into(), answer);
        answer
    }
    fn platform(&self, sym: &Value) -> bool {
        let declarations = list(&sym["declarations"]);
        if declarations.is_empty() {
            self.library(&sym["valueDeclaration"])
        } else {
            declarations.iter().any(|d| self.library(d))
        }
    }
}

/// Symbol handles and const bindings are scoped to this compiler file.
pub(super) struct Flow<'s, 'a> {
    pub s: &'s Source,
    pub api: &'s Api<'a>,
    symbols: std::cell::RefCell<BTreeMap<Id, Value>>,
}
impl<'s, 'a> Flow<'s, 'a> {
    pub fn new(s: &'s Source, api: &'s Api<'a>) -> Self {
        Self {
            s,
            api,
            symbols: Default::default(),
        }
    }
    fn symbol(&self, n: Id) -> Value {
        let node = &self.s[n];
        let target = if node.kind == "PropertyAccessExpression" {
            node.name
        } else {
            n
        };
        if target == 0 {
            return Value::Null;
        }
        self.symbols
            .borrow_mut()
            .entry(target)
            .or_insert_with(|| self.api.optional("symbol", target))
            .clone()
    }
    pub fn member(&self, n: Id, owner: &str, members: &[&str]) -> bool {
        let sym = self.symbol(n);
        members.contains(&name(&sym["name"]))
            && self.api.platform(&sym)
            && (owner.is_empty() || self.api.optional("parentName", id(&sym["ref"])) == owner)
    }
    pub fn global(&self, mut n: Id) -> Option<String> {
        let s = self.s;
        for _ in 0..=4 {
            while matches!(
                s[n].kind.as_str(),
                "ParenthesizedExpression"
                    | "AsExpression"
                    | "SatisfiesExpression"
                    | "NonNullExpression"
            ) {
                n = s[n].expression;
            }
            if !matches!(
                s[n].kind.as_str(),
                "Identifier" | "PropertyAccessExpression"
            ) {
                break;
            }
            let symbol = self.symbol(n);
            if self.api.platform(&symbol) {
                return symbol["name"].as_str().map(str::to_owned);
            }
            if s[n].kind != "Identifier" {
                break;
            }
            let decl = id(&self
                .api
                .optional("resolve", id(&symbol["valueDeclaration"]["ref"])));
            if !s.binding(decl) {
                break;
            }
            n = s[decl].initializer;
        }
        None
    }
    fn assertion(&self, n: Id) -> Value {
        let t = self.api.annotation(self.s, self.s[n].ty);
        if t.is_null() {
            self.api.consumer(self.api.type_at(n))
        } else {
            t
        }
    }
    fn preserved(&self, n: Id, raw: bool) -> Id {
        let s = self.s;
        let node = &s[n];
        match node.kind.as_str() {
            "ParenthesizedExpression" | "NonNullExpression" => node.expression,
            "BinaryExpression"
                if matches!(
                    s[node.operator_token].kind.as_str(),
                    "QuestionQuestionToken" | "BarBarToken"
                ) =>
            {
                node.left
            }
            "ConditionalExpression" if self.api.nullish_expression(node.when_false) => {
                node.when_true
            }
            "ConditionalExpression" if self.api.nullish_expression(node.when_true) => {
                node.when_false
            }
            _ if node.assertion() => {
                let shape = self.assertion(n);
                if shape.is_null() || shape["kind"] == "unknown" || (raw && shapes::bare(&shape)) {
                    node.expression
                } else {
                    0
                }
            }
            _ => 0,
        }
    }
    fn source(&self, mut n: Id, raw: bool) -> Id {
        for _ in 0..8 {
            let inner = self.preserved(n, raw);
            if inner == 0 {
                break;
            }
            n = inner;
        }
        n
    }
    fn matches(&self, n: Id, source: Id, aliases: &BTreeSet<Id>, raw: bool) -> bool {
        let inner = self.source(n, raw);
        inner == source
            || (self.s[inner].kind == "Identifier" && aliases.contains(&key(&self.symbol(inner))))
    }
    fn aliases(&self, source: Id, raw: bool) -> BTreeSet<Id> {
        let s = self.s;
        let mut aliases = BTreeSet::new();
        for _ in 0..5 {
            let size = aliases.len();
            for &n in &s.declarations {
                if !s.binding(n) {
                    continue;
                }
                let k = key(&self.symbol(s[n].name));
                if k != 0
                    && !aliases.contains(&k)
                    && self.matches(s[n].initializer, source, &aliases, raw)
                {
                    aliases.insert(k);
                }
            }
            if size == aliases.len() {
                break;
            }
        }
        aliases
    }
    fn evidence(&self, shape: Value, kind: &str, n: Id) -> Value {
        json!({"shape":shape,"proof":{"kind":kind,"location":self.s.location(self.api,n)}})
    }
    fn direct(&self, mut n: Id, raw: bool) -> Option<Value> {
        let s = self.s;
        let api = self.api;
        for _ in 0..8 {
            let p = &s[s[n].parent];
            let (shape, kind, at) = match p.kind.as_str() {
                "BinaryExpression"
                    if matches!(
                        s[p.operator_token].kind.as_str(),
                        "EqualsEqualsToken"
                            | "EqualsEqualsEqualsToken"
                            | "ExclamationEqualsToken"
                            | "ExclamationEqualsEqualsToken"
                    ) =>
                {
                    let other = if p.left == n { p.right } else { p.left };
                    let t = api.type_at(other);
                    let info = api.type_info(t);
                    if !["StringLiteral", "NumberLiteral", "BooleanLiteral"]
                        .iter()
                        .any(|k| api.has(&info, k))
                    {
                        return None;
                    }
                    (api.shape(t, 0, &[]), "literalComparison", p.id)
                }
                _ if p.assertion() && p.expression == n => {
                    let shape = self.assertion(p.id);
                    if shape.is_null()
                        || shape["kind"] == "unknown"
                        || (raw && shapes::bare(&shape))
                    {
                        n = p.id;
                        continue;
                    }
                    (shape, "assertion", p.id)
                }
                "VariableDeclaration" if p.initializer == n => {
                    (api.annotation(s, p.ty), "annotatedBinding", p.id)
                }
                "ReturnStatement" if p.expression == n => {
                    let f = s.enclosing(p.id);
                    (api.annotation(s, s[f].ty), "returnType", f)
                }
                "ArrowFunction" if p.body == n => (api.annotation(s, p.ty), "returnType", p.id),
                "ConditionalExpression" => {
                    if (p.when_true == n && api.nullish_expression(p.when_false))
                        || (p.when_false == n && api.nullish_expression(p.when_true))
                    {
                        n = p.id;
                        continue;
                    }
                    return None;
                }
                _ if self.preserved(p.id, raw) == n => {
                    n = p.id;
                    continue;
                }
                _ => return None,
            };
            return shapes::proof(&shape).then(|| self.evidence(shape, kind, at));
        }
        None
    }

    fn guard(&self, call: Id, indices: &[usize]) -> Option<Id> {
        let signature = self.api.optional("signature", call);
        let predicate = self.api.optional("predicate", signature["ref"].as_u64()?);
        let parameter = predicate["parameterIndex"].as_u64()? as usize;
        let d = &signature["declaration"];
        let path = d["path"].as_str().or_else(|| d["fileName"].as_str())?;
        if resolutions::external(path) || self.api.library(d) || !indices.contains(&parameter) {
            return None;
        }
        predicate["type"].as_u64().filter(|&t| t != 0)
    }
    fn parsed(&self, parse: Id) -> Vec<Value> {
        let s = self.s;
        let aliases = self.aliases(parse, false);
        let mut guards = Vec::new();
        for &call in &s.calls {
            if call == parse {
                continue;
            }
            let indices: Vec<_> = s[call]
                .arguments
                .iter()
                .enumerate()
                .filter_map(|(i, &a)| self.matches(a, parse, &aliases, false).then_some(i))
                .collect();
            if !indices.is_empty()
                && let Some(t) = self.guard(call, &indices)
            {
                guards.push((call, t));
            }
        }
        let proofs: Vec<_> = guards
            .into_iter()
            .filter_map(|(call, t)| {
                let shape = self.api.shape(t, 0, &[]);
                (shape["kind"] != "unknown").then(|| self.evidence(shape, "typeGuard", call))
            })
            .collect();
        if !proofs.is_empty() {
            return proofs;
        }
        if let Some(proof) = self.direct(parse, false) {
            return vec![proof];
        }
        if aliases.is_empty() {
            return Vec::new();
        }
        s.order
            .iter()
            .filter_map(|&n| {
                let parent = &s[s[n].parent];
                if s[n].kind != "Identifier"
                    || (parent.name == n
                        && matches!(
                            parent.kind.as_str(),
                            "VariableDeclaration"
                                | "PropertyAccessExpression"
                                | "PropertyAssignment"
                        ))
                    || !aliases.contains(&key(&self.symbol(n)))
                {
                    return None;
                }
                self.direct(n, false)
            })
            .collect()
    }
    fn inert(&self, n: Id) -> bool {
        self.s[n]
            .arguments
            .get(1)
            .is_none_or(|&a| self.api.nullish_expression(a))
    }
    pub fn consumers(&self, read: Id) -> (bool, Vec<Vec<Value>>) {
        let s = self.s;
        let aliases = self.aliases(read, true);
        let mut parses = Vec::new();
        for &call in &s.calls {
            if call == read {
                continue;
            }
            if let Some(&first) = s[call].arguments.first()
                && self.matches(first, read, &aliases, true)
                && self.member(s[call].expression, "JSON", &["parse"])
            {
                if !self.inert(call) {
                    return (true, Vec::new());
                }
                parses.push(call);
            }
        }
        if parses.is_empty() {
            return (
                false,
                self.direct(read, true)
                    .into_iter()
                    .map(|v| vec![v])
                    .collect(),
            );
        }
        (
            true,
            parses.into_iter().map(|call| self.parsed(call)).collect(),
        )
    }
    pub fn serialized(&self, mut n: Id) -> Option<Value> {
        let s = self.s;
        for _ in 0..=4 {
            let inner = self.source(n, true);
            let node = &s[inner];
            if node.kind == "CallExpression"
                && self.member(node.expression, "JSON", &["stringify"])
                && self.inert(inner)
            {
                let &value = node.arguments.first()?;
                return Some(self.api.consumer(self.api.type_at(value)));
            }
            if node.kind != "Identifier" {
                break;
            }
            let k = key(&self.symbol(inner));
            if k == 0 {
                break;
            }
            let &decl = s
                .declarations
                .iter()
                .find(|&&d| s.binding(d) && key(&self.symbol(s[d].name)) == k)?;
            n = s[decl].initializer;
        }
        None
    }
}
