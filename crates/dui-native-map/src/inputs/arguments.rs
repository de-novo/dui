//! A binding may accept more fields than it reads. Only the fields it
//! reads identify which SDK object to unpack, in declaration order.
use super::{F, Inputs};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Serialize)]
pub struct Arguments<'a> {
    fit: Option<Vec<&'a str>>,
    allowed: BTreeSet<&'a str>,
}

impl Inputs {
    pub fn arguments(&self, defining: &str) -> Option<Arguments<'_>> {
        let rule = self.registry.rule(defining)?;
        let writes = rule.writes.as_ref()?;
        let rest = |key: &str| rule.rest.get(key).unwrap_or(&F::Null);
        let mut fields = vec![];
        let mut allowed = BTreeSet::new();
        for write in writes {
            fields.extend(write.string("field"));
            fields.extend(
                write
                    .at("fields")
                    .pairs()
                    .iter()
                    .filter_map(|(_, v)| v.text()),
            );
            fields.extend(write.at("when").string("field"));
            allowed.extend(write.string("equal"));
            allowed.extend(write.at("needs").pairs().iter().map(|(k, _)| k.as_str()));
        }
        let named = !fields.is_empty();
        fields.extend(rest("accepts").pairs().iter().map(|(k, _)| k.as_str()));
        fields.extend(rest("ignore").items().iter().filter_map(F::text));
        allowed.extend(fields.iter().copied());
        for alternatives in rest("required").items() {
            allowed.extend(alternatives.text());
            allowed.extend(alternatives.items().iter().filter_map(F::text));
        }
        for change in rest("substitute").items() {
            allowed.extend(change.string("field"));
            allowed.extend(change.at("when").string("field"));
        }
        let mut seen = BTreeSet::new();
        fields.retain(|s| seen.insert(*s));
        Some(Arguments {
            fit: named.then_some(fields),
            allowed,
        })
    }
}
