//! The Web viewer's existing host supplies a CSS pixel width. This canvas
//! never draws, joins the document or receives an application family name.

use dui_layout::TextFont;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

thread_local! {
    static CONTEXT: Option<CanvasRenderingContext2d> = context();
}

fn context() -> Option<CanvasRenderingContext2d> {
    let canvas = web_sys::window()?
        .document()?
        .create_element("canvas")
        .ok()?
        .dyn_into::<HtmlCanvasElement>()
        .ok()?;
    canvas.get_context("2d").ok()??.dyn_into().ok()
}

pub(super) fn advance(text: &str, font: &TextFont, size: f32) -> Option<f32> {
    if !size.is_finite() || size <= 0.0 {
        return None;
    }
    CONTEXT.with(|ctx| {
        let ctx = ctx.as_ref()?;
        let slope = if font.italic { "italic " } else { "" };
        // Invalid assignments retain the last font. Reset it first so a
        // rejected size or weight cannot be mistaken for a successful one.
        ctx.set_font("10px serif");
        ctx.set_font(&format!("{slope}{} {size}px system-ui", font.weight));
        if !ctx.font().ends_with(" system-ui") {
            return None;
        }
        Some(ctx.measure_text(text).ok()?.width() as f32)
    })
}
