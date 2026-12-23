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
}
