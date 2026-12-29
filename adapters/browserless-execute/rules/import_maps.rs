//! One document per worker instance. URL parsing stays with the host so bare
//! names retain their original UTF-16 while URLs use the host's serialization.
use super::utf16;
use std::{cell::RefCell, collections::BTreeMap};

type Text = Vec<u16>;
type Entries = BTreeMap<Text, Option<Text>>;
const DOT: u16 = b'.' as u16;
const SLASH: u16 = b'/' as u16;

#[derive(Default)]
struct Map {
    imports: Entries,
    scopes: BTreeMap<Text, Entries>,
}

fn add_missing(to: &mut Entries, from: Entries) {
    for (key, address) in from {
        to.entry(key).or_insert(address);
    }
}

// All eligible prefixes form a chain. Visit only slash boundaries, longest
// first, including the full name exactly once.
fn candidates(name: &[u16], prefixes: bool) -> impl Iterator<Item = &[u16]> {
    let end = if prefixes {
        name.len().saturating_sub(1)
    } else {
        0
    };
    std::iter::once(name).chain(
        name[..end]
            .iter()
            .enumerate()
            .rev()
            .filter(|&(_, &unit)| unit == SLASH)
            .map(|(i, _)| &name[..=i]),
    )
}

impl Map {
    fn lookup(&self, base: &[u16], name: &[u16], prefixes: bool) -> Option<(usize, &Option<Text>)> {
        candidates(base, true)
            .filter_map(|scope| self.scopes.get(scope))
            .chain([&self.imports])
            .find_map(|entries| {
                candidates(name, prefixes)
                    .find_map(|key| entries.get(key).map(|address| (key.len(), address)))
            })
    }
}

#[derive(Default)]
struct Document {
    map: Map,
    // A malformed later scope must discard the entire script.
    pending: Map,
    scope: Option<Text>,
    resolved: BTreeMap<(Text, Text), Text>,
    request: (Text, Text),
    address: Text,
}

