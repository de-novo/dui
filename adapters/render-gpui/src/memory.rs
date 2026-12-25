//! How many bytes a viewer holds, counted where it asks for them. A page in a browser has 4 GB
//! at most and ends without a word when they are used up.

use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

static HELD: AtomicUsize = AtomicUsize::new(0);
static ROOM: Room = Room(AtomicUsize::new(0));

/// The allocator of a WebAssembly page asks the browser for 64 KB at a time. The larger the memory
/// is, the longer each step takes, so it grows by whole blocks of this size instead.
type Block = [u8; 32 << 20];

/// How many bytes may be held before the memory grows by one more block.
struct Room(AtomicUsize);

impl Room {
    /// Whether `held` bytes need more room; they have it from then on.
    fn is_used_up(&self, held: usize) -> bool {
        let used_up = held > self.0.load(Relaxed);
        if used_up {
            // The other half is for what the allocator adds to small pieces, and for gaps.
            self.0.store(held + size_of::<Block>() / 2, Relaxed);
        }
        used_up
    }
}

/// The allocator of the system, with a count.
pub struct Counted;

fn count(size: usize) {
    let held = HELD.fetch_add(size, Relaxed) + size;
    if ROOM.is_used_up(held) {
        let block = Layout::new::<Block>();
        // SAFETY: the block has a size, and nobody else knows it. What the allocator got from the
        // browser it keeps, and gives it out in pieces.
        unsafe {
            let place = System.alloc(block);
            if !place.is_null() {
                System.dealloc(place, block);
            }
        }
    }
}

// SAFETY: every call goes to the system's allocator as it is; the count touches no memory of it.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller keeps the contract of `alloc`.
        let place = unsafe { System.alloc(layout) };
        if !place.is_null() {
            count(layout.size());
        }
        place
    }

    unsafe fn dealloc(&self, place: *mut u8, layout: Layout) {
        // SAFETY: the caller keeps the contract of `dealloc`.
        unsafe { System.dealloc(place, layout) };
        HELD.fetch_sub(layout.size(), Relaxed);
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller keeps the contract of `alloc_zeroed`.
        let place = unsafe { System.alloc_zeroed(layout) };
        if !place.is_null() {
            count(layout.size());
        }
        place
    }

    unsafe fn realloc(&self, place: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller keeps the contract of `realloc`.
        let moved = unsafe { System.realloc(place, layout, size) };
        if !moved.is_null() {
            HELD.fetch_sub(layout.size(), Relaxed);
            count(size);
        }
        moved
    }
}

/// The bytes held now; 0 in a program whose allocator is not [`Counted`].
pub fn held() -> usize {
    HELD.load(Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_grows_by_blocks_and_only_beyond_its_highest_use() {
        let room = Room(AtomicUsize::new(0));
        let piece = 64 << 10;
        let grown = |from: usize, to: usize| {
            let held = (from..=to).step_by(piece);
            held.filter(|held| room.is_used_up(*held)).count()
        };
        assert_eq!(grown(piece, 160 << 20), 10);
        // What was given back is there still.
        assert_eq!(grown(piece, 160 << 20), 0);
        assert!(room.is_used_up(200 << 20));
    }
}
