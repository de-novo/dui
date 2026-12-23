//! The one hash `notify` asks of `xxhash-rust`, computed by `twox-hash` (MIT).
//!
//! `notify` hashes the content of a watched file to see whether it changed. It names the package
//! `xxhash-rust`, whose BSL-1.0 licence dui does not ship, so the desktop workspace replaces that
//! package with this one (`[patch.crates-io]` in `apps/desktop/Cargo.toml`). If a later `notify`
//! uses more of the package, the desktop stops compiling and names what is missing.

/// XXH3 with a 64-bit result.
#[cfg(feature = "xxh3")]
pub mod xxh3 {
    use std::hash::Hasher as _;

    /// Hashes bytes given piece by piece.
    #[derive(Clone, Default)]
    pub struct Xxh3Default(twox_hash::XxHash3_64);

    impl Xxh3Default {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn update(&mut self, bytes: &[u8]) {
            self.0.write(bytes);
        }

        pub fn digest(&self) -> u64 {
            self.0.finish()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::Xxh3Default;

        #[test]
        fn pieces_hash_as_the_whole() {
            let bytes: Vec<u8> = (0..=255).cycle().take(20_000).collect();
            let mut pieces = Xxh3Default::new();
            bytes
                .chunks(8 * 1024)
                .for_each(|piece| pieces.update(piece));
            assert_eq!(pieces.digest(), twox_hash::XxHash3_64::oneshot(&bytes));
        }

        #[test]
        fn a_changed_byte_changes_the_hash() {
            let hash = |bytes: &[u8]| {
                let mut hasher = Xxh3Default::new();
                hasher.update(bytes);
                hasher.digest()
            };
            assert_ne!(hash(b"theme a"), hash(b"theme b"));
        }
    }
}
