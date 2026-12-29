//! Reduce only the syntax supported by the Vue source model. Other values
//! remain opaque, including expressions without the project's syntax API.
use super::compiler::{Host, Node, Tree};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Env = BTreeMap<String, Value>;
fn primitive(n: Node<'_>) -> Option<Value> {
    if n.is("StringLiteral") || n.is("NoSubstitutionTemplateLiteral") {
        Some(json!(n.text()))
    } else if n.is("NumericLiteral") {
        let x = n.text().parse::<f64>().ok()?;
        Some(if x.fract() == 0. && x.abs() < 9_007_199_254_740_992. {
            json!(x as i64)
        } else {
            json!(x)
        })
    } else if n.is("TrueKeyword") || n.is("FalseKeyword") {
        Some(json!(n.is("TrueKeyword")))
    } else if n.is("NullKeyword") {
        Some(Value::Null)
    } else {
        None
    }
}
pub(super) fn wrapped(n: Node<'_>) -> bool {
    n.is("ParenthesizedExpression") || n.is("AsExpression") || n.is("SatisfiesExpression")
}
pub(super) fn constant(n: Node<'_>, env: &Env, depth: usize) -> Option<Value> {
    if depth > 12 || !n.present() {
        return None;
    }
    if let Some(v) = primitive(n) {
        return Some(v);
    }
    let next = |node| constant(node, env, depth + 1);
    if wrapped(n) {
        return next(n.get("expression"));
    }
    if n.is("ArrayLiteralExpression") {
        return n
            .list("elements")
            .map(next)
            .collect::<Option<Vec<_>>>()
            .map(Value::Array);
    }
    if n.is("ObjectLiteralExpression") {
        let mut object = json!({});
        for p in n.list("properties") {
            let key = p.get("name").text();
            if !p.is("PropertyAssignment") || key.is_empty() {
                return None;
            }
            object[key] = next(p.get("initializer"))?;
        }
        return Some(object);
    }
    if (n.is("NewExpression") && n.get("expression").source() == "Date")
        || (n.is("CallExpression")
            && matches!(
                n.get("expression").source().as_str(),
                "ref" | "shallowRef" | "reactive" | "computed" | "readonly"
            )
            && n.list("arguments").count() == 1)
    {
        return next(n.first("arguments"));
    }
    if n.is("Identifier") {
        return env.get(n.text()).cloned();
    }
    None
}
pub(super) fn constants(tree: &Tree, export: Option<&str>) -> Env {
    let mut env = Env::new();
    for _ in 0..if export.is_some() { 1 } else { 3 } {
        for statement in tree
            .root()
            .list("statements")
            .filter(|s| s.is("VariableStatement"))
        {
            for d in statement.get("declarationList").list("declarations") {
                let name = d.get("name");
                if !name.is("Identifier") || (export.is_none() && env.contains_key(name.text())) {
                    continue;
                }
                if let Some(value) = constant(d.get("initializer"), &env, 0) {
                    env.insert(name.text().into(), value);
                    if export == Some(name.text())
                        && statement.list("modifiers").any(|v| v.is("ExportKeyword"))
                    {
                        return env;
                    }
                }
            }
        }
    }
    env
}
fn props(n: Node<'_>) -> bool {
    let expr = n.get("expression");
    n.is("CallExpression")
        && expr.is("Identifier")
        && (expr.text() == "defineProps"
            || (expr.text() == "withDefaults" && n.list("arguments").any(props)))
}
fn path(n: Node<'_>) -> Option<Vec<&str>> {
    let mut parts = vec![];
    let mut cur = n;
    loop {
        if cur.is("Identifier") {
            parts.push(cur.text());
            parts.reverse();
            return Some(parts);
        }
        if cur.is("PropertyAccessExpression") {
            parts.push(cur.get("name").text());
        } else if cur.is("ElementAccessExpression") {
            let arg = cur.get("argumentExpression");
            if !arg.is("StringLiteral") && !arg.is("NumericLiteral") {
                return None;
            }
            parts.push(arg.text());
        } else {
            return None;
        }
        cur = cur.get("expression");
    }
}
pub(super) fn literal(value: impl Into<Value>) -> Value {
    json!({"kind":"literal","value":value.into()})
}
pub(super) fn opaque(text: &str) -> Value {
    json!({"kind":"opaque","text":text})
}
pub(super) struct Context {
    pub id: String,
    pub location: Value,
    pub constants: Env,
    pub slots: Env,
    pub loops: Vec<(String, String)>,
    pub uses_children: bool,
    props: BTreeSet<String>,
}
impl Context {
    pub fn new(id: String, location: Value, tree: &Tree) -> Self {
        let props = tree
            .nodes()
            .filter(|n| {
                n.is("VariableDeclaration")
                    && n.get("name").is("Identifier")
                    && props(n.get("initializer"))
            })
            .map(|n| n.get("name").text().to_string())
            .collect();
        Self {
            id,
            location,
            constants: constants(tree, None),
            slots: Env::new(),
            loops: Vec::new(),
            props,
            uses_children: false,
        }
    }
    pub fn slot(&mut self, name: &str, ty: Value) -> String {
        let id = format!("{}.{name}", self.id);
        self.slots.entry(id.clone()).or_insert_with(||{
            let mut slot=json!({"id":id,"name":name,"type":ty,"kind":"prop","origin":"syntax","location":self.location});
            if let Some(initial)=self.constants.get(name){slot["kind"]=json!("local");slot["initial"]=literal(initial.clone());}
            slot
        });
        id
    }
    pub fn expression(
        &mut self,
        host: &mut Host,
        text: &str,
        class: bool,
    ) -> Result<Value, String> {
        let clean = text.trim();
        if clean.is_empty() {
            return Ok(opaque(text));
        }
        let tree = host.syntax("expr.ts", &format!("({clean});"))?;
        let node = tree
            .root()
            .first("statements")
            .get("expression")
            .get("expression");
        Ok(self.convert(node, clean, class))
    }
    fn convert(&mut self, mut n: Node<'_>, text: &str, class: bool) -> Value {
        if class {
            while wrapped(n) || n.is("NonNullExpression") {
                n = n.get("expression");
            }
            if n.is("ArrayLiteralExpression") {
                let items = n
                    .list("elements")
                    .map(|v| self.convert(v, text, true))
                    .collect::<Vec<_>>();
                return json!({"kind":"array","items":items});
            }
            if n.is("ObjectLiteralExpression") {
                let mut items = vec![];
                for p in n.list("properties") {
                    let key = p.get("name").text();
                    if !p.is("PropertyAssignment")
                        || p.get("name").is("ComputedPropertyName")
                        || key.is_empty()
                    {
                        return opaque(text);
                    }
                    items.push(json!({"kind":"conditional","condition":self.convert(p.get("initializer"),text,false),"consequent":literal(key),"alternate":literal("")}));
                }
                return if items.len() == 1 {
                    items.remove(0)
                } else {
                    json!({"kind":"array","items":items})
                };
            }
        }
        if let Some(v) = primitive(n) {
            return literal(v);
        }
        if n.is("PrefixUnaryExpression") && n.operator("ExclamationToken") {
            return json!({"kind":"unary","operator":"!","value":self.convert(n.get("operand"),text,false)});
        }
        if n.is("BinaryExpression") {
            let op = n.get("operatorToken").source();
            if matches!(
                op.as_str(),
                "+" | "&&" | "||" | "??" | "===" | "!==" | ">" | ">=" | "<" | "<="
            ) {
                return json!({"kind":"binary","operator":op,"left":self.convert(n.get("left"),text,false),"right":self.convert(n.get("right"),text,false)});
            }
        }
        if n.is("ObjectLiteralExpression") {
            let mut properties = json!({});
            for p in n.list("properties") {
                let key = p.get("name").text();
                if key.is_empty() {
                    return opaque(text);
                }
                let v = if p.is("ShorthandPropertyAssignment") {
                    p.get("name")
                } else if p.is("PropertyAssignment") {
                    p.get("initializer")
                } else {
                    return opaque(text);
                };
                properties[key] = self.convert(v, text, false);
            }
            return json!({"kind":"object","properties":properties});
        }
        if let Some(path) = path(n) {
            if let Some((_, list)) = self.loops.iter().find(|(name, _)| name == path[0]) {
                return json!({"kind":"item","list":list,"path":path[1..]});
            }
            let index = usize::from(path.len() > 1 && self.props.contains(path[0]));
            let slot = self.slot(path[index], json!({"kind":"unknown"}));
            return json!({"kind":"slot","slot":slot,"path":path[index+1..]});
        }
        opaque(text)
    }
}
