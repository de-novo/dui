//! Expand dotted paths in encounter order. A sole "value" is a wrapper,
//! whereas a length with a unit remains a record.
use super::fact::FactValue;

pub fn plain_fields(value: FactValue) -> FactValue {
    match value {
        FactValue::List(items) => FactValue::List(items.into_iter().map(plain_fields).collect()),
        FactValue::Record(mut fields) if fields.len() == 1 && fields[0].0 == "value" => {
            plain_fields(fields.remove(0).1)
        }
        FactValue::Record(fields) => {
            let mut result = FactValue::Record(vec![]);
            for (name, item) in fields {
                let mut target = &mut result;
                for key in name.split('.') {
                    target = entry(target, key);
                }
                match plain_fields(item) {
                    FactValue::Record(members) => {
                        if !matches!(target, FactValue::Record(_)) {
                            *target = FactValue::Record(vec![])
                        }
                        for (key, value) in members {
                            *entry(target, &key) = value
                        }
                    }
                    other @ (FactValue::Null
                    | FactValue::Number(_)
                    | FactValue::Bool(_)
                    | FactValue::Text(_)
                    | FactValue::List(_)) => *target = other,
                }
            }
            result
        }
        scalar @ (FactValue::Null
        | FactValue::Number(_)
        | FactValue::Bool(_)
        | FactValue::Text(_)) => scalar,
    }
}

fn entry<'a>(record: &'a mut FactValue, name: &str) -> &'a mut FactValue {
    if !matches!(record, FactValue::Record(_)) {
        *record = FactValue::Record(vec![])
    }
    let FactValue::Record(fields) = record else {
        unreachable!()
    };
    let index = fields
        .iter()
        .position(|(key, _)| key == name)
        .unwrap_or_else(|| {
            fields.push((name.to_owned(), FactValue::Null));
            fields.len() - 1
        });
    &mut fields[index].1
}
