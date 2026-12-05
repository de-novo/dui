//! Pure translation of official TypeScript checker shapes into schema-v1 overlay facts.
//! The checker output is data input to this module; no compiler or filesystem is accessed here.
use dui_core::source_model::{Expr, ItemSchema, Location, Origin, SlotKind, SourceModel, TypeRef};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SemanticOverlayReport {
    pub typed_slots: usize,
    pub singleton_values: usize,
    pub item_schemas: usize,
}

fn type_from_shape(
    shape: &Value,
    depth: usize,
    schemas: &mut BTreeMap<String, ItemSchema>,
    schema_id: &str,
    location: &Location,
) -> Option<TypeRef> {
    if depth > 6 {
        return None;
    }
    match shape.get("kind").and_then(Value::as_str)? {
        "boolean" => Some(TypeRef::Boolean),
        "string" => Some(TypeRef::String),
        "number" => Some(TypeRef::Number),
        "literal" => shape.get("value").cloned().map(|value| TypeRef::Enum {
            values: vec![value],
        }),
        "union" => {
            let mut values = Vec::new();
            for member in shape.get("members")?.as_array()? {
                if member.get("kind").and_then(Value::as_str) != Some("literal") {
                    return None;
                }
                values.push(member.get("value")?.clone());
            }
            values.sort_by_key(|value| serde_json::to_string(value).unwrap_or_default());
            values.dedup_by(|left, right| {
                serde_json::to_string(left).ok() == serde_json::to_string(right).ok()
            });
            (!values.is_empty()).then_some(TypeRef::Enum { values })
        }
        "array" => Some(TypeRef::Array {
            item: Box::new(type_from_shape(
                shape.get("item")?,
                depth + 1,
                schemas,
                schema_id,
                location,
            )?),
        }),
        "object" => {
            let mut fields = Vec::new();
            for field in shape.get("fields")?.as_array()? {
                let name = field.get("name")?.as_str()?;
                if name.is_empty()
                    || fields
                        .iter()
                        .any(|field: &dui_core::source_model::Field| field.name == name)
                {
                    return None;
                }
                let nested_id = format!("{schema_id}.{name}");
                fields.push(dui_core::source_model::Field {
                    name: name.into(),
                    ty: type_from_shape(
                        field.get("shape")?,
                        depth + 1,
                        schemas,
                        &nested_id,
                        location,
                    )
                    .unwrap_or(TypeRef::Unknown { text: None }),
                    optional: field
                        .get("optional")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                });
            }
            if fields.len() > 64 {
                return None;
            }
            schemas.insert(
                schema_id.to_owned(),
                ItemSchema {
                    id: schema_id.to_owned(),
                    name: schema_id
                        .rsplit(['#', '.'])
                        .next()
                        .unwrap_or(schema_id)
                        .into(),
                    fields,
                    origin: Origin::Compiler,
                    location: location.clone(),
                },
            );
            Some(TypeRef::Object {
                schema: schema_id.to_owned(),
            })
        }
        _ => None,
    }
}

fn opaque(expr: &Expr) -> bool {
    matches!(expr, Expr::Opaque { .. })
}

fn singleton(shape: &Value) -> Option<Value> {
    match shape.get("kind").and_then(Value::as_str)? {
        "literal" => shape.get("value").cloned(),
        "union" => {
            let members = shape.get("members")?.as_array()?;
            if members.len() == 1
                && members[0].get("kind").and_then(Value::as_str) == Some("literal")
            {
                members[0].get("value").cloned()
            } else {
                None
            }
        }
        _ => None,
    }
}

fn compiler_shapes(oracle: &Value) -> BTreeMap<String, Value> {
    let mut shapes = BTreeMap::new();
    if let Some(rows) = oracle.get("inputTypes").and_then(Value::as_array) {
        for row in rows {
            if let (Some(id), Some(shape)) =
                (row.get("id").and_then(Value::as_str), row.get("shape"))
            {
                shapes.insert(id.to_owned(), shape.clone());
            }
        }
    }
    shapes
}

