//! Shared by the synchronous worker binding and the native layout reader.
//! Counts are bytes, including the leading NUL on a compressed message.
pub const FRAME: usize = 1_048_576;
pub const DECODED: usize = 8 * FRAME;
pub const COMPACT: usize = FRAME / 2;
pub const REPLY: usize = 262_144;
pub const COMPACT_LAYOUTS: usize = 12;
pub const MAX_FRAMES: usize = COMPACT_LAYOUTS + 1;
pub const BUDGET: usize = COMPACT_LAYOUTS + 2;
/// The largest question for one more text in a page that is laid out already. The text has at most
/// 128 UTF-16 units, 768 bytes when each is escaped. The rest is for the address and the path of
/// the element. A larger one counts as a page.
pub const TEXT: usize = 4_096;
/// How many such questions one run may ask, beside its pages.
pub const TEXTS: usize = 256;
