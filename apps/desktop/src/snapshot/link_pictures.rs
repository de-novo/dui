//! Draws both viewers while somebody follows the links of a saved run.
use super::{capture, drawn_app, open_offscreen, open_view, render_frame, settle};
use crate::options::{LaunchOptions, ViewMode};
use dui_render_gpui::viewer::{Archive, Viewer};
use gpui_kit::{AnyWindowHandle, AppContext as _, HeadlessAppContext, test::TestWindowExt as _};
use std::{fs, path::PathBuf};

const SIZES: [(u32, u32); 2] = [(1440, 920), (390, 844)];

fn folder(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("missing {name}")))
}

/// Presses each key and draws what follows.
fn draw(
    cx: &mut HeadlessAppContext,
    handle: AnyWindowHandle,
    name: &str,
    keys: &[&str],
    frame: impl Fn(&mut HeadlessAppContext) -> Result<(), String>,
) {
    let out = folder("DUI_LINK_PICTURES");
    fs::create_dir_all(&out).expect("folder");
    for (step, key) in std::iter::once(&"").chain(keys).enumerate() {
        if !key.is_empty() {
            cx.update_window(handle, |_, window, cx| window.press(key, cx))
                .expect("window");
        }
        for _ in 0..400 {
            cx.run_until_parked();
            frame(cx).expect("frame");
            let asked = cx.update_window(handle, |_, window, cx| window.simulate_next_frame(cx));
            if asked.expect("window") == 0 {
                break;
            }
        }
        let file = out.join(format!("{name}-{step:02}.png"));
        cx.update_window(handle, |_, window, _| capture(window, &file))
            .expect("window")
            .expect("picture");
    }
}

#[test]
#[ignore = "requires a native renderer and a saved run in DUI_LINK_HOME and DUI_LINK_RUN"]
fn draw_the_links_of_a_saved_run() {
    let model = fs::read_to_string(folder("DUI_LINK_RUN").join("expanded-model.json"));
    let model = model.expect("the run's model");
    for size in SIZES {
        let name = format!("{}x{}", size.0, size.1);
        let archive = Archive::read(&model).expect("cards");
        let mut cx = drawn_app();
        let (handle, _) = open_view(&mut cx, size, move |window, cx| {
            let input = Ok((archive, "links".to_owned()));
            cx.new(|cx| Viewer::new(input, |_| {}, window, cx))
        })
        .expect("viewer");
        let keys = [
            "right",
            "l",
            "l",
            "enter",
            "l",
            "backspace",
            "shift-backspace",
        ];
        let frame = |cx: &mut HeadlessAppContext| render_frame(cx, handle);
        draw(&mut cx, handle, &format!("viewer-{name}"), &keys, frame);
        for full_1x in [false, true] {
            let mut cx = drawn_app();
            let opts = LaunchOptions {
                dui_home: folder("DUI_LINK_HOME"),
                viewport_width: size.0,
                viewport_height: size.1,
                view: ViewMode::Detail,
                full_1x,
                ..LaunchOptions::default()
            };
            let (handle, view) = open_offscreen(&mut cx, opts).expect("window");
            let keys = ["l", "l", "enter", "backspace", "shift-backspace"];
            let frame = |cx: &mut HeadlessAppContext| settle(cx, handle, &view);
            let name = format!("desktop-{name}-{full_1x}");
            draw(&mut cx, handle, &name, &keys, frame);
        }
    }
}
