//! Follow only consumers of a fetch result that actually call json().
use super::{binding::*, source::Source};
use serde_json::Value;

impl Source {
    fn generic(&self, api: &Api<'_>, call: Id) -> Value {
        match self[call].type_arguments.as_slice() {
            [ty] => api.annotation(self, *ty),
            _ => Value::Null,
        }
    }
    fn json_call(&self, n: Id) -> bool {
        self[n].kind == "CallExpression" && self.property(self[n].expression, "json")
    }
    fn callback(&self, api: &Api<'_>, arg: Id) -> (bool, Value) {
        let mut stack = vec![arg];
        let mut found = false;
        let mut shape = Value::Null;
        while let Some(n) = stack.pop() {
            if self.json_call(n) {
                found = true;
                update(&mut shape, self.generic(api, n));
                let parent = &self[self[n].parent];
                if parent.assertion() {
                    update(&mut shape, api.annotation(self, parent.ty));
                }
                if shape["kind"] == "object" {
                    break;
                }
            }
            stack.extend(self[n].children.iter().rev());
        }
        (found, shape)
    }
    pub fn response(&self, api: &Api<'_>, call: Id) -> Value {
        let mut found = false;
        let mut shape = Value::Null;
        let mut n = self[call].parent;
        for _ in 0..12 {
            if n == 0 {
                break;
            }
            let node = &self[n];
            if self.json_call(n) {
                found = true;
                update(&mut shape, self.generic(api, n));
            }
            if node.kind == "CallExpression" && self.property(node.expression, "then") {
                for &arg in &node.arguments {
                    let (consumes, evidence) = self.callback(api, arg);
                    found |= consumes;
                    update(&mut shape, evidence);
                }
            }
            if found {
                let ty = if node.kind == "ReturnStatement" {
                    self[self.enclosing(n)].ty
                } else if node.assertion() || node.kind == "VariableDeclaration" {
                    node.ty
                } else {
                    0
                };
                if ty != 0 || node.assertion() {
                    let annotation = api.annotation(self, ty);
                    return if annotation.is_null() {
                        shape
                    } else {
                        annotation
                    };
                }
            }
            n = node.parent;
        }
        shape
    }
    pub fn method(&self, api: &Api<'_>, call: Id) -> Value {
        let Some(&init) = self[call].arguments.get(1) else {
            return Value::Null;
        };
        if self[init].kind == "ObjectLiteralExpression" {
            for &p in &self[init].properties {
                if self[p].kind == "PropertyAssignment" && self[self[p].name].text == "method" {
                    let value = api.literal_string(self[p].initializer);
                    if value.is_string() {
                        return value;
                    }
                }
            }
        }
        Value::Null
    }
}
fn update(current: &mut Value, candidate: Value) {
    if !candidate.is_null() && candidate["kind"] != "unknown" {
        *current = candidate;
    }
}
