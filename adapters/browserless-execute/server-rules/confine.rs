//! Which files and host resources concern the confined worker. Node's own
//! permission model is the outer boundary. These rules also tell the report
//! what an entry asked for. Texts arrive in the shared UTF-16 buffer.
#[cfg(not(target_arch = "wasm32"))]
use super::super::worker_rules::utf16;
#[cfg(target_arch = "wasm32")]
use super::utf16;
use std::cell::RefCell;

const SLASH: u16 = b'/' as u16;
const DOT: u16 = b'.' as u16;

struct Root {
    path: Vec<u16>,
    write: bool,
}

thread_local! { static ROOTS: RefCell<Vec<Root>> = const { RefCell::new(Vec::new()) }; }

fn inside(file: &[u16], root: &[u16], separator: u16) -> bool {
    file.strip_prefix(root)
        .is_some_and(|rest| rest.first().is_none_or(|&unit| unit == separator))
}

/// The first `length` units of the buffer. It can be longer than its text.
fn given<T>(length: usize, f: impl FnOnce(&[u16]) -> T) -> T {
    utf16::read(|units| f(units.get(..length).unwrap_or_default()))
}

/// Adds a folder with everything below it. The host has resolved its links.
#[unsafe(no_mangle)]
pub extern "C" fn dui_server_root(length: usize, write: bool) {
    let path = given(length, <[u16]>::to_vec);
    ROOTS.with_borrow_mut(|roots| roots.push(Root { path, write }));
}

/// Whether a file lies in a root for this access. An empty name and one with a
/// NUL name no file.
#[unsafe(no_mangle)]
pub extern "C" fn dui_server_allows(length: usize, write: bool, separator: u32) -> bool {
    given(length, |file| {
        !file.is_empty()
            && !file.contains(&0)
            && ROOTS.with_borrow(|roots| {
                roots
                    .iter()
                    .filter(|root| root.write == write)
                    .any(|root| inside(file, &root.path, separator as u16))
            })
    })
}

/// Whether opening a file with these flags can change it. `bits` are the flags
/// of a number and zero for a text.
#[unsafe(no_mangle)]
pub extern "C" fn dui_server_open_writes(length: usize, bits: u32) -> bool {
    // O_WRONLY and O_RDWR are the lowest two bits.
    bits & 3 != 0
        || given(length, |flags| {
            flags
                .iter()
                .any(|unit| b"wax+".map(u16::from).contains(unit))
        })
}

/// Where the path below an asset folder starts, without leading slashes.
/// Negative for one that is empty or can leave the folder.
#[unsafe(no_mangle)]
pub extern "C" fn dui_server_asset(length: usize) -> i32 {
    given(length, |name| {
        let Some(start) = name.iter().position(|&unit| unit != SLASH) else {
            return -1;
        };
        let path = &name[start..];
        if path.contains(&0)
            || path
                .split(|&unit| unit == SLASH)
                .any(|part| part == [DOT, DOT])
        {
            -1
        } else {
            start as i32
        }
    })
}

const OTHER: u32 = 0;
const REQUEST: u32 = 1;
const CODEC: u32 = 2;

/// How long an asynchronous resource of Node works: from its start to its
/// callback, for each write of a codec, or not on a thread at all.
#[unsafe(no_mangle)]
pub extern "C" fn dui_server_resource(length: usize) -> u32 {
    given(length, |name| {
        let name = String::from_utf16_lossy(name);
        if name.starts_with("FSREQ") || name.ends_with("REQUEST") {
            REQUEST
        } else if name == "ZLIB" {
            CODEC
        } else {
            OTHER
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(text: &str) -> usize {
        utf16::write(text);
        text.encode_utf16().count()
    }

    #[test]
    fn a_root_holds_itself_and_what_is_below_it() {
        dui_server_root(put("/build"), false);
        dui_server_root(put("/tmp/run"), true);
        let allows = |file, write| dui_server_allows(put(file), write, SLASH.into());
        for file in ["/build", "/build/", "/build/a/b.js", "/build/한"] {
            assert!(allows(file, false), "{file}");
            assert!(!allows(file, true), "{file}");
        }
        for file in [
            "",
            "/",
            "/buil",
            "/builds",
            "/build-2/a",
            "/a/build",
            "/build/a\0",
            "http://x/build",
            "/build\\a",
        ] {
            assert!(!allows(file, false), "{file:?}");
        }
        assert!(allows("/tmp/run/out.json", true) && !allows("/tmp/run/out.json", false));
        assert!(dui_server_allows(put("/build\\a"), false, u32::from(b'\\')));
        assert!(!dui_server_allows(usize::MAX, false, SLASH.into()));
    }

    #[test]
    fn flags_that_create_append_or_update_need_write_access() {
        for flags in ["w", "wx", "a", "ax+", "as", "r+", "rs+"] {
            assert!(dui_server_open_writes(put(flags), 0), "{flags}");
        }
        for flags in ["r", "rs", "sr", "undefined", "null", "0"] {
            assert!(!dui_server_open_writes(put(flags), 0), "{flags}");
        }
        // O_CREAT alone still opens for reading.
        for (bits, writes) in [
            (0, false),
            (1, true),
            (2, true),
            (64, false),
            (0o1101, true),
        ] {
            assert_eq!(
                dui_server_open_writes(put(&bits.to_string()), bits),
                writes,
                "{bits}"
            );
        }
    }

    #[test]
    fn an_asset_stays_below_its_folder() {
        for (name, start) in [
            ("a.txt", 0),
            ("//a/b", 2),
            ("a//b/", 0),
            ("...", 0),
            ("a/..b", 0),
            ("..\\a", 0),
        ] {
            assert_eq!(dui_server_asset(put(name)), start, "{name}");
        }
        for name in ["", "/", "///", "..", "/../a", "a/../b", "a/..", "a\0"] {
            assert_eq!(dui_server_asset(put(name)), -1, "{name:?}");
        }
    }

    #[test]
    fn only_work_of_threads_holds_the_clock() {
        for name in [
            "FSREQCALLBACK",
            "FSREQPROMISE",
            "PBKDF2REQUEST",
            "GETADDRINFOREQWRAPREQUEST",
        ] {
            assert_eq!(dui_server_resource(put(name)), REQUEST, "{name}");
        }
        assert_eq!(dui_server_resource(put("ZLIB")), CODEC);
        for name in ["", "Timeout", "TCPWRAP", "ZLIBX", "XFSREQ"] {
            assert_eq!(dui_server_resource(put(name)), OTHER, "{name}");
        }
    }
}
