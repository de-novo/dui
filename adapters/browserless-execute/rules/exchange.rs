//! HTTP exchanges observed by the document. The host resolves live bodies,
//! header lists and responses first, then passes their primitive fields.
//! Request bytes and decoded text are dropped before the next page callback.
#[path = "../network/exchange/mod.rs"]
mod decisions;
use super::{network, utf16};
pub use decisions::body::STATUS;
use decisions::{
    body::{self, Evidence, Headers, Input},
    response::{self, Exposure, Recording},
    update::{self, Action, Context, HeaderUse},
};
use std::cell::RefCell;

thread_local! {
    static BYTES: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

fn output(value: Vec<u16>) -> usize {
    let length = value.len();
    OUTPUT.set(value);
    length
}
fn fields<T>(f: impl FnOnce(&str) -> T) -> T {
    utf16::read(|units| f(&String::from_utf16_lossy(units)))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_result() -> *const u16 {
    OUTPUT.with_borrow(|units| units.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_release() {
    BYTES.take();
    OUTPUT.take();
}

/// Whether a body of this length may be copied for inspection. A string can
/// still exceed the limit once its characters are counted as UTF-8.
#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_admits(length: usize) -> bool {
    length <= network::dui_request_body_limit()
}
/// The host classifies a live body that is no byte view: 0 is absent, 1 is
/// a string in the shared units and anything else needs its own reader.
#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_body(kind: u32) -> usize {
    utf16::read(|units| {
        let input = match kind {
            0 => Input::Absent,
            1 => Input::String(units),
            _ => Input::Unsupported,
        };
        body::evidence(input, network::dui_request_body_limit()).code()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_buffer(length: usize) -> *mut u8 {
    BYTES.with_borrow_mut(|bytes| {
        bytes.clear();
        if !dui_exchange_admits(length) || bytes.try_reserve_exact(length).is_err() {
            return std::ptr::null_mut();
        }
        bytes.resize(length, 0);
        bytes.as_mut_ptr()
    })
}
/// The decoded length of the bytes in the buffer.
#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_decode() -> usize {
    let bytes = BYTES.take();
    match body::evidence(Input::Bytes(&bytes), network::dui_request_body_limit()) {
        Evidence::Text(text) => output(text.into_owned()),
        Evidence::Absent | Evidence::Unsupported | Evidence::OverLimit => 0,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_reads_clone(status: usize, own_body: bool) -> bool {
    body::reads_clone(status, own_body)
}

pub const HEADERS: &[(&str, u32)] = &[
    ("UNDEFINED", 0),
    ("NULL", 1),
    ("EMPTY", 2),
    ("PRESENT", 3),
    ("UNREADABLE", 4),
];
/// -1 asks the host to read the list of the original Request.
#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_author_headers(init: u32, inherited: i32) -> i32 {
    let kind = |code: u32| match code {
        0 => Headers::Undefined,
        1 => Headers::Null,
        2 => Headers::Empty,
        3 => Headers::Present,
        _ => Headers::Unreadable,
    };
    let mut missing = false;
    let author = body::author_headers(kind(init), || {
        u32::try_from(inherited).map_or_else(
            |_| {
                missing = true;
                Headers::Undefined
            },
            kind,
        )
    });
    if missing { -1 } else { author.into() }
}

pub const RECORDED: &[(&str, u32)] = &[("TYPE", 1), ("FINAL_URL", 2), ("REDIRECTED", 4)];
/// Input is the requested address, then the final one when it is recorded.
/// The host already holds the strings, so only their selection returns.
#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_recorded(xhr: bool, typed: bool, named: bool) -> u32 {
    fields(|text| {
        let mut parts = text.splitn(2, '\0');
        let requested = parts.next().unwrap_or_default();
        let recording = Recording {
            content_type: typed.then_some(if named { "type" } else { "" }),
            final_url: parts.next(),
        };
        let exposure = if xhr {
            Exposure::XmlHttpRequest
        } else {
            Exposure::Cors
        };
        let answer = response::recorded(requested, &recording, exposure);
        u32::from(answer.content_type.is_some())
            | u32::from(recording.final_url.is_some()) << 1
            | u32::from(answer.redirected) << 2
    })
}
/// The input is the specified type when `specified` is set. -1 leaves the
/// headers as declared, otherwise the result is the length of the type.
#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_content_type(explicit: bool, entity: bool, specified: bool) -> i32 {
    fields(|text| {
        response::default_content_type(explicit, entity, specified.then_some(text))
            .map_or(-1, |value| output(value.encode_utf16().collect()) as i32)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_update(
    signing_in: bool,
    taking_message: bool,
    has_server: bool,
    get: bool,
    has_body: bool,
) -> bool {
    Context {
        signing_in,
        taking_message,
        has_server,
        get,
        has_body,
    }
    .eligible()
}
/// Input is the target path, the document path and every script path.
#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_belongs(same_origin: bool) -> bool {
    fields(|text| {
        let mut paths = text.split('\0');
        let target = paths.next().unwrap_or_default();
        let document = paths.next().unwrap_or_default();
        update::belongs(same_origin, target, document, paths)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_retains(decoded: bool) -> bool {
    let usage = if decoded {
        HeaderUse::DecodedResponse
    } else {
        HeaderUse::PageRequest
    };
    fields(|name| usage.retain(name))
}
/// 0 follows Location, 1 reads a response without an entity, 2 reads one.
#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_action(status: u32, located: bool) -> u32 {
    match update::action(status, located.then_some("location")) {
        Action::CancelAndResolveLocation => 0,
        Action::ReadWithoutEntity => 1,
        Action::ReadWithEntity => 2,
    }
}
/// Input is the next address and the one that named it. A negative result
/// is the length of the error, a positive one of the address to fetch.
#[unsafe(no_mangle)]
pub extern "C" fn dui_exchange_redirect(same_origin: bool, userinfo: bool, followed: usize) -> i32 {
    fields(|text| {
        let (next, url) = text.split_once('\0').unwrap_or((text, ""));
        let (sign, value) = match update::redirect(next, same_origin, userinfo, followed) {
            Ok(address) => (1, address.to_owned()),
            Err(error) => (-1, error.message(url)),
        };
        sign * output(value.encode_utf16().collect()) as i32
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(length: usize) -> String {
        OUTPUT.with_borrow(|units| {
            assert_eq!(units.len(), length);
            String::from_utf16(units).expect("text")
        })
    }

    #[test]
    fn the_buffer_admits_the_limit_and_is_dropped_after_decoding() {
        let limit = network::dui_request_body_limit();
        assert!(dui_exchange_buffer(limit + 1).is_null());
        assert!(!dui_exchange_buffer(limit).is_null());
        assert!(!dui_exchange_buffer(4).is_null());
        BYTES.with_borrow_mut(|bytes| bytes.copy_from_slice(b"\xef\xbb\xbfa"));
        assert_eq!(text(dui_exchange_decode()), "a");
        assert!(BYTES.with_borrow(Vec::is_empty));
        assert_eq!(dui_exchange_decode(), 0);
    }

    #[test]
    fn body_kinds_use_the_ledger_vocabulary() {
        utf16::write("{}");
        for (kind, status) in [(0, "absent"), (1, "text"), (2, "unsupported-body")] {
            assert_eq!(STATUS[dui_exchange_body(kind)], status);
        }
        utf16::write(&"é".repeat(network::dui_request_body_limit() / 2 + 1));
        assert_eq!(STATUS[dui_exchange_body(1)], "body-over-limit");
    }

    #[test]
    fn the_original_header_list_is_requested_only_without_a_replacement() {
        assert_eq!(dui_exchange_author_headers(0, -1), -1);
        for &(name, code) in HEADERS {
            let author = i32::from(matches!(name, "PRESENT" | "UNREADABLE"));
            assert_eq!(dui_exchange_author_headers(0, code as i32), author);
            if name != "UNDEFINED" {
                assert_eq!(dui_exchange_author_headers(code, -1), author);
            }
        }
    }

    #[test]
    fn packed_fields_keep_absent_and_empty_values() {
        utf16::write("https://a.test/");
        assert_eq!(dui_exchange_recorded(false, false, false), 0);
        assert_eq!(dui_exchange_recorded(false, true, false), 1);
        assert_eq!(dui_exchange_recorded(true, true, false), 0);
        utf16::write("https://a.test/\0");
        let every = RECORDED.iter().fold(0, |fields, (_, bit)| fields | bit);
        assert_eq!(dui_exchange_recorded(true, true, true), every);
        utf16::write("/a/x\0/page\0/a/main.js");
        assert!(dui_exchange_belongs(true));
        assert!(!dui_exchange_belongs(false));
        utf16::write("/a/x\0/page");
        assert!(!dui_exchange_belongs(true));
        utf16::write("");
        assert_eq!(dui_exchange_content_type(false, true, true), 0);
        assert_eq!(
            text(dui_exchange_content_type(false, true, false) as usize),
            "application/json"
        );
    }

    #[test]
    fn redirects_return_an_address_or_its_error() {
        utf16::write("https://a.test/b#c\0https://a.test/a");
        assert_eq!(
            text(dui_exchange_redirect(true, false, 4) as usize),
            "https://a.test/b"
        );
        let error = dui_exchange_redirect(true, false, 5);
        assert_eq!(
            text(error.unsigned_abs() as usize),
            "https://a.test/a redirects too often"
        );
        assert!(error < 0);
    }
}
