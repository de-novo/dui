//! `frame-time LIST ASSETS [COUNT]`: the milliseconds it takes to draw a map of COUNT cards,
//! laid out from the models named in LIST, while it moves and zooms. Its window stays hidden.
//! With `AT_ONCE` every frame paints every card from its boxes, as the pictures of saved runs do.

#[cfg(target_family = "wasm")]
fn main() {}

#[cfg(not(target_family = "wasm"))]
fn main() {
    native::main();
}

#[cfg(not(target_family = "wasm"))]
mod native {
    use dui_render_gpui::{Card, Pace, card_env};
    use gpui::{
        AnyWindowHandle, App, Bounds, ContentMask, Context, IntoElement, Pixels, Point, Render,
        Styled, Window, WindowBounds, WindowOptions, canvas, point, prelude::*, px, size,
    };
    use serde_json::Value;
    use std::{
        cell::{Cell, RefCell},
        env, fs,
        path::PathBuf,
        process,
        rc::Rc,
        time::Instant,
    };

    const WINDOW: (f32, f32) = (1440.0, 920.0);
    const COLUMNS: usize = 6;

    /// Where the map stands: device-independent pixels to a CSS pixel, and its corner.
    #[derive(Clone, Copy)]
    struct Camera {
        zoom: f32,
        origin: Point<Pixels>,
    }

    struct Map {
        cards: Vec<Rc<Card>>,
        camera: Rc<Cell<Camera>>,
        shown: Rc<Cell<Shown>>,
    }

    /// What the last frame showed, and whether it left something to paint.
    #[derive(Clone, Copy, Default)]
    struct Shown {
        cards: usize,
        unready: bool,
    }

