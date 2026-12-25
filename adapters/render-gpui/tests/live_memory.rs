//! A run of many screens whose pictures come from a running server, each of them large. The
//! viewer must stay below a fixed amount of memory, and every screen has a picture or says why
//! it has none. Alone in its file, because it counts the memory of the whole process.

#![cfg(any(target_os = "macos", target_os = "linux"))]

use dui_core::source_model::share_styles;
use dui_render_gpui::{
    RenderEnv,
    memory::{Counted, held},
    viewer::{Archive, Surface},
};
use gpui::{PlatformTextSystem, TextSystem, WindowTextSystem};
use serde_json::{Value, json};
use std::{
    alloc::{GlobalAlloc, Layout},
    rc::Rc,
    sync::Arc,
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

#[cfg(target_os = "macos")]
fn fonts() -> Arc<dyn PlatformTextSystem> {
    Arc::new(gpui_platform_apple::AppleTextSystem::new())
}

/// With the fonts of the machine: GPUI ends the program when it finds none of its fallbacks.
#[cfg(target_os = "linux")]
fn fonts() -> Arc<dyn PlatformTextSystem> {
    Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("Roboto"))
}

fn surface() -> Surface {
    let fonts = fonts();
    let roboto = damascene_fonts_roboto::ROBOTO_REGULAR;
    fonts
        .add_fonts(vec![roboto.into()])
        .expect("the bundled font");
    let text = Arc::new(TextSystem::new(fonts));
    Surface {
        device_scale: 1.0,
        text: Rc::new(WindowTextSystem::new(text)),
    }
}

fn location() -> Value {
    json!({"file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1})
}

/// What an expanded page repeats on each of its elements.
fn style() -> Value {
    let sides = ["Top", "Right", "Bottom", "Left"].map(|side| format!("border{side}Width"));
    let edges = ["Top", "Bottom", "Start", "End"];
    let edges = edges.map(|edge| [format!("padding{edge}"), format!("margin{edge}")]);
    let lengths = sides.into_iter().chain(edges.into_iter().flatten());
    lengths
        .map(|property| {
            let text = format!(
                "{property}: 1px; /* {} */",
                "as the stylesheet has it ".repeat(6)
            );
            json!({"property": property, "value": {"kind": "length", "value": 1, "unit": "px"},
                "from": {"syntax": "stylesheet", "text": text, "location": location()}})
        })
        .collect()
}

fn element(id: &str, style: &Value, children: Vec<Value>) -> Value {
    json!({"kind": "element", "id": id, "tag": "div", "location": location(), "style": style,
        "children": children})
}

fn model(screens: &[String], elements: usize) -> Value {
    let style = style();
    let children = (0..elements).map(|number| {
        let text = json!({"kind": "text", "id": format!("text{number}"), "location": location(),
            "parts": [{"kind": "literal", "value": format!("row {number}")}]});
        element(&format!("row{number}"), &style, vec![text])
    });
    let root = element("root", &json!([]), children.collect());
    let screens: Vec<_> = screens
        .iter()
        .map(|id| {
            json!({"id": id, "name": id, "component": "page", "origin": "syntax",
                "location": location()})
        })
        .collect();
    json!({"schemaVersion": 1, "extractor": {"name": "test", "version": "1"},
        "files": [{"path": "a.html", "language": "html", "sha256": "0".repeat(64)}],
        "components": [{"id": "page", "name": "page", "location": location(), "root": root}],
        "screens": screens})
}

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
        archive
            .draw_anew(&names[screen], picture, &env, &surface)
            .expect("the screen of the run");
    };
    println!("start {}", held());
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
        println!("{screen}: {} of {limit}", held() as i64 - empty as i64);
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
    while archive.draw_next(&env, &surface) {}
    // As many as fit: at least the nine that were planned for, and no room for one more.
    let is_full = || held() + whole > limit;
    let first = drawn(&archive);
    println!("{} of {IN_VIEW} in view drawn", first.len());
    println!("held {} of {limit}", held());
    if std::env::var_os("WEIGH").is_some() {
        for card in 0..SCREENS {
            let before = held();
            let had = archive.cards[card].frame.is_ok();
            archive.cards[card].frame = Err(String::new());
            if card < 32 {
                println!("card {card}: drawn {had}, frees {}", before - held());
            }
        }
        println!("without pictures {}", held());
        return;
    }
    assert!((9..IN_VIEW).contains(&first.len()), "{first:?}");
    assert!(is_full(), "{} of {limit}: {first:?}", held());
    assert!(held() <= bound, "{} of {bound}", held());
    assert_eq!(first, (0..first.len()).collect::<Vec<_>>());
    for card in &archive.cards {
        if let Err(reason) = &card.frame {
            let said = ["Waiting to be drawn", "Not drawn: the screens in view"];
            assert!(said.iter().any(|said| reason.starts_with(said)), "{reason}");
        }
    }

    // The map moves: other screens are in view now, and one of them is selected.
    archive.show([75].into_iter().chain(60..75).collect());
    while archive.draw_next(&env, &surface) {}
    let second = drawn(&archive);
    assert!(second.contains(&75) && second.contains(&60), "{second:?}");
    assert!(is_full(), "{} of {limit}: {second:?}", held());

    let most = MOST.load(Relaxed);
    println!("limit {limit}, most {most}");
    assert!(most <= bound + needed, "{most} of {bound}");
    assert!(held() <= bound, "{} of {bound}", held());
}

#[test]
fn a_hundred_large_screens_stay_within_the_limit() {
    stays_within(60);
}

/// 20 MB each, as the pages of real apps: `cargo test --release -- --ignored`.
#[test]
#[ignore = "takes minutes in a debug build"]
fn a_hundred_screens_of_twenty_megabytes_stay_within_the_limit() {
    stays_within(4000);
}
