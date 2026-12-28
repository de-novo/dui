//! File API §8. Each execution gets a private rules instance. No host URL,
//! file, clock or application random number is involved in this registry.
//! https://w3c.github.io/FileAPI/#url
use super::protocol::protocol;
use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
};

#[path = "blob_urls/fetch.rs"]
mod fetch;
#[path = "blob_urls/request.rs"]
pub mod request;

protocol! {
    DOCUMENT = 1, WORKER = 2, CREATE = 3, ACQUIRE = 4, REVOKE = 5,
    DISPOSE = 6, FETCH = 7, SCRIPT = 8, CLASSIC_ENTRY = 9,
    BUILD_ORIGIN = 10, RANGE_GUARD = 11,
    BODY_VALUE = 12, FLAG_VALUE = 13, HEADER_LIST = 14, SIGNAL_VALUE = 15,
    TEXT_VALUE = 16, OBJECT_VALUE = 17, REFERRER_VALUE = 18, REFERRER_ORIGIN = 19,
    FAILED = 0, UNAVAILABLE = 1, DISPOSED = 2, LIMITED = 3, OK = 200, PARTIAL = 206,
}

// Revocation releases the live handle, but a Request can still hold it.
// Charge issuance and reads cumulatively so collection timing cannot change
// admission. Empty objects and repeated reads are bounded separately.
const OWNERS: usize = 1024;
const ENTRIES: usize = 8192;
const BYTES: usize = 8 * 1024 * 1024;
const READS: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Key {
    Origin(Rc<str>),
    // Two unrelated opaque origins both serialize as "null".
    Opaque(u32),
}

impl Key {
    fn serialized(&self) -> &str {
        match self {
            Self::Origin(origin) => origin,
            Self::Opaque(_) => "null",
        }
    }
}

struct Owner {
    key: Key,
    disposed: bool,
}

struct Entry {
    creator: u32,
    size: usize,
}

#[derive(Default)]
pub struct Store {
    seed: u32,
    owners: Vec<Owner>,
    // A lookup requires a live name. An acquired read retains its entry
    // index and the caller still has to satisfy the entry's storage key.
    names: BTreeMap<String, u32>,
    entries: Vec<Entry>,
    issued: usize,
    metadata: usize,
    reads: usize,
    delivered: usize,
}

fn index(id: u32) -> usize {
    id.wrapping_sub(1) as usize
}

impl Store {
    fn key(&self, owner: u32) -> Option<&Key> {
        self.owners
            .get(index(owner))
            .filter(|o| !o.disposed)
            .map(|o| &o.key)
    }

    fn register(&mut self, parent: u32, worker: bool, seed: u32, facts: &str) -> Option<u32> {
        if self.owners.len() >= OWNERS || (parent != 0 && self.key(parent).is_none()) {
            return None;
        }
        let id = self.owners.len() as u32 + 1;
        let key = if worker {
            self.key(parent)?.clone()
        } else {
            // Location supplies the serialized origin. An about:blank or
            // srcdoc frame inherits the creator unless sandboxed.
            let mut fields = facts.splitn(3, '\0');
            let origin = fields.next()?;
            let address = fields.next()?;
            let sandbox = fields.next();
            if sandbox.is_some_and(|flags| {
                !flags
                    .split_ascii_whitespace()
                    .any(|s| s.eq_ignore_ascii_case("allow-same-origin"))
            }) {
                Key::Opaque(id)
            } else if parent != 0 && matches!(address, "about:blank" | "about:srcdoc") {
                self.key(parent)?.clone()
            } else if origin == "null" {
                Key::Opaque(id)
            } else if origin.is_empty() || origin.len() > 2048 {
                return None;
            } else {
                Key::Origin(origin.into())
            }
        };
        if id == 1 {
            self.seed = seed;
        }
        self.owners.push(Owner {
            key,
            disposed: false,
        });
        Some(id)
    }

    // Deterministic UUID-shaped names for reproducible execution. The
    // storage key and private entry are the authority to read, never the
    // spelling of the UUID. Mix a separate domain for each half.
    fn name(&self, id: u32, origin: &str) -> String {
        let word = |domain: u8| {
            let mut hash = DefaultHasher::new();
            ("dui blob", domain, self.seed, origin, id).hash(&mut hash);
            hash.finish()
        };
        let (a, b) = (word(0), word(1));
        format!(
            "blob:{origin}/{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
            a >> 32,
            a >> 16 & 0xffff,
            a & 0xfff,
            b >> 48 & 0x3fff | 0x8000,
            b & 0xffff_ffff_ffff,
        )
    }