    impl Render for Map {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (cards, camera) = (self.cards.clone(), self.camera.get());
            let shown = self.shown.clone();
            let exact = env::var_os("AT_ONCE").is_some();
            canvas(
                |_, _, _| (),
                move |view, _, window, cx| {
                    dui_render_gpui::begin_frame(window);
                    let mut cards_shown = 0;
                    let mut pace = Pace::default();
                    let mut in_view = Vec::new();
                    window.with_content_mask(Some(ContentMask { bounds: view }), |window| {
                        for (at, card) in cards.iter().enumerate() {
                            let (width, height) = (WINDOW.0 * camera.zoom, WINDOW.1 * camera.zoom);
                            let place = point(
                                px(width * 1.1 * (at % COLUMNS) as f32),
                                px(height * 1.1 * (at / COLUMNS) as f32),
                            );
                            let bounds = Bounds {
                                origin: camera.origin + place,
                                size: size(px(width), px(height)),
                            };
                            if !bounds.intersects(&view) {
                                continue;
                            }
                            cards_shown += 1;
                            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                                if exact {
                                    card.paint(bounds.origin, camera.zoom, window, cx);
                                } else {
                                    in_view.push((card, bounds));
                                    card.paint_on_map(
                                        bounds.origin,
                                        camera.zoom,
                                        &mut pace,
                                        window,
                                        cx,
                                    );
                                }
                            });
                        }
                        for (card, bounds) in in_view {
                            card.prepare_to_move(bounds, &mut pace, window, cx);
                        }
                    });
                    shown.set(Shown {
                        cards: cards_shown,
                        unready: pace.needs_frame(),
                    });
                },
            )
            .size_full()
        }
    }

    /// Lays every card out and lets go of its model.
    fn lay_out(list: &str, assets: &str, count: usize, window: &Window) -> Vec<Rc<Card>> {
        let paths: Vec<&str> = list.lines().collect();
        (0..count)
            .filter_map(|at| {
                let path = paths[at % paths.len()];
                let model: Value = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
                let env = card_env(&model, WINDOW.0, WINDOW.1, Some(PathBuf::from(assets)));
                let card = Card::lay_out(&model, &env, None, window.text_system().clone());
                card.map_err(|error| eprintln!("{path}: {error}")).ok()
            })
            .map(Rc::new)
            .collect()
    }

    /// Draws `frames` frames, each after `step` moved the camera, or with 0 until every card is
    /// exact, and prints how long they took.
    fn drive(
        name: &str,
        frames: usize,
        step: impl Fn(&mut Camera),
        (camera, shown): (&Cell<Camera>, &Cell<Shown>),
        window: &mut Window,
        cx: &mut App,
    ) {
        let mut times: Vec<f64> = Vec::new();
        let mut most = 0;
        let most_frames = if frames == 0 { 3000 } else { frames };
        while times.len() < most_frames {
            let mut next = camera.get();
            step(&mut next);
            camera.set(next);
            window.refresh();
            let start = Instant::now();
            window.draw(cx).clear(cx);
            times.push(start.elapsed().as_secs_f64() * 1e3);
            most = most.max(shown.get().cards);
            if frames == 0 && !shown.get().unready {
                break;
            }
        }
        let first = times[0];
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        times.sort_by(f64::total_cmp);
        let part = |share: f64| times[((times.len() - 1) as f64 * share) as usize];
        println!(
            "{name:<18} frames {:>4}  cards {most:>2}  first {first:7.1}  mean {mean:7.1}  half {:7.1}  95% {:7.1}  max {:7.1} ms",
            times.len(),
            part(0.5),
            part(0.95),
            part(1.0)
        );
    }

    fn measure(
        camera: &Rc<Cell<Camera>>,
        shown: &Rc<Cell<Shown>>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let watched = (&**camera, &**shown);
        let pan = |x: f32, y: f32| move |camera: &mut Camera| camera.origin += point(px(x), px(y));
        let zoom = |factor: f32| {
            move |camera: &mut Camera| {
                let middle = point(px(WINDOW.0 / 2.0), px(WINDOW.1 / 2.0));
                camera.origin = middle + (camera.origin - middle) * factor;
                camera.zoom *= factor;
            }
        };
        drive("all, getting ready", 0, |_| (), watched, window, cx);
        drive("all, still", 20, |_| (), watched, window, cx);
        drive("all, moving", 40, pan(3.3, 1.7), watched, window, cx);
        drive("zooming in", 60, zoom(1.032), watched, window, cx);
        drive("near, moving", 40, pan(-11.3, -7.7), watched, window, cx);
        drive("near, getting ready", 0, |_| (), watched, window, cx);
        drive("near, still", 20, |_| (), watched, window, cx);
        drive("zooming out", 60, zoom(1.0 / 1.032), watched, window, cx);
        drive("all again, ready", 0, |_| (), watched, window, cx);
        drive("all again, still", 20, |_| (), watched, window, cx);
    }

    /// Every card is new while the map shows some of them twice as large, as after a save.
    fn measure_new_cards(
        cards: &[Rc<Card>],
        watched: (&Cell<Camera>, &Cell<Shown>),
        window: &mut Window,
        cx: &mut App,
    ) {
        for card in cards {
            card.let_go();
        }
        let home = watched.0.replace(Camera {
            zoom: 2.0,
            origin: point(px(-900.0), px(-500.0)),
        });
        drive("new, getting ready", 0, |_| (), watched, window, cx);
        drive("new, still", 20, |_| (), watched, window, cx);
        let older = cards.iter().map(|card| {
            let both = card.kept_bytes();
            card.let_go_of_older();
            both - card.kept_bytes()
        });
        let older = older.max().unwrap_or(0);
        println!("the largest whole picture {:.2} MB", older as f64 / 1e6);
        watched.0.set(home);
    }

    pub fn main() {
        let args: Vec<String> = env::args().skip(1).collect();
        let list = fs::read_to_string(&args[0]).expect("the list of models");
        let count = args.get(2).and_then(|text| text.parse().ok()).unwrap_or(29);
        dui_render_gpui::run_application(move |cx| {
            let bounds = Bounds {
                origin: Point::default(),
                size: size(px(WINDOW.0), px(WINDOW.1)),
            };
            let camera = Rc::new(Cell::new(Camera {
                zoom: 0.14,
                origin: point(px(20.0), px(20.0)),
            }));
            let shown = Rc::new(Cell::new(Shown::default()));
            let options = WindowOptions {
                show: false,
                focus: false,
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            let weighed: Rc<RefCell<Vec<Rc<Card>>>> = Rc::default();
            let filled = weighed.clone();
            let (seen, counted) = (camera.clone(), shown.clone());
            let opened = cx.open_window(options, move |window, cx| {
                let cards = lay_out(&list, &args[1], count, window);
                *filled.borrow_mut() = cards.clone();
                cx.new(|_| Map {
                    cards,
                    camera: seen,
                    shown: counted,
                })
            });
            cx.spawn(async move |cx| {
                let window: AnyWindowHandle = opened.await.expect("a window").into();
                let done = window.update(cx, |_, window, cx| {
                    println!("scale {}", window.scale_factor());
                    measure(&camera, &shown, window, cx);
                    let kept: usize = weighed.borrow().iter().map(|card| card.kept_bytes()).sum();
                    println!(
                        "kept {:.1} MB in {} cards",
                        kept as f64 / 1e6,
                        weighed.borrow().len()
                    );
                    let watched = (&*camera, &*shown);
                    measure_new_cards(&weighed.borrow(), watched, window, cx);
                });
                process::exit(i32::from(done.is_err()));
            })
            .detach();
        });
    }
}
