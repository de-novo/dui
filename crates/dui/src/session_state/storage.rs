//! Owns the sessions derived from what the source and a run read.

use super::key_seeds::{KeySeed, SeedOrigin, deduplicated_reads_by_key, key_seed, writer_proofs};
use super::{DerivedSession, ObservedStorageRead, samples::own_read};
use dui_core::source_model::{SessionReadMechanism, SourceModel};
use std::collections::{BTreeMap, BTreeSet};

/// The name of a store in the material of an execution. A read of the whole cookie text names
/// no key, so it has none.
pub(super) fn store_name(mechanism: SessionReadMechanism) -> Option<&'static str> {
    match mechanism {
        SessionReadMechanism::LocalStorage => Some("storage"),
        SessionReadMechanism::SessionStorage => Some("sessionStorage"),
        SessionReadMechanism::CookieStore => Some("cookies"),
        SessionReadMechanism::DocumentCookie => None,
    }
}

impl DerivedSession {
    fn insert(
        &mut self,
        mechanism: SessionReadMechanism,
        key: &str,
        value: String,
        provenance: String,
    ) {
        let target = match mechanism {
            SessionReadMechanism::LocalStorage => &mut self.storage,
            SessionReadMechanism::SessionStorage => &mut self.session_storage,
            SessionReadMechanism::CookieStore => &mut self.cookies,
            SessionReadMechanism::DocumentCookie => return,
        };
        target.insert(key.to_owned(), value);
        if let Some(store) = store_name(mechanism) {
            self.provenance.insert(format!("{store}.{key}"), provenance);
        }
    }

    fn unless_empty(self) -> Option<Self> {
        (!self.provenance.is_empty()).then_some(self)
    }
}

/// Derive deterministic session values exclusively from source-model facts reported by the
/// language adapter. A read with an unresolved key, or of a key whose content no fact states,
/// gets no value.
pub fn derive_storage_session(model: &SourceModel) -> Option<DerivedSession> {
    let mut derived = DerivedSession::default();
    let writers = writer_proofs(model);
    for (lookup_key, reads) in deduplicated_reads_by_key(model) {
        let Some(first) = reads.first() else {
            continue;
        };
        let key = &lookup_key.1;
        let Some(seed) = key_seed(writers.get(&lookup_key), &reads, key) else {
            continue;
        };
        let provenance = match seed.origin {
            SeedOrigin::Proof(source) => format!("mock: {source}"),
            SeedOrigin::ReaderType { type_source, read } => format!(
                "mock: {type_source} for key read at {}:{} ({:?})",
                read.location.file, read.location.line, read.origin
            ),
        };
        derived.insert(first.mechanism, key, seed.value, provenance);
    }
    derived.unless_empty()
}

/// The value the source states for one key, if any.
fn seed_of_key<T>(
    model: &SourceModel,
    mechanism: SessionReadMechanism,
    key: &str,
    take: impl FnOnce(KeySeed<'_>) -> T,
) -> Option<T> {
    let writers = writer_proofs(model);
    let reads_by_key = deduplicated_reads_by_key(model);
    let lookup_key = (mechanism as u8, key.to_owned());
    let reads = reads_by_key.get(&lookup_key).map_or(&[][..], Vec::as_slice);
    key_seed(writers.get(&lookup_key), reads, key).map(take)
}

/// Whether the source states what the key of `read` holds.
pub(super) fn states_value_of(model: &SourceModel, read: &ObservedStorageRead) -> bool {
    seed_of_key(model, read.mechanism, read.key.trim(), |_| ()).is_some()
}

/// The keys among `reads` for which the source states no value, as `<store>.<key>`. Those that the
/// app's own source reads come first.
pub(crate) fn unstated_keys(model: &SourceModel, reads: &[ObservedStorageRead]) -> Vec<String> {
    let keys: BTreeSet<(bool, String)> = reads
        .iter()
        .filter(|read| !states_value_of(model, read))
        .filter_map(|read| {
            let name = format!("{}.{}", store_name(read.mechanism)?, read.key);
            Some((own_read(model, read).is_none(), name))
        })
        .collect();
    keys.into_iter().map(|(_, name)| name).collect()
}

/// Whether the model carries a compiler proof backing the seeded value shape of one
/// storage key: a consistent writer shape with a representable canonical seed, or one
/// consistent consumer shape established at a source proof site (`typeGuard`,
/// `annotatedBinding`, `assertion`, `returnType`, `literalComparison`). Conflicting
/// writer shapes or conflicting reader proofs are not proofs. A gate that rejects a value
/// without a proof says nothing about the values the application actually writes.
pub(crate) fn storage_key_shape_proven(
    model: &SourceModel,
    mechanism: SessionReadMechanism,
    key: &str,
) -> bool {
    seed_of_key(model, mechanism, key, |seed| seed.is_proven()) == Some(true)
}

fn retain_observed_values(
    values: &BTreeMap<String, String>,
    mechanism: SessionReadMechanism,
    observed: &BTreeSet<(u8, String)>,
) -> BTreeMap<String, String> {
    values
        .iter()
        .filter(|(key, _)| observed.contains(&(mechanism as u8, (*key).to_string())))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// Keep statically derived seed values only for keys the confined execution observed.
/// The caller supplies the already-conservative observation set (for redirect recovery,
/// keys read absent and never read present); provenance survives only with its key.
pub fn filter_derived_session_to_observed_keys(
    derived: &DerivedSession,
    observed_reads: &[ObservedStorageRead],
) -> DerivedSession {
    let observed = observed_reads
        .iter()
        .map(|read| (read.mechanism as u8, read.key.clone()))
        .collect::<BTreeSet<_>>();
    let mut filtered = DerivedSession {
        storage: retain_observed_values(
            &derived.storage,
            SessionReadMechanism::LocalStorage,
            &observed,
        ),
        session_storage: retain_observed_values(
            &derived.session_storage,
            SessionReadMechanism::SessionStorage,
            &observed,
        ),
        cookies: retain_observed_values(
            &derived.cookies,
            SessionReadMechanism::CookieStore,
            &observed,
        ),
        provenance: BTreeMap::new(),
    };
    for (compound_key, provenance) in &derived.provenance {
        let Some((field, key)) = compound_key.split_once('.') else {
            continue;
        };
        let retained = match field {
            "storage" => filtered.storage.contains_key(key),
            "sessionStorage" => filtered.session_storage.contains_key(key),
            "cookies" => filtered.cookies.contains_key(key),
            _ => false,
        };
        if retained {
            filtered
                .provenance
                .insert(compound_key.clone(), provenance.clone());
        }
    }
    filtered
}

/// Derive values for keys the confined execution actually read, from what the source states about
/// the same key. A key that only the run knows gets no value.
pub fn derive_observed_storage_session(
    model: &SourceModel,
    observed_reads: &[ObservedStorageRead],
) -> Option<DerivedSession> {
    let mut derived = DerivedSession::default();
    for observed in observed_reads {
        let key = observed.key.trim();
        let seeded = seed_of_key(model, observed.mechanism, key, |seed| {
            let provenance = match seed.origin {
                SeedOrigin::Proof(source) => {
                    format!("mock: {source} for runtime-observed key read")
                }
                SeedOrigin::ReaderType { type_source, read } => format!(
                    "mock: {type_source} for runtime-observed key read; static type read at {}:{}",
                    read.location.file, read.location.line
                ),
            };
            (seed.value, provenance)
        });
        if let Some((value, provenance)) = seeded {
            derived.insert(observed.mechanism, key, value, provenance);
        }
    }
    derived.unless_empty()
}
