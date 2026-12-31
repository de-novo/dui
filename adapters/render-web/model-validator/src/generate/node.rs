//! The padding layer must surround the red layer, even though both wrap one child.
use super::fixture::{color, decl, location, model, px, region_equal, source, standard_spec};
use serde_json::{Value, json};

fn layer(id: &str, style: &[Value], child: Value) -> Value {
    json!({"kind":"layer","id":id,"location":location(),"style":style,
 "from":source("layer fixture"),"children":[child]})
}

fn element(id: &str, size: (f64, f64), background: &str, children: &[Value]) -> Value {
    let style = [
        decl("width", px(size.0)),
        decl("height", px(size.1)),
        decl("background", color(background)),
    ];
    json!({"kind":"element","id":id,"tag":"div","location":location(),"style":style,"props":{},"children":children})
}

fn reference(outer: &str, inner: &str) -> String {
    format!(
        r##"<div style="width: 160px; height: 100px; background-color: #ffffff"><div style="{outer}"><div style="{inner}"><div style="width: 20px; height: 20px; background-color: #0000ff"></div></div></div></div>"##
    )
}

pub(super) fn draw(id: &str) -> Value {
    let child = element("child", (20., 20.), "#0000ff", &[]);
    let inner = layer(
        "inner",
        &[
            decl("background", color("#ff0000")),
            decl("width", px(40.)),
            decl("height", px(40.)),
        ],
        child,
    );
    let outer = layer(
        "outer",
        &[decl("paddingTop", px(10.)), decl("paddingStart", px(10.))],
        inner,
    );
    let root = element("root", (160., 100.), "#ffffff", &[outer]);
    let padding = "padding-top: 10px; padding-left: 10px";
    let red = "background-color: #ff0000; width: 40px; height: 40px";
    let spec = standard_spec(
        id,
        &reference(padding, red),
        &reference(red, padding),
        &[region_equal()],
        &[],
    );
    json!({"cell":id,"model":model(root),"spec":spec,
 "mapping":"reference page renders nested layer nodes as nested boxes in model order"})
}

#[test]
fn nested_layers_match_the_committed_capture() -> crate::Result<()> {
    let row = draw("node.layer");
    for (field, dir) in [("model", "cells"), ("spec", "specs")] {
        let file = crate::adapter_root().join(format!("fixtures/{dir}/node.layer.json"));
        assert_eq!(
            format!("{}\n", serde_json::to_string_pretty(&row[field])?),
            std::fs::read_to_string(file)?
        );
    }
    Ok(())
}
