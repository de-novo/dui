//! Large pages for the tests of the viewer, and what they are laid out for.

use dui_render_gpui::viewer::Surface;
use gpui::{PlatformTextSystem, TextSystem, WindowTextSystem};
use serde_json::{Value, json};
use std::{rc::Rc, sync::Arc};

#[cfg(target_os = "macos")]
fn fonts() -> Arc<dyn PlatformTextSystem> {
    Arc::new(gpui_platform_apple::AppleTextSystem::new())
}

/// With the fonts of the machine: GPUI ends the program when it finds none of its fallbacks.
#[cfg(target_os = "linux")]
fn fonts() -> Arc<dyn PlatformTextSystem> {
    Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("Roboto"))
}

pub fn surface() -> Surface {
    let fonts = fonts();
    let roboto = damascene_fonts_roboto::ROBOTO_REGULAR;
    fonts
        .add_fonts(vec![roboto.into()])
        .expect("the bundled font");
    let text = Arc::new(TextSystem::new(fonts));
    Surface {
        device_scale: 1.0,
        text: Rc::new(WindowTextSystem::new(text)),
    }
}

fn location() -> Value {
    json!({"file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1})
}

/// What an expanded page repeats on each of its elements.
fn style() -> Value {
    let sides = ["Top", "Right", "Bottom", "Left"].map(|side| format!("border{side}Width"));
    let edges = ["Top", "Bottom", "Start", "End"];
    let edges = edges.map(|edge| [format!("padding{edge}"), format!("margin{edge}")]);
    let lengths = sides.into_iter().chain(edges.into_iter().flatten());
    lengths
        .map(|property| {
            let text = format!(
                "{property}: 1px; /* {} */",
                "as the stylesheet has it ".repeat(6)
            );
            json!({"property": property, "value": {"kind": "length", "value": 1, "unit": "px"},
                "from": {"syntax": "stylesheet", "text": text, "location": location()}})
        })
        .collect()
}

fn element(id: &str, style: &Value, children: Vec<Value>) -> Value {
    json!({"kind": "element", "id": id, "tag": "div", "location": location(), "style": style,
        "children": children})
}

/// A run whose screens all show one page of `elements` elements.
pub fn model(screens: &[String], elements: usize) -> Value {
    let style = style();
    let children = (0..elements).map(|number| {
        let text = json!({"kind": "text", "id": format!("text{number}"), "location": location(),
            "parts": [{"kind": "literal", "value": format!("row {number}")}]});
        element(&format!("row{number}"), &style, vec![text])
    });
    let root = element("root", &json!([]), children.collect());
    let screens: Vec<_> = screens
        .iter()
        .map(|id| {
            json!({"id": id, "name": id, "component": "page", "origin": "syntax",
                "location": location()})
        })
        .collect();
    json!({"schemaVersion": 1, "extractor": {"name": "test", "version": "1"},
        "files": [{"path": "a.html", "language": "html", "sha256": "0".repeat(64)}],
        "components": [{"id": "page", "name": "page", "location": location(), "root": root}],
        "screens": screens})
}
