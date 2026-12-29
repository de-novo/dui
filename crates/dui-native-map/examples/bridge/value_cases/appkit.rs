//! AppKit frames use native points. Preserve the shared tick declaration.
use super::*;
fn native(kind: &str, frame: [f64; 4], facts: &[Js], extra: Js) -> Js {
    framed(
        "AppKit.NSView.frame",
        text(kind),
        frame.map(numeric),
        list(facts),
        extra,
    )
}
fn slider(height: f64, facts: &[Js]) -> Js {
    let values = object([
        ("minValue", numeric(0.)),
        ("maxValue", numeric(100.)),
        ("doubleValue", numeric(25.)),
    ]);
    let root = native(
        "NSSlider",
        [0., 0., 160., height],
        facts,
        object([("values", values)]),
    );
    object([
        ("size", size(160., height)),
        ("tree", boolean(true)),
        ("root", root),
    ])
}
fn striped(height: f64, scene: &str, ground: Js) -> Js {
    let rows = [0., 24., 48.].map(|y| native("NSView", [0., y, 160., 24.], &[], NONE));
    let spacing = object([("width", dp(numeric(0.))), ("height", dp(numeric(0.)))]);
    let root = native(
        "NSTableView",
        [0., 0., 160., height],
        &[
            fact("AppKit.NSTableView.backgroundColor", ground),
            fact("AppKit.NSTableView.intercellSpacing", spacing),
            fact(
                "AppKit.NSTableView.usesAlternatingRowBackgroundColors",
                boolean(true),
            ),
        ],
        children(&rows),
    );
    object([
        ("size", size(160., height)),
        ("scenes", list(&[text(scene)])),
        ("limit", numeric(3.)),
        ("root", root),
    ])
}
fn cut(width: f64, limit: f64, blue: Js) -> Js {
    let font = object([
        ("pointSize", dp(numeric(17.))),
        ("familyName", wrap(text("Helvetica Neue"))),
    ]);
    let root = native(
        "NSAttributedString",
        [0., 0., width, 20.],
        &[
            fact("AppKit.NSControl.font", font),
            fact("AppKit.NSTextField.textColor", blue),
            fact("AppKit.NSTextField.maximumNumberOfLines", numeric(1.)),
            fact("AppKit.NSControl.lineBreakMode", text("byTruncatingTail")),
            fact(
                "AppKit.NSParagraphStyle.tighteningFactorForTruncation",
                numeric(limit),
            ),
        ],
        object([("text", text("Harbour lights at night"))]),
    );
    object([("size", size(width, 20.)), ("root", root)])
}
pub(super) fn cases(colors: Js) -> Js {
    let blue = colors.field("BLUE");
    let white = colors.field("WHITE");
    let marks = |n| fact("AppKit.NSSlider.numberOfTickMarks", numeric(n));
    let five = marks(5.);
    let tall = slider(24., &[]);
    store(
        tall,
        "gap",
        gap(text(
            "dui puts a slider at the top of a frame that is taller than it, and AppKit in the middle.",
        )),
    );
    object([
        ("slider-marks", slider(16., &[five])),
        (
            "slider-marks-above",
            slider(
                16.,
                &[
                    five,
                    fact("AppKit.NSSlider.tickMarkPosition", text("above")),
                ],
            ),
        ),
        ("slider-tall", tall),
        ("slider-marks-many", slider(16., &[marks(11.)])),
        ("table-stripes", striped(72., "light", white)),
        (
            "table-stripes-dark",
            striped(72., "dark", rgba([30, 30, 30, 255])),
        ),
        ("table-stripes-beyond", striped(132., "light", white)),
        ("text-tightened", cut(168., 0.2, blue)),
        ("text-not-tightened", cut(168., 0., blue)),
        ("text-before-space", cut(151., 0., blue)),
    ])
}
