//! The tables of rules/input as data: `native.v1.json` says for each native input which model
//! property it writes and with which kind of value.

use super::fact::FactValue;
use serde::Deserialize;
use std::collections::BTreeMap;

/// A value of a table, as its JSON holds it (records keep their order).
pub type TableValue = FactValue;

/// One entry of `rules/input/native.v1.json`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[derive(Default)]
pub struct Rule {
    #[serde(default)]
    pub input: String,
    /// The model property that a single write sets.
    #[serde(default)]
    pub property: Option<String>,
    /// The kind of value the input holds, which a registered area converts.
    #[serde(default)]
    pub kind: Option<String>,
    /// Several writes of one input.
    #[serde(default)]
    pub writes: Option<Vec<TableValue>>,
    /// Constants of the platform by their name or value, and what each means.
    #[serde(default)]
    pub values: Option<TableValue>,
    /// The part of a value that several inputs give together.
    #[serde(default)]
    pub part: Option<String>,
    #[serde(default)]
    pub precedence: Option<f64>,
    #[serde(default)]
    pub factor: Option<f64>,
    #[serde(default)]
    pub add: Option<f64>,
    pub plus: Option<f64>,
    #[serde(alias = "keyword")]
    pub then: Option<String>,
    pub constant: Option<TableValue>,
    #[serde(default)]
    pub range: Option<[f64; 2]>,
    #[serde(default)]
    pub units: Option<Vec<String>>,
    #[serde(default)]
    pub signed: Option<bool>,
    #[serde(default)]
    pub keep_unresolved: Option<bool>,
    /// Where the rule converts only with what stands around the element.
    #[serde(default)]
    pub context: Option<TableValue>,
    /// The other fields, which areas not in Rust yet read.
    #[serde(flatten)]
    pub rest: BTreeMap<String, TableValue>,
}

/// An input that the tables assessed and left out.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Assessed {
    input: String,
    reason: String,
    #[serde(default)]
    affects: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NativeTable {
    entries: Vec<Rule>,
    reasons: BTreeMap<String, String>,
    #[serde(default)]
    unconverted: Vec<Assessed>,
}

const NATIVE: &str = include_str!("../../../../rules/input/native.v1.json");

/// What a table is wrong about.
#[derive(Debug, PartialEq)]
pub enum TableError {
    Unreadable(String),
    Duplicate(String),
    UnknownReason(String),
}

/// The rules by their input, and the assessed inputs with the text of their reason.
#[derive(Debug)]
pub struct Rules {
    rules: BTreeMap<String, Rule>,
    unconverted: BTreeMap<String, String>,
    affected: BTreeMap<String, Vec<String>>,
    reasons: BTreeMap<String, String>,
}

impl Rules {
    pub fn read() -> Result<Rules, TableError> {
        Self::from_table(NATIVE)
    }

    fn from_table(data: &str) -> Result<Rules, TableError> {
        let table: NativeTable = serde_json::from_str(data)
            .map_err(|error| TableError::Unreadable(error.to_string()))?;
        let mut rules = BTreeMap::new();
        for rule in table.entries {
            if rules.contains_key(&rule.input) {
                return Err(TableError::Duplicate(rule.input));
            }
            rules.insert(rule.input.clone(), rule);
        }
        let mut unconverted = BTreeMap::new();
        let mut affected = BTreeMap::new();
        for Assessed {
            input,
            reason,
            affects,
        } in table.unconverted
        {
            if let Some(keys) = affects {
                affected.insert(input.clone(), keys);
            }
            if rules.contains_key(&input) || unconverted.contains_key(&input) {
                return Err(TableError::Duplicate(input));
            }
            let text = table
                .reasons
                .get(&reason)
                .ok_or(TableError::UnknownReason(reason))?;
            unconverted.insert(input, text.clone());
        }
        Ok(Rules {
            rules,
            unconverted,
            affected,
            reasons: table.reasons,
        })
    }

    pub fn rule(&self, input: &str) -> Option<&Rule> {
        self.rules.get(input)
    }

    pub(crate) fn affected(&self, input: &str) -> &[String] {
        self.affected
            .get(input)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    pub(crate) fn reason(&self, key: &str) -> Option<&str> {
        self.reasons.get(key).map(String::as_str)
    }

    pub fn of_kind<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Rule> {
        self.rules
            .values()
            .filter(move |r| r.kind.as_deref() == Some(kind))
    }

    pub fn unconverted(&self, input: &str) -> Option<&str> {
        self.unconverted.get(input).map(String::as_str)
    }

    /// Include list readers and conditional overrides even if no top-level
    /// declaration uses their kind. All alternatives need a registered reader.
    pub fn kinds(&self) -> impl Iterator<Item = &str> {
        self.rules.values().flat_map(|rule| {
            let list = rule.rest.get("list").and_then(|v| v.string("kind"));
            let writes = rule.writes.iter().flatten().flat_map(|write| {
                let overrides = write
                    .at("by")
                    .at("cases")
                    .pairs()
                    .iter()
                    .filter_map(|(_, case)| case.string("kind"));
                write.string("kind").into_iter().chain(overrides)
            });
            rule.kind.as_deref().into_iter().chain(list).chain(writes)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Rules;

    #[test]
    fn coverage_includes_list_and_conditional_readers() {
        let table = Rules::from_table(
            r#"{
          "entries":[{"input":"sample/compound","list":{"kind":"listKind"},
            "writes":[{"kind":"base","by":{"cases":{"a":null,"b":{"kind":"other"}}}}]}],
          "reasons":{}
        }"#,
        )
        .expect("valid table");
        assert_eq!(
            table.kinds().collect::<Vec<_>>(),
            ["listKind", "base", "other"]
        );
    }

    #[test]
    fn assessed_inputs_keep_their_reason_and_affected_properties() {
        let table = Rules::from_table(
            r#"{
          "entries":[], "reasons":{"incomplete":"Missing geometry"},
          "unconverted":[{"input":"sample/position","reason":"incomplete","affects":["left","top"]}]
        }"#,
        )
        .expect("valid table");
        assert_eq!(table.affected("sample/position"), ["left", "top"]);
        assert!(table.affected("sample/unknown").is_empty());
        assert_eq!(table.reason("incomplete"), Some("Missing geometry"));
        assert_eq!(
            table.unconverted("sample/position"),
            table.reason("incomplete")
        );
    }
}
