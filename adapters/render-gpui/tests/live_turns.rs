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
        let name = &self.names[screen];
        let model = model(std::slice::from_ref(name), elements);
        let text = if shared {
            share_styles(model).to_string()
        } else {
            model.to_string()
        };
        let picture = Archive::read(&text).expect("a picture");
        assert_eq!(self.archive.take_anew(name, picture), Ok(true));
    }

    /// Does one step of the picture of `screen`.
    fn step(&mut self, screen: usize) -> Drawing {
        let name = &self.names[screen];
        self.archive
            .go_on_with(name, &self.env, &self.surface, || true)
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
