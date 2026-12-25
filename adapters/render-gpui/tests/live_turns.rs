//! Pictures from a running server that are laid out in parts: the old picture stays until the
//! new one is whole, and the new one is that of a layout at once.

#![cfg(any(target_os = "macos", target_os = "linux"))]

mod pages;

use dui_core::source_model::share_styles;
use dui_render_gpui::{
    RenderEnv,
    viewer::{Archive, Drawing, Surface},
};
use pages::{model, surface};
use serde_json::json;

struct Run {
    archive: Archive,
    names: Vec<String>,
    env: RenderEnv,
    surface: Surface,
}

impl Run {
    /// Three drawn screens of one element, all of them in view.
    fn new() -> Self {
        let names: Vec<_> = (0..3).map(|number| format!("screen{number}")).collect();
        let (env, surface) = (RenderEnv::default(), surface());
        let mut archive = Archive::read(&model(&names, 1).to_string()).expect("a run");
        archive.lay_out(&env, &surface, None);
        archive.show(vec![0, 1, 2]);
        Self {
            archive,
            names,
            env,
            surface,
        }
    }

    /// Takes a picture of `elements` elements in, whether or not it can be read again.
    fn take(&mut self, screen: usize, elements: usize, shared: bool) {
        assert!(self.is_begun(screen, elements, shared));
    }

    /// The same, and whether the picture is to be drawn at once.
    fn is_begun(&mut self, screen: usize, elements: usize, shared: bool) -> bool {
        let name = &self.names[screen];
        let model = model(std::slice::from_ref(name), elements);
        let text = if shared {
            share_styles(model).to_string()
        } else {
            model.to_string()
        };
        let picture = Archive::read(&text).expect("a picture");
        self.archive.take_anew(name, picture).expect("the screen")
    }

    /// Takes in that the app has all screens but `gone`.
    fn follow(&mut self, gone: Option<usize>) {
        let gone = gone.map(|screen| self.names[screen].as_str());
        let there = self.names.iter().filter(|name| Some(name.as_str()) != gone);
        let nodes: Vec<_> = there
            .map(|name| json!({"kind": "screen", "id": name, "label": format!("/{name}")}))
            .collect();
        let gone: Vec<_> = gone.into_iter().collect();
        let map = json!({"nodes": nodes, "edges": [], "gone": gone});
        self.archive.follow_map(&map, None).expect("a map");
    }

    /// Why a screen has no picture.
    fn missing(&self, screen: usize) -> Option<&str> {
        let frame = self.archive.cards[screen].frame.as_ref();
        frame.err().map(String::as_str)
    }

    /// Does one step of the picture of `screen`.
    fn step(&mut self, screen: usize) -> Drawing {
        let name = &self.names[screen];
        self.archive
            .go_on_with(name, &self.env, &self.surface, || true)
    }

    /// Does one step of the first picture in view that is not drawn yet.
    fn step_of_any(&mut self) -> Drawing {
        self.archive.draw_next(&self.env, &self.surface, || true)
    }

    fn finish(&mut self, screen: usize) -> usize {
        let steps = (0..).take_while(|_| self.step(screen) == Drawing::Unfinished);
        steps.count()
    }

    /// The places of all boxes of a screen.
    fn boxes(&self, screen: usize) -> String {
        let frame = self.archive.cards[screen].frame.as_ref();
        format!("{:?}", frame.expect("a picture").layout.tree)
    }
}

#[test]
fn the_old_picture_stands_until_the_new_one_is_whole() {
    let mut run = Run::new();
    for shared in [true, false] {
        run.take(1, 1, shared);
        run.finish(1);
        let old = run.boxes(1);
        run.take(1, 40, shared);
        let mut steps = 0;
        while run.step(1) == Drawing::Unfinished {
            steps += 1;
            assert_eq!(run.boxes(1), old);
        }
        assert!(steps > 100, "{steps}");
        let new = run.boxes(1);
        assert_ne!(new, old);
        assert_eq!(run.step(1), Drawing::Nothing);
        // The same page at once.
        run.take(2, 40, shared);
        let name = run.names[2].clone();
        let drawn = run
            .archive
            .go_on_with(&name, &run.env, &run.surface, || false);
        assert_eq!(drawn, Drawing::Done);
        assert_eq!(run.boxes(2), new);
    }
}

#[test]
fn a_newer_picture_ends_the_layout_of_the_one_before() {
    let mut run = Run::new();
    run.take(1, 20, true);
    run.finish(1);
    let newest = run.boxes(1);
    run.take(1, 40, true);
    for _ in 0..50 {
        assert_eq!(run.step(1), Drawing::Unfinished);
    }
    run.take(1, 20, true);
    run.finish(1);
    assert_eq!(run.boxes(1), newest);
}

#[test]
fn a_screen_whose_layout_gave_way_to_another_is_drawn_after_it() {
    let mut run = Run::new();
    run.take(2, 40, true);
    for _ in 0..50 {
        assert_eq!(run.step(2), Drawing::Unfinished);
    }
    run.take(0, 40, true);
    let mut next = |late: bool| run.archive.draw_next(&run.env, &run.surface, || late);
    assert_eq!(next(true), Drawing::Unfinished);
    assert_eq!([next(false), next(false)], [Drawing::Done; 2]);
    assert_eq!(next(false), Drawing::Nothing);
    assert_eq!(run.boxes(0), run.boxes(2));
}

#[test]
fn a_removed_screen_shows_neither_its_old_picture_nor_the_one_in_the_making() {
    const REMOVED: Option<&str> = Some("This screen was removed from the app");
    let mut run = Run::new();
    run.take(1, 1, true);
    run.finish(1);
    let old = run.boxes(1);
    run.take(1, 40, true);
    assert_eq!(run.step(1), Drawing::Unfinished);
    assert_eq!(run.boxes(1), old);
    run.follow(Some(1));
    assert_eq!(run.missing(1), REMOVED);
    assert_eq!(run.finish(1), 0, "nothing is left to draw");
    // Neither does a new layout of all screens bring one back.
    run.archive.lay_out(&run.env, &run.surface, None);
    while run.archive.draw_next(&run.env, &run.surface, || false) != Drawing::Nothing {}
    assert_eq!(run.missing(1), REMOVED);

    run.follow(None);
    assert_eq!(run.missing(1), Some("Waiting to be drawn"));
    run.take(1, 40, true);
    assert_eq!(run.step(1), Drawing::Unfinished);
    assert_eq!(
        run.missing(1),
        Some("Waiting to be drawn"),
        "not the old one"
    );
    run.finish(1);
    assert_ne!(run.boxes(1), old);
}

#[test]
fn a_screen_that_changes_out_of_view_comes_back_with_its_old_picture() {
    let mut run = Run::new();
    run.take(1, 1, true);
    run.finish(1);
    let old = run.boxes(1);
    run.archive.show(vec![0, 2]);
    assert!(!run.is_begun(1, 40, true));
    assert_eq!(run.boxes(1), old);
    assert_eq!(run.step_of_any(), Drawing::Nothing, "nobody sees it");
    run.archive.show(vec![1]);
    while run.step_of_any() == Drawing::Unfinished {
        assert_eq!(run.boxes(1), old);
    }
    assert_ne!(run.boxes(1), old);
}