    fn create(&mut self, owner: u32, size: usize, mime: usize) -> Option<(u32, String)> {
        if self.entries.len() >= ENTRIES || size > BYTES - self.issued {
            return None;
        }
        let id = self.entries.len() as u32 + 1;
        let name = self.name(id, self.key(owner)?.serialized());
        let cost = name.len().checked_add(mime)?;
        if cost > BYTES - self.metadata {
            return None;
        }
        self.entries.push(Entry {
            creator: owner,
            size,
        });
        self.names.insert(name.clone(), id);
        self.issued += size;
        self.metadata += cost;
        Some((id, name))
    }

    fn authorized(&self, owner: u32, id: u32) -> Option<&Entry> {
        let entry = self.entries.get(index(id))?;
        let creator = self.owners.get(index(entry.creator))?;
        (self.key(owner)? == &creator.key).then_some(entry)
    }

    fn acquire(&self, owner: u32, href: &str) -> Option<u32> {
        let name = href.split_once('#').map_or(href, |(name, _)| name);
        let id = *self.names.get(name)?;
        self.authorized(owner, id)?;
        Some(id)
    }

    fn revoke(&mut self, owner: u32, href: &str) -> Option<u32> {
        // File API §8.2 removes the serialized URL. Only resolution in
        // §8.3 excludes the fragment.
        self.acquire(owner, href)?;
        self.names.remove(href)
    }

    fn dispose(&mut self, owner: u32) {
        if let Some(record) = self.owners.get_mut(index(owner)) {
            record.disposed = true;
            self.names
                .retain(|_, id| self.entries[index(*id)].creator != owner);
        }
    }

    /// The host owns the live objects. The only data returned in the two
    /// scratch buffers is text (byte count in slot zero) and read bounds.
    /// CREATE instead returns the length of the usable ASCII MIME value.
    pub fn step(
        &mut self,
        [op, owner, id]: [u32; 3],
        value: f64,
        length: usize,
        text: &mut [u8],
        slots: &mut [f64],
    ) -> u32 {
        let [len, start, end, ..] = slots else {
            return FAILED;
        };
        *len = 0.;
        *start = 0.;
        *end = 0.;
        let input = text.get(..length).and_then(|s| std::str::from_utf8(s).ok());
        let (code, output) = match op {
            DOCUMENT | WORKER => {
                return input
                    .and_then(|facts| self.register(owner, op == WORKER, id, facts))
                    .unwrap_or(0);
            }
            CREATE => {
                if self.key(owner).is_none() {
                    *start = f64::from(DISPOSED);
                    return FAILED;
                }
                let Some(mime) = input else { return FAILED };
                if value != value as usize as f64 {
                    return FAILED;
                }
                let Some(created) = self.create(owner, value as usize, mime.len()) else {
                    return FAILED;
                };
                if fetch::parsable_type(mime) {
                    *end = mime.len() as f64;
                }
                created
            }
            ACQUIRE => return input.and_then(|s| self.acquire(owner, s)).unwrap_or(0),
            REVOKE => return input.and_then(|s| self.revoke(owner, s)).unwrap_or(0),
            // A worker can obtain an input Blob from an ordinary GET of
            // the same build. The host also checks its existing static
            // artifact rules. Opaque callers and live servers never qualify.
            BUILD_ORIGIN => {
                return match (self.key(owner), input.and_then(|s| s.split_once('\0'))) {
                    (Some(Key::Origin(key)), Some(("http:" | "https:", origin)))
                        if value == 0. && origin == key.as_ref() =>
                    {
                        OK
                    }
                    _ => FAILED,
                };
            }
            // Fetch §5.4. A cross-origin URL becomes the client sentinel.
            // Opaque origins are distinct even when both serialize as null.
            REFERRER_ORIGIN => {
                return match (self.key(owner), input) {
                    (Some(Key::Origin(key)), Some(origin)) if origin == key.as_ref() => OK,
                    _ => FAILED,
                };
            }
            // Fetch §5.1. Author changes to a request-no-cors header
            // list remove the privileged Range header.
            RANGE_GUARD => return u32::from(input == Some("no-cors")),
            DISPOSE => {
                self.dispose(owner);
                return 0;
            }
            FETCH | SCRIPT | CLASSIC_ENTRY => match self.read(owner, id, op, input, value != 0.) {
                Ok(response) => {
                    *start = response.bytes.start as f64;
                    *end = response.bytes.end as f64;
                    (response.status, response.metadata)
                }
                Err((status, reason)) => (status, reason.to_owned()),
            },
            _ => return FAILED,
        };
        let Some(destination) = text.get_mut(..output.len()) else {
            return FAILED;
        };
        destination.copy_from_slice(output.as_bytes());
        *len = output.len() as f64;
        code
    }
}

#[cfg(test)]
#[path = "blob_urls/tests.rs"]
mod tests;
