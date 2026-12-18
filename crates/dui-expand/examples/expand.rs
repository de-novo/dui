use std::env;
use std::fs;

fn main() {
    let mut args = env::args().skip(1);
    let model_path = args.next().expect("model");
    let component = args.next().expect("component");
    let inputs_path = args.next();
    let width = args.next().and_then(|v| v.parse::<f64>().ok());
    let model: dui_core::source_model::SourceModel =
        serde_json::from_slice(&fs::read(model_path).expect("read model")).expect("parse model");
    let values = if let Some(path) = inputs_path {
        let inputs: serde_json::Value =
            serde_json::from_slice(&fs::read(path).expect("read inputs")).expect("parse inputs");
        dui_expand::input_values(&inputs, None).expect("inputs")
    } else {
        dui_expand::InputValues::default()
    };
    let expanded = dui_expand::expand_model(
        &model,
        &dui_expand::ExpandOptions {
            component,
            values,
            viewport: width.map(|width| dui_expand::Viewport {
                width,
                height: None,
                initial_font_size: 16.0,
                color_scheme: None,
                media: dui_expand::MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expand");
    println!(
        "{}",
        serde_json::to_string(&expanded.report).expect("report")
    );
    println!(
        "{}",
        serde_json::to_string_pretty(&expanded.model).expect("model")
    );
}
