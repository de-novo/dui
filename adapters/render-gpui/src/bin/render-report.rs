//! Prints the shared-layout render report of each model without drawing it.
//! `render-report MODEL...` writes one line per issue: `MODEL<TAB>KIND<TAB>PROPERTY<TAB>REASON`.

use dui_render_gpui::{
    RenderEnv, RenderReport, analyze_model, layout_shared, render_env_for_model, report_layout,
    resolve_document_color_scheme,
};
use gpui::prelude::*;
use gpui::{WindowOptions, div};
use serde_json::Value;
use std::{env, fs, process, rc::Rc};

struct Empty;

impl Render for Empty {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
    }
}

fn report(path: &str, text: Rc<gpui::WindowTextSystem>) -> Result<RenderReport, String> {
    let model: Value = fs::read_to_string(path)
        .map_err(|error| error.to_string())
        .and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string()))?;
    let (color_scheme, color_scheme_unproven) = resolve_document_color_scheme(&model, None);
    let env = render_env_for_model(
        &model,
        &RenderEnv {
            width: 390.0,
            height: 844.0,
            font_scale: 1.0,
            root_font_size: 16.0,
            // Not that of this computer's screen, so that every computer gives the same report.
            device_scale: 1.0,
            color_scheme,
            color_scheme_unproven,
            unresolved_labels: true,
            asset_dir: None,
            page_references: Default::default(),
        },
    );
    let mut report = analyze_model(&model, &env);
    // Only the layout knows which font sizes and spacing it could resolve.
    let layout = layout_shared(&model, &env, None, text)?;
    report_layout(&mut report, &layout.tree);
    Ok(report)
}

fn main() {
    let models: Vec<String> = env::args().skip(1).collect();
    if models.is_empty() {
        eprintln!("usage: render-report MODEL...");
        process::exit(2);
    }
    dui_render_gpui::run_application(move |cx| {
        let opened = cx.open_window(
            WindowOptions {
                show: false,
                focus: false,
                ..Default::default()
            },
            move |window, cx| {
                for path in models {
                    let report = match report(&path, window.text_system().clone()) {
                        Ok(report) => report,
                        Err(error) => {
                            println!("{path}\terror\t-\t{error}");
                            continue;
                        }
                    };
                    for (kind, issues) in [
                        ("unresolved", &report.unresolved),
                        ("unrenderable", &report.unrenderable),
                    ] {
                        for issue in issues {
                            println!("{path}\t{kind}\t{}\t{}", issue.property, issue.reason);
                        }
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
