//! The shape of a type, as far as the scan describes it.
use super::host::{Arg, Handle, Host, Step};
use serde_json::{Value, json};

/// How deep a plain shape, an object of a primitive and a response go, and how wide.
const DEPTH: usize = 3;
const OBJECT_DEPTH: usize = 4;
const OBJECT_FIELDS: usize = 64;
const RESPONSE_DEPTH: usize = 9;
const RESPONSE_FIELDS: usize = 48;
const RESPONSE_BUDGET: usize = 180;

pub(super) fn unknown() -> Value {
    json!({"kind":"unknown"})
}

/// A type without its object fields.
pub(super) fn shape(host: &Host, ty: Option<&Handle>, depth: usize) -> Step<Value> {
    let Some(ty) = ty.filter(|_| depth <= DEPTH) else {
        return Ok(unknown());
    };
    let has = |name: &str| ty.flags & host.enums.flag("TypeFlags", name) != 0;
    // The type `boolean` is a union of its two literals.
    if has("Union") {
        let members = host.members(ty)?;
        let members = members.iter().map(|ty| shape(host, Some(ty), depth + 1));
        let members = members.collect::<Step<Vec<_>>>()?;
        return Ok(json!({"kind":"union","members":members}));
    }
    if has("StringLiteral") || has("NumberLiteral") {
        return Ok(json!({"kind":"literal","value":ty.value}));
    }
    if has("BooleanLiteral") {
        let text = host.type_text(ty)?;
        return Ok(json!({"kind":"literal","value":text.as_deref() == Some("true")}));
    }
    if has("Null") {
        return Ok(json!({"kind":"literal","value":null}));
    }
    for (flag, kind) in [("String", "string"), ("Number", "number")] {
        if has(flag) {
            return Ok(json!({"kind":kind}));
        }
    }
    Ok(match host.array_item(ty)? {
        Some(item) => json!({"kind":"array","item":shape(host, item.as_ref(), depth + 1)?}),
        None => unknown(),
    })
}

/// The state of a primitive: an object with its fields. Functions are not state.
pub(super) fn object(host: &Host, ty: Option<&Handle>, at: u64, depth: usize) -> Step<Value> {
    let Some(ty) = ty.filter(|_| depth <= OBJECT_DEPTH) else {
        return Ok(unknown());
    };
    let flag = host.enums.flag("TypeFlags", "Object");
    if ty.flags & flag == 0 {
        return shape(host, Some(ty), depth);
    }
    let mut fields = Vec::new();
    for property in host.plain_object(ty, OBJECT_FIELDS)?.unwrap_or_default() {
        let Some(ty) = host.property_type(&property, at)? else {
            continue;
        };
        if !host.signatures(&ty, "Call")?.is_empty() {
            continue;
        }
        let nested = ty.flags & flag != 0 && host.array_item(&ty)?.is_none();
        let shape = if nested {
            object(host, Some(&ty), at, depth + 1)?
        } else {
            shape(host, Some(&ty), depth + 1)?
        };
        fields.push(json!({"name":property.name,"shape":shape}));
    }
    Ok(if fields.is_empty() {
        unknown()
    } else {
        json!({"kind":"object","fields":fields})
    })
}

/// The body of a response, complete enough to write an example of it.
pub(super) struct Response<'h> {
    host: &'h Host,
    at: u64,
    budget: usize,
}
impl<'h> Response<'h> {
    pub fn describe(host: &'h Host, ty: Option<&Handle>, at: u64) -> Step<Value> {
        let budget = RESPONSE_BUDGET;
        Response { host, at, budget }.shape(ty, 0)
    }
    fn shape(&mut self, ty: Option<&Handle>, depth: usize) -> Step<Value> {
        let host = self.host;
        let Some(ty) = ty else {
            return Ok(unknown());
        };
        if self.budget == 0 || depth > RESPONSE_DEPTH {
            self.budget = self.budget.saturating_sub(1);
            return Ok(unknown());
        }
        self.budget -= 1;
        let has = |name: &str| ty.flags & host.enums.flag("TypeFlags", name) != 0;
        if has("Union") {
            let mut members = Vec::new();
            for member in host.members(ty)? {
                members.push(self.shape(Some(&member), depth + 1)?);
            }
            return Ok(json!({"kind":"union","members":members}));
        }
        if let Some(item) = host.array_item(ty)? {
            return Ok(json!({"kind":"array","item":self.shape(item.as_ref(), depth + 1)?}));
        }
        if !has("Object") {
            return shape(host, Some(ty), 0);
        }
        let properties = host.plain_object(ty, RESPONSE_FIELDS)?;
        let Some(properties) = properties.filter(|list| !list.is_empty()) else {
            return Ok(unknown());
        };
        let optional = host.enums.flag("SymbolFlags", "Optional");
        let mut fields = Vec::new();
        for property in properties {
            if property.flags & optional != 0 {
                continue;
            }
            let declaration = host.declaration(property.declarations.first())?;
            let kind = declaration.map_or("", |found| host.enums.kind(found.kind));
            if !matches!(
                kind,
                "PropertySignature" | "PropertyDeclaration" | "PropertyAssignment"
            ) {
                return Ok(unknown());
            }
            let ty = host.property_type(&property, self.at)?;
            let shape = self.shape(ty.as_ref(), depth + 1)?;
            fields.push(json!({"name":property.name,"shape":shape}));
        }
        Ok(json!({"kind":"object","fields":fields}))
    }
}

/// The type that a written type means.
pub(super) fn written(host: &Host, node: u64) -> Step<Option<Handle>> {
    host.checker("getTypeFromTypeNode", &[Arg::Ref(node)])
}