thread_local! {
    static DOCUMENT: RefCell<Document> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_import_relative() -> bool {
    utf16::read(|name| matches!(name, [SLASH, ..] | [DOT, SLASH, ..] | [DOT, DOT, SLASH, ..]))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_import_begin() {
    DOCUMENT.with_borrow_mut(|doc| {
        doc.pending = Map::default();
        doc.scope = None;
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_import_scope() {
    utf16::read(|scope| {
        DOCUMENT.with_borrow_mut(|doc| {
            // Later spellings of the same normalized scope replace the whole group.
            doc.pending.scopes.insert(scope.to_vec(), Entries::new());
            doc.scope = Some(scope.to_vec());
        })
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_import_entry(raw_len: usize, key_len: usize) {
    utf16::read(|units| {
        let (raw, rest) = units.split_at(raw_len);
        if raw.is_empty() {
            return;
        }
        let (key, href) = rest.split_at(key_len);
        let usable =
            !href.is_empty() && (raw.last() != Some(&SLASH) || href.last() == Some(&SLASH));
        DOCUMENT.with_borrow_mut(|doc| {
            let entries = match &doc.scope {
                None => &mut doc.pending.imports,
                Some(prefix) => doc.pending.scopes.get_mut(prefix).expect("active scope"),
            };
            entries.insert(key.to_vec(), usable.then(|| href.to_vec()));
        });
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_import_commit() {
    DOCUMENT.with_borrow_mut(|doc| {
        let later = std::mem::take(&mut doc.pending);
        add_missing(&mut doc.map.imports, later.imports);
        for (scope, entries) in later.scopes {
            add_missing(doc.map.scopes.entry(scope).or_default(), entries);
        }
        doc.scope = None;
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_import_present() -> bool {
    DOCUMENT.with_borrow(|doc| !doc.map.imports.is_empty() || !doc.map.scopes.is_empty())
}

fn special(protocol: &[u16]) -> bool {
    ["ftp:", "file:", "http:", "https:", "ws:", "wss:"]
        .iter()
        .any(|scheme| protocol.iter().copied().eq(scheme.encode_utf16()))
}

// Negative results distinguish the two TypeErrors. Zero gives a completed
// address. A positive length asks the host to resolve the suffix as a URL.
#[unsafe(no_mangle)]
pub extern "C" fn dui_import_resolve(base_len: usize, raw_len: usize, protocol_len: usize) -> i32 {
    utf16::read(|units| {
        DOCUMENT.with_borrow_mut(|doc| {
            let (base, rest) = units.split_at(base_len);
            let (raw, rest) = rest.split_at(raw_len);
            let (protocol, name) = rest.split_at(protocol_len);
            doc.request = (base.to_vec(), raw.to_vec());
            if let Some(cached) = doc.resolved.get(&doc.request) {
                doc.address.clone_from(cached);
                return 0;
            }
            let bare = protocol.is_empty();
            match doc.map.lookup(base, name, bare || special(protocol)) {
                Some((_, None)) => return -1,
                Some((length, Some(address))) => {
                    doc.address.clone_from(address);
                    if length < name.len() {
                        return length as i32;
                    }
                }
                None if bare => return -2,
                None => doc.address = name.to_vec(),
            }
            doc.resolved
                .insert(std::mem::take(&mut doc.request), doc.address.clone());
            0
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_import_address() -> *const u16 {
    DOCUMENT.with_borrow(|doc| doc.address.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_import_length() -> usize {
    DOCUMENT.with_borrow(|doc| doc.address.len())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_import_finish() -> bool {
    utf16::read(|url| {
        DOCUMENT.with_borrow_mut(|doc| {
            if !url.starts_with(&doc.address) {
                return false;
            }
            doc.resolved
                .insert(std::mem::take(&mut doc.request), url.to_vec());
            true
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn len(value: &str) -> usize {
        value.encode_utf16().count()
    }

    fn entry(raw: &str, key: &str, address: &str) {
        utf16::write(&format!("{raw}{key}{address}"));
        dui_import_entry(len(raw), len(key));
    }

    fn scope(prefix: &str) {
        utf16::write(prefix);
        dui_import_scope();
    }

    fn resolve(base: &str, raw: &str, protocol: &str, name: &str) -> (i32, String) {
        utf16::write(&format!("{base}{raw}{protocol}{name}"));
        let result = dui_import_resolve(len(base), len(raw), len(protocol));
        let address = DOCUMENT.with_borrow(|doc| String::from_utf16_lossy(&doc.address));
        (result, address)
    }

    fn bare(base: &str, name: &str) -> (i32, String) {
        resolve(base, name, "", name)
    }

    #[test]
    fn url_classification_and_normalized_aliases() {
        for value in ["/x", "//host", "./x", "../x"] {
            utf16::write(value);
            assert!(dui_import_relative());
        }
        for value in ["x", ".../x", "https://page/", "?x", "#x"] {
            utf16::write(value);
            assert!(!dui_import_relative());
        }
        dui_import_begin();
        entry("./old", "https://page/old", "https://page/new");
        entry("data:x/", "data:x/", "https://page/");
        entry("data:x/a", "data:x/a", "https://page/a");
        dui_import_commit();
        assert_eq!(
            resolve("", "/old", "https:", "https://page/old").1,
            "https://page/new"
        );
        assert_eq!(
            resolve("", "data:x/a", "data:", "data:x/a").1,
            "https://page/a"
        );
        assert_eq!(resolve("", "data:x/b", "data:", "data:x/b").1, "data:x/b");
        assert_eq!(bare("", "missing").0, -2);
    }

    #[test]
    fn longest_match_and_containment_use_utf16_boundaries() {
        dui_import_begin();
        entry("a/", "a/", "https://page/1/");
        entry("a/😀/", "a/😀/", "https://page/2/");
        entry("a/😀/c", "a/😀/c", "https://page/3");
        dui_import_commit();
        assert_eq!(bare("", "a/😀/c"), (0, "https://page/3".into()));
        assert_eq!(bare("", "a/😀/x"), (5, "https://page/2/".into()));
        utf16::write("https://page/2/x");
        assert!(dui_import_finish());
        assert_eq!(bare("", "a/😀/x"), (0, "https://page/2/x".into()));
        assert_eq!(bare("", "a/../x").0, 2);
        utf16::write("https://page/x");
        assert!(!dui_import_finish());
        assert_eq!(bare("", "a/../x").0, 2);
    }

    #[test]
    fn scopes_fall_back_unless_a_match_blocks_resolution() {
        dui_import_begin();
        entry("", "", "https://page/ignored");
        dui_import_commit();
        assert!(!dui_import_present());
        dui_import_begin();
        entry("a", "a", "https://page/a");
        entry("b", "b", "https://page/b");
        entry("bad/", "bad/", "https://page/no-slash");
        scope("https://page/s/");
        entry("a", "a", "https://page/outer");
        scope("https://page/s/t/");
        entry("b", "b", "https://page/inner");
        scope("https://page/s/t/file");
        entry("a", "a", "");
        dui_import_commit();
        assert!(dui_import_present());
        assert_eq!(bare("https://page/s/t/file", "a").0, -1);
        assert_eq!(bare("https://page/s/t/file2", "a").1, "https://page/outer");
        assert_eq!(bare("https://page/s/t/file", "b").1, "https://page/inner");
        assert_eq!(bare("https://page/s/file", "b").1, "https://page/b");
        assert_eq!(bare("", "bad/x").0, -1);
    }

    #[test]
    fn only_committed_entries_and_successful_answers_survive_later_maps() {
        dui_import_begin();
        entry("discard", "discard", "https://page/partial");
        dui_import_begin();
        entry("a", "a", "https://page/first");
        scope("https://page/");
        entry("x", "x", "https://page/x");
        dui_import_commit();
        assert_eq!(bare("https://page/file", "a").1, "https://page/first");
        assert_eq!(bare("", "discard").0, -2);
        assert_eq!(bare("", "b").0, -2);
        dui_import_begin();
        entry("a", "a", "https://page/late");
        entry("b", "b", "https://page/b");
        scope("https://page/");
        entry("x", "x", "https://page/late");
        entry("a", "a", "https://page/scoped");
        dui_import_commit();
        assert_eq!(bare("", "a").1, "https://page/first");
        assert_eq!(bare("", "b").1, "https://page/b");
        assert_eq!(bare("https://page/file", "a").1, "https://page/first");
        assert_eq!(bare("https://page/other", "a").1, "https://page/scoped");
        assert_eq!(bare("https://page/file", "x").1, "https://page/x");
    }
}
