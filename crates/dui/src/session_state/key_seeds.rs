//! Owns the value that a storage key gets, from what the project proves about it.

use super::shape_values::{object_shape_value, scalar_shape_value};
use dui_core::source_model::{
    Origin, SessionRead, SessionShapeProofKind, SessionWrite, SourceModel,
};
use serde_json::Value;
use std::collections::BTreeMap;

/// Canonical JSON serialization of the deterministic mock for a compiler-proven shape.
/// The value is what the platform JSON serializer would have stored for that type. A text of
/// which only the type is known has none.
fn canonical_seed_json(shape: &Value, key: &str) -> Option<String> {
    if admits_any_text(shape) && !is_structured_shape(shape) {
        return None;
    }
    let value = crate::source_inputs::canonical_representative_value(shape, key)?;
    serde_json::to_string(&value).ok()
}

pub(super) enum WriterProof<'a> {
    Consistent(&'a SessionWrite),
    Conflicting,
}

/// Writer shapes proven for each key. Conflicting shapes for one key are not a proof:
/// the key gets no value rather than that of one write chosen arbitrarily.
pub(super) fn writer_proofs(model: &SourceModel) -> BTreeMap<(u8, String), WriterProof<'_>> {
    let mut grouped: BTreeMap<(u8, String), Vec<&SessionWrite>> = BTreeMap::new();
    for write in &model.session_writes {
        grouped
            .entry((write.mechanism as u8, write.key.clone()))
            .or_default()
            .push(write);
    }
    grouped
        .into_iter()
        .filter_map(|(key, mut writes)| {
            writes.sort_by(|left, right| {
                left.location
                    .file
                    .cmp(&right.location.file)
                    .then_with(|| left.location.start.cmp(&right.location.start))
                    .then_with(|| left.id.cmp(&right.id))
            });
            let first = *writes.first()?;
            let proof = if writes
                .iter()
                .all(|write| write.value_shape == first.value_shape)
            {
                WriterProof::Consistent(first)
            } else {
                WriterProof::Conflicting
            };
            Some((key, proof))
        })
        .collect()
}

fn proof_kind_label(kind: SessionShapeProofKind) -> &'static str {
    match kind {
        SessionShapeProofKind::TypeGuard => "type guard",
        SessionShapeProofKind::AnnotatedBinding => "annotated binding",
        SessionShapeProofKind::Assertion => "assertion",
        SessionShapeProofKind::ReturnType => "return type",
        SessionShapeProofKind::LiteralComparison => "literal comparison",
    }
}

fn writer_seed(write: &SessionWrite, key: &str) -> Option<(String, String)> {
    let json = canonical_seed_json(&write.value_shape, key)?;
    Some((
        json,
        format!(
            "compiler writer shape at {}:{}",
            write.location.file, write.location.line
        ),
    ))
}

/// Whether the type allows any text, which says nothing about what the app stores.
fn admits_any_text(shape: &Value) -> bool {
    match shape.get("kind").and_then(Value::as_str) {
        Some("string") => true,
        Some("union") => shape
            .get("members")
            .and_then(Value::as_array)
            .is_some_and(|members| members.iter().any(admits_any_text)),
        _ => false,
    }
}

/// The text a scalar type narrower than a string puts in the storage.
fn stored_scalar(shape: &Value) -> Option<String> {
    if admits_any_text(shape) {
        return None;
    }
    let scalar = scalar_shape_value(shape)?;
    Some(
        scalar
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| scalar.to_string()),
    )
}

fn is_structured_shape(shape: &Value) -> bool {
    match shape.get("kind").and_then(Value::as_str) {
        Some("object") | Some("array") => true,
        Some("union") => shape
            .get("members")
            .and_then(Value::as_array)
            .is_some_and(|members| members.iter().any(is_structured_shape)),
        _ => false,
    }
}

