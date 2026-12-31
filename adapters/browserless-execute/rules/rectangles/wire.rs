//! Shared by the synchronous worker binding and the native layout reader.
//! Counts are bytes, including the leading NUL on a compressed message.
pub const FRAME: usize = 1_048_576;
pub const DECODED: usize = 8 * FRAME;
pub const COMPACT: usize = FRAME / 2;
pub const REPLY: usize = 262_144;
/// Stands where the length of a reply does, before one that nobody asked for.
pub const NOTICE: u32 = u32::MAX;
pub const COMPACT_LAYOUTS: usize = 12;
pub const MAX_FRAMES: usize = COMPACT_LAYOUTS + 1;
pub const BUDGET: usize = COMPACT_LAYOUTS + 2;
