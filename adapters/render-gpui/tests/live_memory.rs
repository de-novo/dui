//! A run of many screens whose pictures come from a running server, each of them large. The
//! viewer must stay below a fixed amount of memory, and every screen has a picture or says why
//! it has none. Alone in its file, because it counts the memory of the whole process.

#![cfg(any(target_os = "macos", target_os = "linux"))]

mod pages;

use dui_core::source_model::share_styles;
use dui_render_gpui::{
    RenderEnv, free_left,
    memory::{Counted, held},
    viewer::{Archive, Drawing},
};
use pages::{model, surface};
use std::{
    alloc::{GlobalAlloc, Layout},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

/// The memory counter of the viewer, which also remembers the most that was held.
struct Watched;
static MOST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to `Counted` as it is.
unsafe impl GlobalAlloc for Watched {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller keeps the contract of `alloc`.
        let place = unsafe { Counted.alloc(layout) };
        MOST.fetch_max(held(), Relaxed);
        place
    }

    unsafe fn dealloc(&self, place: *mut u8, layout: Layout) {
        // SAFETY: the caller keeps the contract of `dealloc`.
        unsafe { Counted.dealloc(place, layout) }
    }
}

#[global_allocator]
static MEMORY: Watched = Watched;

const SCREENS: usize = 100;
const IN_VIEW: usize = 30;

/// Draws all screens as their pictures of `elements` elements come in, then looks elsewhere.
fn stays_within(elements: usize) {
    let names: Vec<_> = (100..100 + SCREENS).map(|n| format!("screen{n}")).collect();
    let picture = model(&names[..1], elements);
    let size = picture.to_string().len();
    let sent = share_styles(picture).to_string();
    let env = RenderEnv::default();
    let surface = surface();
    let mut archive = Archive::read(&model(&names, 1).to_string()).expect("run");
    archive.lay_out(&env, &surface, None);
    archive.show((0..IN_VIEW).collect());

    // The second picture shows how much this machine needs while it draws and what it keeps;
    // the first one also loads what all of them share.
    let take = |archive: &mut Archive, screen: usize| {
        let sent = sent.replace(&names[0], &names[screen]);
        let picture = Archive::read(&sent).expect("picture");
        let drawn = archive.take_anew(&names[screen], picture);
        if drawn.expect("the screen of the run") {
            archive.go_on_with(&names[screen], &env, &surface, || false);
        }
        // As the viewer does in its next frames.
        assert!(!free_left(|| false));
    };
    take(&mut archive, 0);
    let empty = held();
    MOST.store(empty, Relaxed);
    take(&mut archive, 1);
    let (kept, needed) = (held() - empty, MOST.load(Relaxed) - empty);
    let limit = empty + 9 * kept;
    archive.limit_memory(limit);
    // The picture took the place of a smaller one, so all of it is more than what was added.
    let with_picture = held();
    archive.cards[1].frame = Err(String::new());
    let whole = with_picture - held();
    take(&mut archive, 1);
    println!("{size} bytes of model: {kept} kept, {whole} in a picture, {needed} needed to draw");

    for screen in 2..IN_VIEW {
        take(&mut archive, screen);
    }
    // A screen that waits keeps only its compressed model.
    let before = held();
    for screen in IN_VIEW..SCREENS {
        take(&mut archive, screen);
    }
    let packed = held().saturating_sub(before) / (SCREENS - IN_VIEW);
    println!("{packed} bytes for each screen that waits");
    assert!(packed <= size / 20, "{packed} of {size}");
    let bound = limit + whole + SCREENS * packed;
    let drawn = |archive: &Archive| -> Vec<usize> {
        (0..SCREENS)
            .filter(|&card| archive.cards[card].frame.is_ok())
            .collect()
    };
    // The viewer asks for the next screen in each of its frames, until none is left.
    while archive.draw_next(&env, &surface, || false) != Drawing::Nothing {}
    // As many as fit: at least the nine that were planned for, and no room for one more.
    let is_full = || held() + whole > limit;
    let first = drawn(&archive);
    println!("{} of {IN_VIEW} in view drawn", first.len());
    assert!((9..IN_VIEW).contains(&first.len()), "{first:?}");
    assert!(is_full(), "{} of {limit}: {first:?}", held());
    assert!(held() <= bound, "{} of {bound}", held());
    assert_eq!(first, (0..first.len()).collect::<Vec<_>>());
    let without_room = |archive: &Archive, in_view: &[usize]| {
        for &card in in_view {
            if let Err(reason) = &archive.cards[card].frame {
                let said = "Not drawn: the screens in view";
                assert!(reason.starts_with(said), "{card}: {reason}");
            }
        }
    };
    without_room(&archive, &(0..IN_VIEW).collect::<Vec<_>>());
    for card in &archive.cards[IN_VIEW..] {
        let reason = card.frame.as_ref().err().map(String::as_str);
        assert_eq!(reason, Some("Waiting to be drawn"), "nobody sees it");
    }

    // The map moves: as many other screens are in view now, and one of them is selected.
    let in_view: Vec<_> = [75].into_iter().chain(76 - IN_VIEW..75).collect();
    archive.show(in_view.clone());
    while archive.draw_next(&env, &surface, || false) != Drawing::Nothing {}
    let second = drawn(&archive);
    assert!(second.contains(&75), "{second:?}");
    assert!(second.contains(&in_view[1]), "{second:?}");
    assert!(is_full(), "{} of {limit}: {second:?}", held());
    // They waited for their turn, and now there is no room for them.
    assert!(in_view.iter().any(|card| !second.contains(card)));
    without_room(&archive, &in_view);

    let most = MOST.load(Relaxed);
    println!("limit {limit}, most {most}");
    assert!(most <= bound + needed, "{most} of {bound}");
    assert!(held() <= bound, "{} of {bound}", held());
}

#[test]
fn a_hundred_large_screens_stay_within_the_limit() {
    // Large enough that the room of the small pictures at the start, which goes to the new ones,
    // does not hold all in view.
    stays_within(200);
}

/// 20 MB each, as the pages of real apps: `cargo test --release -- --ignored`.
#[test]
#[ignore = "takes minutes in a debug build"]
fn a_hundred_screens_of_twenty_megabytes_stay_within_the_limit() {
    stays_within(4000);
}