/// Seed proven by one read fact's `consumerShapeProof`. Type-guard proofs always go
/// through the platform JSON parser, so their canonical seed is valid JSON for any
/// representable shape; other reader proofs serialize structured shapes (objects, arrays,
/// or unions containing them such as `User | null`) as canonical JSON and keep narrower
/// scalar proofs as raw strings.
fn proven_reader_seed<'a>(read: &'a SessionRead, key: &str) -> Option<(String, String, &'a Value)> {
    let proof = read.consumer_shape_proof.as_ref()?;
    let shape = read.consumer_shape.as_ref()?;
    let value = if proof.kind == SessionShapeProofKind::TypeGuard || is_structured_shape(shape) {
        canonical_seed_json(shape, key)?
    } else {
        stored_scalar(shape)?
    };
    Some((
        value,
        format!(
            "compiler {} shape at {}:{}",
            proof_kind_label(proof.kind),
            proof.location.file,
            proof.location.line
        ),
        shape,
    ))
}

pub(super) fn deduplicated_reads_by_key(
    model: &SourceModel,
) -> BTreeMap<(u8, String), Vec<&SessionRead>> {
    let mut seen = BTreeMap::<(String, u32, u8), &SessionRead>::new();
    for read in &model.session_reads {
        let location_key = (
            read.location.file.clone(),
            read.location.start,
            read.mechanism as u8,
        );
        seen.entry(location_key)
            .and_modify(|existing| {
                if existing.origin != Origin::Compiler && read.origin == Origin::Compiler {
                    *existing = read;
                }
            })
            .or_insert(read);
    }
    let mut by_key = BTreeMap::<(u8, String), Vec<&SessionRead>>::new();
    for read in seen.into_values() {
        let Some(key) = read
            .key
            .as_deref()
            .filter(|key| !key.is_empty() && key.len() <= 160)
        else {
            continue;
        };
        by_key
            .entry((read.mechanism as u8, key.to_owned()))
            .or_default()
            .push(read);
    }
    by_key
}

pub(super) enum SeedOrigin<'a> {
    /// A place in the source that proves the shape of the value.
    Proof(String),
    /// The type of the variable that receives the value. The app does not check it.
    ReaderType {
        type_source: &'static str,
        read: &'a SessionRead,
    },
}

pub(super) struct KeySeed<'a> {
    pub(super) value: String,
    pub(super) origin: SeedOrigin<'a>,
}

impl<'a> KeySeed<'a> {
    fn proven((value, source): (String, String)) -> Self {
        Self {
            value,
            origin: SeedOrigin::Proof(source),
        }
    }

    pub(super) fn is_proven(&self) -> bool {
        match self.origin {
            SeedOrigin::Proof(_) => true,
            SeedOrigin::ReaderType { .. } => false,
        }
    }
}

/// The value one `(mechanism, key)` pair gets, or none when nothing in the source says what the
/// app stores there: a bare string type, no fact at all, or facts that contradict each other.
/// Static derivation, runtime-observed derivation, and redirect-edge proof checks all consult
/// this single function so they can never disagree.
pub(super) fn key_seed<'a>(
    writer: Option<&WriterProof<'a>>,
    reads: &[&'a SessionRead],
    key: &str,
) -> Option<KeySeed<'a>> {
    match writer {
        Some(WriterProof::Conflicting) => return None,
        Some(WriterProof::Consistent(write)) => {
            if let Some(seed) = writer_seed(write, key) {
                return Some(KeySeed::proven(seed));
            }
        }
        None => {}
    }
    let mut proven_readers = reads
        .iter()
        .filter_map(|read| proven_reader_seed(read, key));
    if let Some((value, source, shape)) = proven_readers.next() {
        return proven_readers
            .all(|(_, _, other)| other == shape)
            .then(|| KeySeed::proven((value, source)));
    }
    let read = reads
        .iter()
        .copied()
        .find(|read| read.origin == Origin::Compiler)
        .or_else(|| reads.first().copied())?;
    let (value, type_source) = typed_session_value(read)?;
    Some(KeySeed {
        value,
        origin: SeedOrigin::ReaderType { type_source, read },
    })
}

/// A value of the type that the reader gives the key.
///
/// A `string`, alone or with other scalars, is the storage API's own return type. It says nothing
/// about the content, so it gives no value.
fn typed_session_value(read: &SessionRead) -> Option<(String, &'static str)> {
    let shape = read.consumer_shape.as_ref()?;
    if is_structured_shape(shape)
        && let Some(value) = object_shape_value(shape, 0, 0)
    {
        return Some((
            serde_json::to_string(&value).ok()?,
            "checker consumer object type",
        ));
    }
    Some((stored_scalar(shape)?, "checker consumer scalar type"))
}
