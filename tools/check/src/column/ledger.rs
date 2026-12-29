//! Serde's default map reader silently replaces an earlier observation
//! with the same key. Reject duplicate hosts, findings, series and views.
use super::Series;
use serde::{Deserialize, Deserializer, de};
use std::{collections::BTreeMap, fmt, marker::PhantomData};

pub(super) fn unique<'de, D, V>(reader: D) -> Result<BTreeMap<String, V>, D::Error>
where
    D: Deserializer<'de>,
    V: Deserialize<'de>,
{
    struct Unique<V>(PhantomData<V>);
    impl<'de, V: Deserialize<'de>> de::Visitor<'de> for Unique<V> {
        type Value = BTreeMap<String, V>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("distinct keys in the platform ledger")
        }

        fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut entries = BTreeMap::new();
            while let Some(key) = map.next_key::<String>()? {
                if entries.contains_key(&key) {
                    return Err(de::Error::custom(format!("duplicate ledger key {key}")));
                }
                entries.insert(key, map.next_value()?);
            }
            Ok(entries)
        }
    }
    reader.deserialize_map(Unique(PhantomData))
}

pub(super) fn series<'de, D: Deserializer<'de>>(reader: D) -> Result<Series, D::Error> {
    #[derive(Deserialize)]
    struct Views(#[serde(deserialize_with = "unique")] BTreeMap<String, String>);
    Ok(unique(reader)?
        .into_iter()
        .map(|(key, Views(rows))| (key, rows))
        .collect())
}
