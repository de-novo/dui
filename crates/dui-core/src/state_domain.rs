//! Closed scalar choices supplied by a type oracle. A value's membership alone
//! says nothing about its reachability or its relationship to another slot.
use serde::Serialize;
use serde_json::{Value, json};

/// A nonempty, canonical set. Only the checked constructor can create one.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct FiniteDomain(Vec<Value>);

fn literal(shape: &Value) -> Option<&Value> {
    let fields = shape.as_object()?;
    if fields.len() != 2 || fields.get("kind")? != "literal" {
        return None;
    }
    fields
        .get("value")
        .filter(|v| !v.is_object() && !v.is_array())
}

impl FiniteDomain {
    /// Read the common type shape. Reject the entire union if even one member
    /// is unknown, open, or malformed. A partial list would imply a false bound.
    pub fn from_shape(shape: &Value) -> Option<Self> {
        let fields = shape.as_object()?;
        let values = match fields.get("kind")?.as_str()? {
            "boolean" if fields.len() == 1 => vec![json!(false), json!(true)],
            "literal" => vec![literal(shape)?.clone()],
            "union" if fields.len() == 2 => fields
                .get("members")?
                .as_array()?
                .iter()
                .map(|member| literal(member).cloned())
                .collect::<Option<Vec<_>>>()?,
            _ => return None,
        };
        Self::canonical(values)
    }

    /// The caller establishes which strings are eligible, e.g. using language
    /// declarations. An empty collection supplies no domain evidence.
    pub fn from_strings(values: impl IntoIterator<Item = String>) -> Option<Self> {
        Self::canonical(values.into_iter().map(Value::String).collect())
    }

    fn canonical(mut values: Vec<Value>) -> Option<Self> {
        // Match the canonical JSON ordering used for measured input generation.
        values.sort_by_cached_key(Value::to_string);
        values.dedup();
        (!values.is_empty()).then_some(Self(values))
    }

    pub fn contains(&self, value: &Value) -> bool {
        self.0.contains(value)
    }

    pub fn values(&self) -> &[Value] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finite_domains_are_canonical_and_keep_scalar_types() {
        let mut members = vec![
            json!({"kind":"literal","value":"wide"}),
            json!({"kind":"literal","value":"mobile"}),
            json!({"kind":"literal","value":"medium"}),
            json!({"kind":"literal","value":"mobile"}),
        ];
        let union = |items: &[Value]| {
            FiniteDomain::from_shape(&json!({"kind":"union","members":items})).expect("domain")
        };
        let domain = union(&members);
        assert_eq!(
            FiniteDomain::from_strings(["wide", "mobile", "medium", "wide"].map(String::from)),
            Some(domain.clone())
        );
        assert_eq!(FiniteDomain::from_strings([]), None);
        members.reverse();
        assert_eq!(domain, union(&members));
        assert_eq!(
            domain.values(),
            &[json!("medium"), json!("mobile"), json!("wide")]
        );
        assert!(domain.contains(&json!("mobile")));
        assert!(!domain.contains(&json!("desktop")));
        let boolean = FiniteDomain::from_shape(&json!({"kind":"boolean"})).expect("boolean");
        assert_eq!(json!(boolean), json!([false, true]));
        assert!(!boolean.contains(&json!("true")));
        for value in [json!(null), json!(0), json!(""), json!(true)] {
            let singleton = FiniteDomain::from_shape(&json!({"kind":"literal","value":value}))
                .expect("literal");
            assert_eq!(singleton.values(), &[value]);
        }
    }

    #[test]
    fn open_or_malformed_members_never_give_partial_domains() {
        for invalid in [
            json!({"kind":"unknown"}),
            json!({"kind":"string"}),
            json!({"kind":"number"}),
            json!({"kind":"object"}),
            json!({"kind":"union","members":[]}),
            json!({"kind":"union","members":{}}),
            json!({"kind":"boolean","value":true}),
            json!({"kind":"literal"}),
            json!({"kind":"literal","value":{}}),
            json!({"kind":"literal","value":[]}),
            json!({"kind":"literal","value":"en","open":true}),
        ] {
            assert!(FiniteDomain::from_shape(&invalid).is_none());
            let mixed = json!({"kind":"union","members":[{"kind":"literal","value":null},invalid]});
            assert!(FiniteDomain::from_shape(&mixed).is_none());
        }
    }
}
