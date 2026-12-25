//! What a picture does not show is found out when somebody asks, and is then the same as if it
//! had been found out with the picture.

#![cfg(any(target_os = "macos", target_os = "linux"))]

use dui_render_gpui::{
    Card, RenderEnv, RenderReport,
    viewer::{Archive, Drawing, Surface},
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

/// A run of the screens `ids`, each with one element that has an unresolved `property`.
fn run_of(ids: &[&str], property: &str) -> Value {
    let location = json!({"file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1});
    let color = json!({"property": property, "value": {"kind": "unresolved",
        "reason": "no build", "text": "var(--ink)"}, "from": {"syntax": "stylesheet",
        "text": "color: var(--ink)", "location": location}});
    let text = json!({"kind": "text", "id": "text", "location": location,
        "parts": [{"kind": "literal", "value": "Hello"}]});
    let root = json!({"kind": "element", "id": "root", "tag": "div", "location": location,
        "style": [color], "children": [text]});
    let screen = |id: &&str| {
        json!({"id": id, "name": id, "component": "page", "origin": "syntax",
            "location": location})
    };
    let screens: Vec<_> = ids.iter().map(screen).collect();
    json!({"schemaVersion": 1, "extractor": {"name": "test", "version": "1"},
        "files": [{"path": "a.html", "language": "html", "sha256": "0".repeat(64)}],
        "components": [{"id": "page", "name": "page", "location": location, "root": root}],
        "screens": screens})
}

fn run() -> Value {
    run_of(&["a", "b"], "color")
}

fn known(archive: &Archive, card: usize) -> Option<Rc<RenderReport>> {
    let frame = archive.cards[card].frame.as_ref().expect("a picture");
    frame.known_report()
}

fn drawn(env: &RenderEnv, surface: &Surface) -> Archive {
    let mut archive = Archive::read(&run().to_string()).expect("run");
    archive.lay_out(env, surface, None);
    archive.show(vec![0, 1]);
    archive
}

/// Draws a picture of the screen `a` that has an unresolved `property`.
fn save(archive: &mut Archive, property: &str, env: &RenderEnv, surface: &Surface) {
    let picture = Archive::read(&run_of(&["a"], property).to_string()).expect("a picture");
    assert_eq!(archive.take_anew("a", picture), Ok(true));
    let drawing = archive.go_on_with("a", env, surface, || false);
    assert_eq!(drawing, Drawing::Done);
}

/// The unresolved properties of the element. The run declares no root font size either.
fn properties(report: &RenderReport) -> Vec<&str> {
    let issues = report.unresolved.iter();
    let properties = issues.map(|issue| issue.property.as_str());
    properties.filter(|name| *name != "rootFontSize").collect()
}

#[test]
fn a_new_picture_shows_before_its_report_is_begun() {
    let (env, surface) = (RenderEnv::default(), surface());
    let mut archive = drawn(&env, &surface);
    assert!(
        archive.go_on_with_reports(&[0], || false),
        "asks for a frame"
    );
    assert!(known(&archive, 0).is_none());
    assert!(archive.go_on_with_reports(&[0], || false));
    assert!(known(&archive, 0).is_some());
    assert!(!archive.go_on_with_reports(&[0], || false));
}

#[test]
fn a_second_save_drops_the_report_about_the_first() {
    let (env, surface) = (RenderEnv::default(), surface());
    let mut archive = drawn(&env, &surface);
    while archive.go_on_with_reports(&[0], || false) {}
    let before = known(&archive, 0).expect("the report");

    save(&mut archive, "order", &env, &surface);
    for _ in 0..3 {
        assert!(archive.go_on_with_reports(&[0], || true));
    }
    let first = archive.cards[0].frame.clone().expect("a picture");
    save(&mut archive, "opacity", &env, &surface);
    let mut turns = 0;
    while known(&archive, 0).is_none() {
        let earlier = archive.earlier_report("a").expect("the one before");
        assert!(Rc::ptr_eq(&earlier, &before));
        assert!(archive.go_on_with_reports(&[0], || true));
        turns += 1;
    }
    assert!(turns > 3, "{turns} turns");
    assert!(first.known_report().is_none(), "nobody sees that picture");
    let made = known(&archive, 0).expect("the report");
    assert_eq!(properties(&made), ["opacity"]);
}

#[test]
fn another_selection_ends_the_report_and_shows_nothing_of_it() {
    let (env, surface) = (RenderEnv::default(), surface());
    let mut archive = drawn(&env, &surface);
    while archive.go_on_with_reports(&[0], || false) {}
    save(&mut archive, "opacity", &env, &surface);
    for _ in 0..3 {
        assert!(archive.go_on_with_reports(&[0], || true));
    }
    assert!(
        archive.earlier_report("b").is_none(),
        "that is another screen"
    );
    while archive.go_on_with_reports(&[1], || true) {}
    assert!(known(&archive, 0).is_none());
    assert_eq!(properties(&known(&archive, 1).expect("b")), ["color"]);
    assert!(archive.earlier_report("a").is_none(), "b came between");

    while archive.go_on_with_reports(&[0], || true) {}
    assert_eq!(properties(&known(&archive, 0).expect("a")), ["opacity"]);
}

#[test]
fn a_report_is_made_in_turns_for_the_screen_somebody_asks_about() {
    let (run, env, surface) = (run(), RenderEnv::default(), surface());
    let mut archive = Archive::read(&run.to_string()).expect("run");
    archive.lay_out(&env, &surface, None);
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
