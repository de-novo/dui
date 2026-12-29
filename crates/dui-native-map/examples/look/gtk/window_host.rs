use super::*;
use crate::gtk::window::{self, Frame};
use facts::{ink, node, paint, radius};
pub(super) fn frame(facts: Js, id: &str, above: Js, spec: Js) -> Result<Frame, String> {
    let line = spec.field("line");
    let inside = spec.field("inside");
    let ground = Js::object();
    ground.write("ground", inside);
    paint(facts, id, "frame.0.2", line, ground)?;
    paint(facts, id, "frame.1.2", inside, Js::UNDEFINED)?;
    ground.write("ground", Js::literal("$window"));
    paint(facts, id, "frame.2.2", line, ground)?;
    Ok(Frame {
        x: above.field("x").n(),
        y: above.field("y").n(),
        line: line.text(),
        inside: inside.text(),
    })
}
pub(super) fn build_window(f: Js, gtk: bool) -> Reply {
    let spec = bars::window_parts(f, gtk)?;
    if gtk {
        spec.write("bare", Js::TRUE)
    }
    app_window(f, spec)
}
fn app_window(facts: Js, spec: Js) -> Reply {
    let id = "window-plain";
    let above = node(
        facts,
        Js::literal(id),
        Js::literal("headerbar"),
        Js::num(0.),
    )?;
    plain(&frame(facts, id, above, spec)?.window(spec.field("bare").yes()))
}
pub(super) fn build_tooltip(f: Js, gtk: bool) -> Reply {
    let fill = Js::literal(if gtk { "#000000cc" } else { "#000006cc" });
    let scale = f.field("radiusScale");
    tooltip(f, fill, scale)
}
fn tooltip(facts: Js, fill: Js, scale: Js) -> Reply {
    let id = Js::literal("tooltip");
    let first = case(facts, id)?
        .field("parts")
        .field("labels")
        .at(Js::num(0.));
    let label = required(first, Js::literal("frame"))?;
    let wide = case(facts, Js::literal("tooltip-long"))?
        .field("geometry")
        .field("frame");
    paint(
        facts,
        "tooltip",
        "edge",
        Js::literal("#ffffff/0.1"),
        Js::UNDEFINED,
    )?;
    let corner = radius(facts, id, Js::literal("radius"), scale)?;
    paint(facts, "tooltip", "fill", fill, Js::UNDEFINED)?;
    ink(
        facts,
        id,
        Js::literal("label"),
        Js::literal("#ffffff"),
        Js::num(0.),
        Js::FALSE,
    )?;
    plain(&window::tooltip(
        wide.field("width").n(),
        label.field("x").n(),
        label.field("y").n(),
        corner.n(),
        &fill.text(),
    ))
}