/// Apply a batched compiler answer to the syntax scaffold. Unknown, unsupported, recursive
/// or oversized shapes never replace syntax facts. Props only receive types; a singleton
/// literal may initialize a non-prop runtime slot whose syntax value is absent or opaque.
pub fn apply_semantic_overlay(model: &mut SourceModel, oracle: &Value) -> SemanticOverlayReport {
    let shapes = compiler_shapes(oracle);
    let mut schemas = BTreeMap::new();
    let mut planned: Vec<(String, TypeRef, Option<Value>)> = Vec::new();
    for component in &model.components {
        for slot in &component.slots {
            let Some(shape) = shapes.get(&slot.id) else {
                continue;
            };
            let schema_id = format!("compiler:{}", slot.id);
            if let Some(ty) = type_from_shape(shape, 0, &mut schemas, &schema_id, &slot.location) {
                let singleton = (!matches!(slot.kind, SlotKind::Prop)
                    && slot.initial.as_ref().is_none_or(opaque))
                .then(|| singleton(shape))
                .flatten();
                if ty != slot.ty || singleton.is_some() {
                    planned.push((slot.id.clone(), ty, singleton));
                }
            }
        }
    }
    if planned.is_empty() {
        return SemanticOverlayReport::default();
    }
    model.item_schemas.extend(schemas.into_values());
    model
        .item_schemas
        .sort_by(|left, right| left.id.cmp(&right.id));
    model
        .item_schemas
        .dedup_by(|right, left| left.id == right.id);
    let mut report = SemanticOverlayReport {
        item_schemas: 0,
        typed_slots: 0,
        singleton_values: 0,
    };
    for component in &mut model.components {
        for slot in &mut component.slots {
            let Some(index) = planned.iter().position(|(id, _, _)| id == &slot.id) else {
                continue;
            };
            let (_, ty, initial) = planned.swap_remove(index);
            let had_value = slot.initial.as_ref().is_some_and(|expr| !opaque(expr));
            slot.ty = ty;
            if let Some(value) = initial {
                slot.initial = Some(Expr::Literal { value });
            }
            slot.origin = Origin::Compiler;
            report.typed_slots += 1;
            if !had_value && slot.initial.as_ref().is_some_and(|expr| !opaque(expr)) {
                report.singleton_values += 1;
            }
        }
    }
    report.item_schemas = model
        .item_schemas
        .iter()
        .filter(|schema| schema.origin == Origin::Compiler)
        .count();
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn location() -> Location {
        Location {
            file: "src/App.tsx".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        }
    }

    #[test]
    fn translates_literal_domains_and_object_shapes() {
        let mut schemas = BTreeMap::new();
        let object = json!({"kind":"object","fields":[
            {"name":"enabled","optional":false,"shape":{"kind":"union","members":[
                {"kind":"literal","value":false},{"kind":"literal","value":true}
            ]}},
            {"name":"items","optional":true,"shape":{"kind":"array","item":{"kind":"string"}}}
        ]});
        let ty = type_from_shape(&object, 0, &mut schemas, "compiler:app", &location())
            .expect("object type");
        assert_eq!(
            ty,
            TypeRef::Object {
                schema: "compiler:app".into()
            }
        );
        let schema = &schemas["compiler:app"];
        assert_eq!(schema.origin, Origin::Compiler);
        assert_eq!(
            schema.fields[0].ty,
            TypeRef::Enum {
                values: vec![json!(false), json!(true)]
            }
        );
        assert!(schema.fields[1].optional);
    }

    #[test]
    fn compound_union_stays_unknown() {
        let mut schemas = BTreeMap::new();
        let union = json!({"kind":"union","members":[
            {"kind":"literal","value":null},
            {"kind":"object","fields":[]}
        ]});
        assert!(type_from_shape(&union, 0, &mut schemas, "compiler:app", &location()).is_none());
    }
}
