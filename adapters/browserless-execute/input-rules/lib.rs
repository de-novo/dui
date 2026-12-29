//! Reproducible application inputs, never a source of secure randomness.
//! Each caller holds its own cursor. The document, Node host and reference
//! page can therefore share these rules without sharing draws.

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
    cursor.wrapping_add(0x6d2b79f5)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_word(cursor: u32) -> u32 {
    let z = (cursor ^ (cursor >> 15)).wrapping_mul(cursor | 1);
    let z = z ^ z.wrapping_add((z ^ (z >> 7)).wrapping_mul(z | 61));
    z ^ (z >> 14)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_fraction(word: u32) -> f64 {
    f64::from(word) / 4_294_967_296.
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_integer(fraction: f64, min: f64, max: f64) -> f64 {
    min + (fraction * (max - min)).floor()
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_version(byte: u32, version: u32) -> u32 {
    (byte & 15) | (version << 4)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_variant(byte: u32) -> u32 {
    (byte & 63) | 128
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
    fn ranges_quota_and_identifier_fields() {
        assert_eq!(dui_integer(dui_fraction(0), -3., 4.), -3.);
        assert_eq!(dui_integer(dui_fraction(u32::MAX), -3., 4.), 3.);
        assert!(!dui_quota_exceeded(65536.));
        assert!(dui_quota_exceeded(65537.));
        assert_eq!(dui_variant(255), 191);
        assert_eq!(dui_version(0xab, 4), 0x4b);
        assert_eq!(dui_version(0xab, 7), 0x7b);
    }
}
