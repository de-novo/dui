//! Requests that follow from a message of the running server. The host resolves
//! addresses and responses first, then passes their primitive fields.
#[path = "../network/exchange/mod.rs"]
mod decisions;
use super::utf16;
use decisions::update::{self, Action, Context, HeaderUse};
use std::cell::RefCell;

thread_local! {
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
    fn an_update_belongs_to_a_folder_of_the_document() {
        utf16::write("/a/x\0/page\0/a/main.js");
        assert!(dui_exchange_belongs(true));
        assert!(!dui_exchange_belongs(false));
        utf16::write("/a/x\0/page");
        assert!(!dui_exchange_belongs(true));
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
