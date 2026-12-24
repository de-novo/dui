//! Lays out many models in one GPUI application and writes the boxes of each, without
//! drawing them. `layout-boxes LIST`, where each line of `LIST` is
//! `MODEL<TAB>OUT<TAB>WIDTH<TAB>HEIGHT`.

use dui_render_gpui::{
    RenderEnv, flatten_layout_evidence, layout_shared, render_env_for_model,
    resolve_document_color_scheme,
};
use gpui::prelude::*;
use gpui::{WindowOptions, div};
use serde_json::{Value, json};
use std::{env, fs, path::PathBuf, process, rc::Rc};

struct Empty;

impl Render for Empty {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
    }
}

fn boxes(
    model: &str,
    width: f32,
    height: f32,
    text: Rc<gpui::WindowTextSystem>,
) -> Result<Value, String> {
    let model: Value = fs::read_to_string(model)
        .map_err(|error| error.to_string())
        .and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string()))?;
    let (color_scheme, color_scheme_unproven) = resolve_document_color_scheme(&model, None);
    let env = render_env_for_model(
        &model,
        &RenderEnv {
            width,
            height,
            font_scale: 1.0,
            root_font_size: 16.0,
            // Not that of this computer's screen, so that every computer gives the same boxes,
            // which are compared with those of a browser at 1x.
            device_scale: 1.0,
            color_scheme,
            color_scheme_unproven,
            unresolved_labels: true,
            asset_dir: None,
            page_references: Default::default(),
        },
    );
    let layout = layout_shared(&model, &env, None, text).map_err(|error| error.to_string())?;
    let context = layout.paint_context(&model, &env);
    serde_json::to_value(flatten_layout_evidence(&layout.tree, context.as_ref()))
        .map_err(|error| error.to_string())
}

fn main() {
    let Some(list) = env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: layout-boxes LIST");
        process::exit(2);
    };
    let list = fs::read_to_string(&list).unwrap_or_else(|error| {
        eprintln!("layout-boxes: failed to read {}: {error}", list.display());
        process::exit(2);
    });
    dui_render_gpui::run_application(move |cx| {
        let opened = cx.open_window(
            WindowOptions {
                show: false,
                focus: false,
                ..Default::default()
            },
            move |window, cx| {
                for line in list.lines() {
                    let fields: Vec<_> = line.split('\t').collect();
                    let [model, out, width, height] = fields[..] else {
                        eprintln!("layout-boxes: bad line {line}");
                        continue;
                    };
                    let result = match (width.parse(), height.parse()) {
                        (Ok(width), Ok(height)) => {
                            boxes(model, width, height, window.text_system().clone())
                        }
                        _ => Err("bad viewport".to_owned()),
                    };
                    let value = result.unwrap_or_else(|error| json!({ "error": error }));
                    if let Err(error) = fs::write(out, format!("{value}\n")) {
                        eprintln!("layout-boxes: failed to write {out}: {error}");
                    }
                }
                cx.new(|_| Empty)
            },
        );
        cx.spawn(async move |_| {
            let failed = opened.await.is_err();
            process::exit(i32::from(failed));
        })
        .detach();
    });
}
