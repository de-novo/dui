//! Owns the stored keys that can get a sample value: those that the app's own code reads and whose
//! content nothing states.

use super::ObservedStorageRead;
use super::storage::{states_value_of, store_name};
use dui_core::source_model::{Location, SessionRead, SourceModel};

/// One key of a browser store that the source of the app reads.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SampleKey {
    /// The name of the store in the material of an execution.
    pub(crate) store: &'static str,
    pub(crate) key: String,
    /// The place in the source that reads it, as `file:line`.
    pub(crate) read_at: String,
}

impl SampleKey {
    /// The key when the app's own source still reads it and says nothing about its content.
    pub(crate) fn read_by(model: &SourceModel, store: &str, key: &str) -> Option<Self> {
        let read = model.session_reads.iter().find_map(|own| {
            (own.key.as_deref() == Some(key) && store_name(own.mechanism) == Some(store)).then(
                || ObservedStorageRead {
                    mechanism: own.mechanism,
                    key: key.to_owned(),
                    value_type: None,
                },
            )
        })?;
        sample_keys(model, &[read]).pop()
    }

    pub(crate) fn is_read_by(&self, read: &ObservedStorageRead) -> bool {
        store_name(read.mechanism) == Some(self.store) && read.key == self.key
    }

    pub(crate) fn name(&self) -> String {
        format!("{}.{}", self.store, self.key)
    }
}

/// Whether the source at `location` belongs to an installed package, where Node resolves them.
fn is_installed(location: &Location) -> bool {
    location.file.split('/').any(|part| part == "node_modules")
}

/// Where the app's own source reads the same key. The libraries of the app read stores too; what
/// they look for is theirs.
pub(super) fn own_read<'a>(
    model: &'a SourceModel,
    read: &ObservedStorageRead,
) -> Option<&'a SessionRead> {
    model.session_reads.iter().find(|own| {
        own.mechanism as u8 == read.mechanism as u8
            && own.key.as_deref() == Some(read.key.as_str())
            && !is_installed(&own.location)
    })
}

/// The keys among `reads` that can get a sample.
pub(crate) fn sample_keys(model: &SourceModel, reads: &[ObservedStorageRead]) -> Vec<SampleKey> {
    let mut keys: Vec<SampleKey> = Vec::new();
    for read in reads {
        if let Some(own) = own_read(model, read)
            && let Some(store) = store_name(read.mechanism)
            && !states_value_of(model, read)
        {
            let key = SampleKey {
                store,
                key: read.key.clone(),
                read_at: format!("{}:{}", own.location.file, own.location.line),
            };
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::sample_keys;
    use crate::session_state::ObservedStorageRead;
    use dui_core::source_model::{SessionReadMechanism, SourceModel};
    use serde_json::json;

    #[test]
    fn only_what_the_app_itself_reads_gets_a_sample() {
        let read = |file: &str, key: &str, line: u32| {
            json!({"id":format!("{file}#{key}"),"mechanism":"localStorage","key":key,
                "consumerType":{"kind":"unknown"},"origin":"syntax",
                "location":{"file":file,"line":line,"column":1,"start":0,"end":1}})
        };
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,"extractor":{"name":"test","version":"1"},"files":[],"components":[],
            "sessionReads":[
                read("src/auth.ts", "account", 7),
                read("web/node_modules/lib/store.js", "lib.cache", 9),
            ]
        }))
        .expect("model");
        let observed = |key: &str| ObservedStorageRead {
            mechanism: SessionReadMechanism::LocalStorage,
            key: key.into(),
            value_type: None,
        };
        let reads = ["lib.cache", "account", "account", "unknown"].map(observed);
        let keys = sample_keys(&model, &reads);
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].name(), "storage.account");
        assert_eq!(keys[0].read_at, "src/auth.ts:7");
    }
}
