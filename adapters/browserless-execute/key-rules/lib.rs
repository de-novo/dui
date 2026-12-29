//! Keys, signatures and messages from seeded random bytes. OpenSSL draws its
//! own and offers no way to give them. The values are ordinary ones: every
//! implementation accepts, verifies and decrypts them.
//!
//! One operation runs at a time. Where it needs a primitive of OpenSSL it
//! pauses with a request, and the host resumes it with the answer.
#[path = "host.rs"]
mod host;
#[path = "integer.rs"]
mod integer;
#[path = "keys.rs"]
mod keys;
#[path = "signatures.rs"]
mod signatures;
#[cfg(target_arch = "wasm32")]
#[path = "../seeded_words.rs"]
mod words;
// Native programs link several rule sets and share this one.
#[cfg(not(target_arch = "wasm32"))]
use super::seeded_words as words;

pub use keys::POINTS;

macro_rules! codes {
    ($($name:ident = $value:literal),+ $(,)?) => {
        $(const $name: u32 = $value;)+
        /// The generator writes these beside the Wasm for the host.
        pub const CODES: &[(&str, u32)] = &[$((stringify!($name), $name)),+];
    }
}

codes! {
    // Operations.
    WEB_KEY = 0, NODE_KEY = 1, WEB_SECRET = 2, NODE_SECRET = 3,
    WEB_SIGN = 4, NODE_SIGN = 5, ECDSA = 6, PSS = 7, OAEP = 8,

    // Results. The output is the private key as a JWK, as PKCS #8 or as the seed
    // of the algorithm, the bytes of a secret key in one of two import formats,
    // or a signature or block that is ready for the host.
    JWK = 0, PKCS8 = 1, SEED = 2, RAW = 3, RAW_SECRET = 4, BYTES = 5,
    // What OpenSSL made has no random part, or stays random and is noted.
    KEEP = 6, NOTE = 7,
    // The caller continues a signature with ECDSA or PSS.
    USE_ECDSA = 8, USE_PSS = 9,

    // Requests, answered with one byte, a digest and an uncompressed point.
    PRIME = 10, HASH = 11, POINT = 12,
}

/// A transfer buffer of this length. The host reads and writes it between calls.
#[unsafe(no_mangle)]
pub extern "C" fn dui_key_buffer(length: usize) -> *mut u8 {
    host::buffer(length)
}

/// Where the bytes of the last request or result start.
#[unsafe(no_mangle)]
pub extern "C" fn dui_key_address() -> *const u8 {
    host::address()
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_key_length() -> usize {
    host::length()
}

/// Starts an operation with the fields in the buffer: a length of four bytes,
/// low byte first, before each. `size` and `option` are not numbers when absent.
#[unsafe(no_mangle)]
pub extern "C" fn dui_key_start(operation: u32, seed: u32, size: f64, option: f64) -> u32 {
    let given = keys::Given::new(host::take(), size, option);
    let mut source = keys::Source::new(seed);
    match operation {
        WEB_KEY => host::start(keys::web_key(source, given)),
        NODE_KEY => host::start(keys::node_key(source, given)),
        WEB_SECRET => host::finish(keys::web_secret(&mut source, &given)),
        NODE_SECRET => host::finish(keys::node_secret(&mut source, &given)),
        WEB_SIGN => host::finish((signatures::web(&given), Vec::new())),
        NODE_SIGN => host::finish((signatures::node(&given), Vec::new())),
        ECDSA => host::start(signatures::ecdsa(source, given)),
        PSS => host::start(signatures::pss(source, given)),
        _ => host::start(signatures::oaep(source, given)),
    }
}

/// Continues with the answer in the buffer.
#[unsafe(no_mangle)]
pub extern "C" fn dui_key_resume() -> u32 {
    host::resume()
}

#[cfg(test)]
mod tests;
