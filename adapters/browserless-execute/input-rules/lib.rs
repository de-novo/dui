//! Reproducible application inputs, never a source of secure randomness.
//! Each caller holds its own cursor. The document, Node host and reference
//! page can therefore share these rules without sharing draws.
use std::sync::atomic::{AtomicU8, Ordering};

#[cfg(not(target_arch = "wasm32"))]
use super::seeded_words as words;
#[cfg(target_arch = "wasm32")]
#[path = "../seeded_words.rs"]
mod words;

#[unsafe(no_mangle)]
pub extern "C" fn dui_epoch() -> f64 {
    1_735_689_600_000.
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_default_seed() -> u32 {
    0x762762
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_host_seed(seed: u32) -> u32 {
    seed ^ 0x5bd1e995
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_processors() -> u32 {
    8
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_advance(cursor: u32) -> u32 {
    words::advance(cursor)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_word(cursor: u32) -> u32 {
    words::word(cursor)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_fraction(word: u32) -> f64 {
    f64::from(word) / 4_294_967_296.
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_integer(fraction: f64, min: f64, max: f64) -> f64 {
    min + (fraction * (max - min)).floor()
}

/// The text form of a UUID (RFC 9562 §4). A static holds it, so the module
/// needs no allocator.
static UUID: [AtomicU8; 36] = [const { AtomicU8::new(b'-') }; 36];

fn uuid(version: u8, byte: impl Fn(usize) -> u8) -> *const u8 {
    let digits = UUID.iter().enumerate();
    let digits = digits.filter(|(place, _)| !matches!(place, 8 | 13 | 18 | 23));
    for (digit, (_, letter)) in digits.enumerate() {
        let index = digit / 2;
        let byte = match index {
            6 => byte(index) & 15 | version << 4,
            8 => byte(index) & 63 | 128,
            _ => byte(index),
        };
        let value = if digit % 2 == 0 { byte >> 4 } else { byte & 15 };
        let first = if value < 10 { b'0' } else { b'a' - 10 };
        letter.store(first + value, Ordering::Relaxed);
    }
    UUID.as_ptr().cast()
}

/// One byte of four words, low byte first, as in a fill with random values.
fn random_byte(a: u32, b: u32, c: u32, d: u32, index: usize) -> u8 {
    let word = match index / 4 {
        0 => a,
        1 => b,
        2 => c,
        _ => d,
    };
    (word >> (8 * (index % 4))) as u8
}

/// Version 4 from four words. The result is 36 characters.
#[unsafe(no_mangle)]
pub extern "C" fn dui_uuid(a: u32, b: u32, c: u32, d: u32) -> *const u8 {
    uuid(4, |index| random_byte(a, b, c, d, index))
}

/// Version 7. Its first six bytes are the time in milliseconds, high byte first.
#[unsafe(no_mangle)]
pub extern "C" fn dui_uuid_at(time: f64, a: u32, b: u32, c: u32, d: u32) -> *const u8 {
    uuid(7, |index| match index {
        0..6 => (time as u64 >> (40 - 8 * index)) as u8,
        _ => random_byte(a, b, c, d, index),
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_quota_exceeded(length: f64) -> bool {
    length > 65_536.
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words_match_the_pre_migration_worker_even_across_wraparound() {
        for (mut seed, expected) in [
            (0, [1144304738, 1416247, 958946056, 627933444]),
            (7, [50271532, 266108690, 4195786334, 3002305430]),
            (
                dui_default_seed(),
                [2260243235, 99350177, 1532204066, 3773261217],
            ),
            (u32::MAX, [3850105811, 813802916, 3073704848, 4054706436]),
        ] {
            for value in expected {
                seed = dui_advance(seed);
                assert_eq!(dui_word(seed), value);
            }
        }
    }
    #[test]
    fn ranges_and_quota() {
        assert_eq!(dui_integer(dui_fraction(0), -3., 4.), -3.);
        assert_eq!(dui_integer(dui_fraction(u32::MAX), -3., 4.), 3.);
        assert!(!dui_quota_exceeded(65536.));
        assert!(dui_quota_exceeded(65537.));
    }
    #[test]
    fn identifiers_keep_their_fields_whatever_the_words() {
        let text = |address: *const u8| {
            // The static has this length and nobody writes it during the test.
            let bytes = unsafe { std::slice::from_raw_parts(address, 36) };
            String::from_utf8_lossy(bytes).into_owned()
        };
        let bits = u32::MAX;
        assert_eq!(
            text(dui_uuid(bits, bits, bits, bits)),
            "ffffffff-ffff-4fff-bfff-ffffffffffff"
        );
        assert_eq!(
            text(dui_uuid(0x03020100, 0xab060504, 0x0b0a0908, 0x0f0e0d0c)),
            "00010203-0405-46ab-8809-0a0b0c0d0e0f"
        );
        assert_eq!(
            text(dui_uuid_at(1_735_689_600_000., 0, 0, 0, 0)),
            "01941f29-7c00-7000-8000-000000000000"
        );
        assert_eq!(
            text(dui_uuid_at(281_474_976_710_655., 0, bits, 0, bits)),
            "ffffffff-ffff-7fff-8000-0000ffffffff"
        );
    }
}
