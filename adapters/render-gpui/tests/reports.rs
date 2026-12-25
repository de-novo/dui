//! What a picture does not show is found out when somebody asks, and is then the same as if it
//! had been found out with the picture.

#![cfg(any(target_os = "macos", target_os = "linux"))]

use dui_render_gpui::{
    Card, RenderEnv, RenderReport,
    viewer::{Archive, Surface},
};
use gpui::{PlatformTextSystem, TextSystem, WindowTextSystem};
use serde_json::{Value, json};
use std::{rc::Rc, sync::Arc};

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
    Surface {
        device_scale: 1.0,
        text: Rc::new(WindowTextSystem::new(Arc::new(TextSystem::new(fonts)))),
    }
}

/// A run of two screens, each with one element that has an unresolved color.
fn run() -> Value {
    let location = json!({"file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1});
    let color = json!({"property": "color", "value": {"kind": "unresolved",
        "reason": "no build", "text": "var(--ink)"}, "from": {"syntax": "stylesheet",
        "text": "color: var(--ink)", "location": location}});
    let text = json!({"kind": "text", "id": "text", "location": location,
        "parts": [{"kind": "literal", "value": "Hello"}]});
    let root = json!({"kind": "element", "id": "root", "tag": "div", "location": location,
        "style": [color], "children": [text]});
    let screens = ["a", "b"].map(|id| {
        json!({"id": id, "name": id, "component": "page", "origin": "syntax",
            "location": location})
    });
    json!({"schemaVersion": 1, "extractor": {"name": "test", "version": "1"},
        "files": [{"path": "a.html", "language": "html", "sha256": "0".repeat(64)}],
        "components": [{"id": "page", "name": "page", "location": location, "root": root}],
        "screens": screens})
}

#[test]
fn a_report_is_made_in_turns_for_the_screen_somebody_asks_about() {
    let (run, env, surface) = (run(), RenderEnv::default(), surface());
    let mut archive = Archive::read(&run.to_string()).expect("run");
    archive.lay_out(&env, &surface, None);
    let known = |archive: &Archive, card: usize| -> Option<Rc<RenderReport>> {
        let frame = archive.cards[card].frame.as_ref().expect("a picture");
        frame.known_report()
    };
    assert!(known(&archive, 0).is_none() && known(&archive, 1).is_none());

    let mut turns = 0;
    while archive.go_on_with_reports(&[1], || true) {
        turns += 1;
    }
    assert!(turns > 3, "{turns} turns");
    assert!(known(&archive, 0).is_none(), "nobody asked about it");
    let made = known(&archive, 1).expect("the report");
    assert!(
        made.unresolved
            .iter()
            .any(|issue| issue.property == "color"),
        "{made:?}"
    );

    let card = Card::lay_out(&run, &env, None, surface.text).expect("card");
    let at_once = card.report(&run);
    assert_eq!(made.unresolved, at_once.unresolved);
    assert_eq!(made.unrenderable, at_once.unrenderable);
    assert!(Rc::ptr_eq(&at_once, &card.report(&run)), "made once");
}
