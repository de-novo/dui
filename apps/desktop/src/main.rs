mod draw_cards;
mod i18n;
mod layout;
mod live;
mod model_card;
mod options;
mod screen_graph;
mod snapshot;
mod store;
mod tokens;
mod view;

use gpui_kit::{
    AppContext, Bounds, WindowBounds, WindowOptions,
    assets::Assets,
    component::{Theme, TitleBar},
    px, size,
};
use options::LaunchOptions;
use serde_json::json;
use std::env;
use view::DuiDesktopView;

fn main() {
    let mut opts = LaunchOptions::parse(env::args().skip(1));
    let done = if let Some(list) = opts.draw_cards.take() {
        draw_cards::draw_cards(&list)
    } else if let Some(out) = opts.snapshot_out.take() {
        snapshot::run_snapshot(opts, &out).map(|report| println!("{report}"))
    } else {
        run_window(opts);
        Ok(())
    };
    if let Err(err) = done {
        eprintln!("{}", json!({"ok": false, "error": err}));
        std::process::exit(1);
    }
}

fn run_window(opts: LaunchOptions) {
    let platform = gpui_kit::platform::current_platform(false);
    let fonts = platform.text_system();
    gpui_kit::Application::with_platform(platform)
        .with_assets(Assets)
        .run(move |cx| {
            dui_render_gpui::register_text_system(cx, fonts);
            gpui_kit::init(cx);
            Theme::change(tokens::theme_mode(opts.dark), None, cx);
            let window_size = size(
                px(opts.viewport_width as f32),
                px(opts.viewport_height as f32),
            );
            let bounds = Bounds::centered(None, window_size, cx);
            // The window opens asynchronously; dropping the task would cancel it.
            gpui_kit::TaskExt::detach_and_log_err(
                gpui_kit::open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        ..TitleBar::window_options()
                    },
                    cx,
                    move |window, cx| cx.new(|cx| DuiDesktopView::new(opts, window, cx)),
                ),
                cx,
            );
            cx.activate(true);
        });
}
