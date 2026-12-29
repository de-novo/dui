//! Accept only a shape proved for every response of this validated operation.
//! Traverse selections in source order, including fields merged through fragments.
use crate::session_state::ObservedGraphqlRequest;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const MAX_DEPTH: usize = 32;
fn depth(n: usize) -> Result<(), String> {
    if n > MAX_DEPTH {
        Err(format!("selection proof exceeds {MAX_DEPTH} nested levels"))
    } else {
        Ok(())
    }
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn name(v: &Value) -> &str {
    v["name"]["value"].as_str().unwrap_or_default()
}
fn directive(d: &Value) -> Result<bool, String> {
    let key = name(d);
    if !matches!(key, "skip" | "include") {
        return Err(format!(
            "directive @{key} is outside the closed literal proof set"
        ));
    }
    let arg = list(&d["arguments"])
        .iter()
        .find(|v| name(v) == "if")
        .map(|v| &v["value"]);
    let value = arg
        .filter(|v| v["kind"] == "BooleanValue")
        .and_then(|v| v["value"].as_bool())
        .ok_or_else(|| format!("directive @{key} does not use a literal Boolean if argument"))?;
    Ok(value == (key == "include"))
}
struct Context<'a> {
    sets: &'a [Value],
    types: BTreeMap<&'a str, &'a Value>,
    fragments: BTreeMap<&'a str, &'a Value>,
}
struct Field<'a> {
    key: &'a str,
    name: &'a str,
    sets: Vec<&'a Value>,
}
fn possible(ty: &Value) -> &[Value] {
    list(&ty["possibleTypes"])
}
impl<'a> Context<'a> {
    fn ty(&self, name: &str) -> Result<&'a Value, String> {
        self.types
            .get(name)
            .copied()
            .ok_or_else(|| format!("type {name} is not a composite result type"))
    }
    fn collect(
        &self,
        concrete: &str,
        set: &'a Value,
        fields: &mut Vec<Field<'a>>,
        n: usize,
    ) -> Result<(), String> {
        depth(n)?;
        let set = set
            .as_u64()
            .and_then(|i| self.sets.get(i as usize))
            .ok_or("shape proof helper omitted a selection set")?;
        for selection in list(&set["selections"]) {
            if !list(&selection["directives"])
                .iter()
                .all(|d| directive(d) == Ok(true))
            {
                continue;
            }
            if selection["kind"] == "Field" {
                let key = selection["alias"]["value"]
                    .as_str()
                    .unwrap_or_else(|| name(selection));
                let index = fields.iter().position(|f| f.key == key).unwrap_or_else(|| {
                    fields.push(Field {
                        key,
                        name: name(selection),
                        sets: Vec::new(),
                    });
                    fields.len() - 1
                });
                if let Some(nested) = selection.get("selectionSet") {
                    fields[index].sets.push(nested);
                }
                continue;
            }
            let fragment = if selection["kind"] == "FragmentSpread" {
                let Some(&fragment) = self.fragments.get(name(selection)) else {
                    continue;
                };
                fragment
            } else {
                selection
            };
            if let Some(condition) = fragment.get("typeCondition") {
                let label = name(condition);
                if label != concrete
                    && !self
                        .types
                        .get(label)
                        .is_some_and(|ty| possible(ty).iter().any(|t| t["name"] == concrete))
                {
                    continue;
                }
            }
            self.collect(concrete, &fragment["selectionSet"], fields, n + 1)?;
        }
        Ok(())
    }
    fn composite(&self, label: &str, sets: &[&'a Value], n: usize) -> Result<Value, String> {
        let ty = self.ty(label)?;
        let concrete = match ty["kind"].as_str() {
            Some("OBJECT") => label,
            Some("UNION" | "INTERFACE") => {
                let [single] = possible(ty) else {
                    return Err(format!(
                        "abstract type {label} has no single proven concrete type"
                    ));
                };
                single["name"].as_str().unwrap_or_default()
            }
            _ => return Err(format!("type {label} is not a composite result type")),
        };
        let fields = list(&self.ty(concrete)?["fields"]);
        let mut selected = Vec::new();
        for set in sets {
            self.collect(concrete, set, &mut selected, n + 1)?;
        }
        let mut output = Vec::new();
        for f in selected {
            let shape = if f.name == "__typename" {
                json!({"kind":"literal","value":concrete})
            } else {
                let def = fields
                    .iter()
                    .find(|v| v["name"] == f.name)
                    .ok_or_else(|| format!("field {concrete}.{} is not defined", f.name))?;
                self.shape(&def["type"], &f.sets, n + 1)?
            };
            output.push(json!({"name":f.key,"shape":shape}));
        }
        Ok(json!({"kind":"object","fields":output}))
    }
    fn shape(&self, ty: &Value, sets: &[&'a Value], n: usize) -> Result<Value, String> {
        depth(n)?;
        let nullable = ty["kind"] != "NON_NULL";
        let inner = if nullable { ty } else { &ty["ofType"] };
        let label = inner["name"].as_str().unwrap_or_default();
        let shape = match inner["kind"].as_str() {
            Some("SCALAR") => match label {
                "String" | "ID" => json!({"kind":"string"}),
                "Boolean" => json!({"kind":"boolean"}),
                "Int" | "Float" => json!({"kind":"number"}),
                _ => return Err(format!("custom scalar {label} has unknown serialization")),
            },
            Some("ENUM") => {
                let values = list(&self.ty(label)?["enumValues"])
                    .iter()
                    .map(|v| json!({"kind":"literal","value":v["name"]}))
                    .collect::<Vec<_>>();
                json!({"kind":"union","members":values})
            }
            Some("LIST") => json!({"kind":"array","item":self.shape(&inner["ofType"],sets,n+1)?}),
            _ => self.composite(label, sets, n + 1)?,
        };
        Ok(if nullable {
            json!({"kind":"union","members":[shape,{"kind":"literal","value":null}]})
        } else {
            shape
        })
    }
}

pub(super) fn prove(
    schema: &Value,
    doc: &Value,
    method: &str,
    request: &ObservedGraphqlRequest,
) -> Result<Value, String> {
    for d in list(&doc["directives"]) {
        directive(d)?;
    }
    let definitions = list(&doc["root"]["definitions"]);
    let mut operations = definitions
        .iter()
        .filter(|v| v["kind"] == "OperationDefinition");
    let op = if let Some(label) = request.operation_name.as_deref().filter(|n| !n.is_empty()) {
        operations
            .find(|v| name(v) == label)
            .ok_or_else(|| format!("operation {label} is not present in the document"))?
    } else {
        operations
            .next()
            .filter(|_| operations.next().is_none())
            .ok_or("the document does not select exactly one operation")?
    };
    let action = op["operation"].as_str().unwrap_or_default();
    if action == "subscription" {
        return Err(
            "subscription operations do not have a single GraphQL-over-HTTP response shape".into(),
        );
    }
    if action == "mutation" && method.eq_ignore_ascii_case("GET") {
        return Err("mutation operations cannot execute over GET".into());
    }
    let root = schema[format!("{action}Type")]["name"]
        .as_str()
        .ok_or_else(|| format!("the schema has no {action} root type"))?;
    let ctx = Context {
        sets: list(&doc["sets"]),
        types: list(&schema["types"])
            .iter()
            .filter_map(|ty| Some((ty["name"].as_str()?, ty)))
            .collect(),
        fragments: definitions
            .iter()
            .filter(|v| v["kind"] == "FragmentDefinition")
            .map(|v| (name(v), v))
            .collect(),
    };
    let data = ctx.composite(root, &[&op["selectionSet"]], 0)?;
    Ok(json!({"kind":"object","fields":[{"name":"data","shape":data}]}))
}
