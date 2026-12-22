//! Prints the shared-layout render report of each model without opening a window.
//! `render-report MODEL...` writes one line per issue: `MODEL<TAB>KIND<TAB>PROPERTY<TAB>REASON`.

use dui_render_gpui::{RenderEnv, analyze_for_layout, resolve_document_color_scheme};
use serde_json::Value;
use std::{env, fs, process};

fn main() {
    let models: Vec<String> = env::args().skip(1).collect();
    if models.is_empty() {
        eprintln!("usage: render-report MODEL...");
        process::exit(2);
    }
    for path in models {
        let model: Value = match fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string()))
        {
            Ok(model) => model,
            Err(error) => {
                println!("{path}\terror\t-\t{error}");
                continue;
            }
        };
        let (color_scheme, color_scheme_unproven) = resolve_document_color_scheme(&model, None);
        let env = RenderEnv {
            width: 390.0,
            height: 844.0,
            font_scale: 1.0,
            root_font_size: 16.0,
            color_scheme,
            color_scheme_unproven,
            unresolved_labels: true,
            asset_dir: None,
        };
        let report = analyze_for_layout(&model, &env, true);
        for (kind, issues) in [
            ("unresolved", &report.unresolved),
            ("unrenderable", &report.unrenderable),
        ] {
            for issue in issues {
                println!("{path}\t{kind}\t{}\t{}", issue.property, issue.reason);
            }
        }
    }
}
