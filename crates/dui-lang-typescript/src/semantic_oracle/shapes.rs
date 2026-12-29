//! Only the installed checker supplies types and flags. Rust projects its
//! answers onto the bounded shape used by slots, storage and JSON responses.
use super::{binding::*, source::Source};
use serde_json::{Value, json};

pub(super) fn nullish(shape: &Value) -> bool {
    (shape["kind"] == "literal" && shape.get("value") == Some(&Value::Null))
        || (shape["kind"] == "unknown" && shape["text"] == "undefined")
}
pub(super) fn bare(shape: &Value) -> bool {
    let members = list(&shape["members"]);
    shape["kind"] == "string"
        || (shape["kind"] == "union"
            && members.iter().any(|v| v["kind"] == "string")
            && members.iter().all(|v| v["kind"] == "string" || nullish(v)))
}
fn only_nullish(shape: &Value) -> bool {
    let members = list(&shape["members"]);
    nullish(shape)
        || (shape["kind"] == "union" && !members.is_empty() && members.iter().all(only_nullish))
}
pub(super) fn proof(shape: &Value) -> bool {
    !shape.is_null() && shape["kind"] != "unknown" && !only_nullish(shape) && !bare(shape)
}
impl Api<'_> {
    pub fn has(&self, info: &Value, key: &str) -> bool {
        self.flag(info, "TypeFlags", key)
    }
    pub fn type_at(&self, node: Id) -> Id {
        if node == 0 {
            0
        } else {
            id(&self.get("at", node))
        }
    }
    pub fn type_info(&self, t: Id) -> Value {
        if t == 0 {
            Value::Null
        } else {
            self.get("type", t)
        }
    }
    pub fn literal_string(&self, node: Id) -> Value {
        let info = self.type_info(self.type_at(node));
        if self.has(&info, "StringLiteral") {
            info["value"].clone()
        } else {
            Value::Null
        }
    }
    pub fn nullish_expression(&self, node: Id) -> bool {
        let t = self.type_at(node);
        let info = self.type_info(t);
        let nil = |v: &Value| self.has(v, "Null") || self.has(v, "Undefined");
        if nil(&info) {
            return true;
        }
        if !self.has(&info, "Union") {
            return false;
        }
        let types = self.get("members", t);
        !list(&types).is_empty()
            && list(&types)
                .iter()
                .all(|item| nil(&self.type_info(id(item))))
    }
    pub fn consumer(&self, t: Id) -> Value {
        if t == 0 {
            return Value::Null;
        }
        if self.get("error", t) == true {
            return json!({"kind":"unknown"});
        }
        let label = self.get("typeText", t);
        if matches!(name(&label), "any" | "unknown" | "undefined" | "void") {
            return json!({"kind":"unknown","text":label});
        }
        self.shape(t, 0, &[])
    }
    pub fn annotation(&self, s: &Source, at: Id) -> Value {
        let mut n = at;
        for _ in 0..4 {
            let node = &s[n];
            if node.kind != "TypeReference"
                || s[node.type_name].text != "Promise"
                || node.type_arguments.len() != 1
            {
                break;
            }
            n = node.type_arguments[0];
        }
        if n == 0 {
            return Value::Null;
        }
        self.consumer(id(&self.optional("fromNode", n)))
    }

    pub fn shape(&self, t: Id, depth: u8, path: &[Value]) -> Value {
        if t == 0 || depth > 6 || self.get("error", t) == true {
            return json!({"kind":"unknown"});
        }
        let v = self.type_info(t);
        let has = |key| self.has(&v, key);
        if has("Union") {
            let members: Vec<_> = list(&self.get("members", t))
                .iter()
                .map(|m| self.shape(id(m), depth + 1, path))
                .collect();
            return json!({"kind":"union","members":members});
        }
        for (flag, text) in [
            ("Any", "any"),
            ("Unknown", "unknown"),
            ("Undefined", "undefined"),
        ] {
            if has(flag) {
                return json!({"kind":"unknown","text":text});
            }
        }
        if has("Null") {
            return json!({"kind":"literal","value":null});
        }
        if has("StringLiteral") || has("NumberLiteral") {
            return json!({"kind":"literal","value":v["value"]});
        }
        if has("BooleanLiteral") {
            return json!({"kind":"literal","value":self.get("typeText",t)=="true"});
        }
        for (flag, kind) in [
            ("Boolean", "boolean"),
            ("String", "string"),
            ("Number", "number"),
        ] {
            if has(flag) {
                return json!({"kind":kind});
            }
        }
        if self.get("array", t) == true {
            let item = id(&self.get("typeArguments", t)[0]);
            return json!({"kind":"array","item":self.shape(item,depth+1,path)});
        }
        if has("Object") {
            let identity = if v["id"].is_null() {
                self.get("typeText", t)
            } else {
                v["id"].clone()
            };
            if path.contains(&identity) {
                return json!({"kind":"unknown","text":"recursive"});
            }
            let properties = self.get("properties", t);
            let props = list(&properties);
            if self.get("tuple", t) != true
                && id(&self.get("indexes", t)) == 0
                && props.len() <= 64
                && ["Call", "Construct"].into_iter().all(|kind| {
                    id(&self.call(
                        "signatures",
                        t,
                        json!({"arg":self.enums["SignatureKind"][kind]}),
                    )) == 0
                })
            {
                let mut next = path.to_vec();
                next.push(identity);
                let mut fields = Vec::with_capacity(props.len());
                for p in props {
                    let ty = id(&self.get("ofSymbol", id(&p["ref"])));
                    fields.push(json!({
                        "name": p["name"],
                        "optional": self.flag(p, "SymbolFlags", "Optional"),
                        "shape": self.shape(ty, depth + 1, &next)
                    }));
                }
                fields.sort_by(|a, b| {
                    name(&a["name"])
                        .encode_utf16()
                        .cmp(name(&b["name"]).encode_utf16())
                });
                return json!({"kind":"object","fields":fields});
            }
        }
        json!({"kind":"unknown","text":self.get("typeText",t)})
    }
}
