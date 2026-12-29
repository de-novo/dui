//! Geometry derived from SVG attributes and deterministic text. A parent
//! combines its children's transformed bounds in the parent's local space.
//! A missing bound must not create an apparently exact origin or size.
use super::{protocol::protocol, utf16};
use std::cell::Cell;

#[path = "measurement/fonts.rs"]
pub mod fonts;
#[path = "measurement/glyphs.rs"]
pub mod glyphs;
#[path = "measurement/path.rs"]
mod path;
#[path = "measurement/transform.rs"]
mod transform;

protocol! {
    CONTAINER=0, TEXT=1, LINE=2, RECT=3, CIRCLE=4, ELLIPSE=5, PATH=6, POINTS=7,
    ANCHOR_MIDDLE=1, ANCHOR_END=2, CENTRAL=4,
    ELEMENT_DEPTH=64, SPAN_DEPTH=32,
    DONE=0, FIRST_CHILD=1, DESCEND=2,
}

/// The host must read these attributes from each live element, in order.
pub const ATTRIBUTES: &[&[&str]] = &[
    &[],
    &[],
    &["x1", "y1", "x2", "y2"],
    &["x", "y", "width", "height"],
    &["cx", "cy", "r"],
    &["cx", "cy", "rx", "ry"],
    &["d"],
    &["points"],
];
pub const UNSUPPORTED: &str = "unsupported-svg-geometry";

fn space(ch: char) -> bool {
    (ch.is_whitespace() && ch != '\u{85}') || ch == '\u{feff}'
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Rect([f64; 4]);

impl Rect {
    fn point(x: f64, y: f64) -> Self {
        Self([x, y, 0., 0.])
    }
    fn valid(self) -> Option<Self> {
        self.0.into_iter().all(f64::is_finite).then_some(self)
    }
    fn union(self, right: Self) -> Self {
        let [x, y, w, h] = self.0;
        let [a, b, c, d] = right.0;
        let left = x.min(a);
        let top = y.min(b);
        Self([
            left,
            top,
            (x + w).max(a + c) - left,
            (y + h).max(b + d) - top,
        ])
    }
}

thread_local! {
    static OUTPUT: Cell<[f64; 4]> = const { Cell::new([0.; 4]) };
}

fn output(rect: Option<Rect>) -> *const f64 {
    let Some(rect) = rect.and_then(Rect::valid) else {
        return std::ptr::null();
    };
    OUTPUT.with(|v| {
        v.set(rect.0);
        v.as_ptr().cast()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_kind() -> u32 {
    utf16::read(|units| match String::from_utf16_lossy(units).as_ref() {
        "text" | "tspan" => TEXT,
        "line" => LINE,
        "rect" | "image" | "svg" => RECT,
        "circle" => CIRCLE,
        "ellipse" => ELLIPSE,
        "path" => PATH,
        "polygon" | "polyline" => POINTS,
        _ => CONTAINER,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_depth(depth: u32, span: bool) -> bool {
    if span {
        depth < SPAN_DEPTH
    } else {
        depth <= ELEMENT_DEPTH
    }
}

/// Only a chain of single tspan children supplies an unambiguous text
/// origin. A branching run must not read an arbitrary first child's style.
#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_span(children: u32, inspecting: bool) -> u32 {
    if children != 1 {
        DONE
    } else if !inspecting {
        FIRST_CHILD
    } else if utf16::read(|name| name.iter().copied().eq("tspan".encode_utf16())) {
        DESCEND
    } else {
        DONE
    }
}

/// A child tspan overrides only the attributes it supplies. In particular,
/// an explicit non-central baseline clears an ancestor's central baseline.
#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_alignment(parent: u32, baseline: bool, present: bool) -> u32 {
    if !present {
        return parent;
    }
    utf16::read(|units| {
        let is = |name: &str| units.iter().copied().eq(name.encode_utf16());
        if baseline {
            (parent & !CENTRAL) | if is("central") { CENTRAL } else { 0 }
        } else {
            let anchor = if is("middle") {
                ANCHOR_MIDDLE
            } else if is("end") {
                ANCHOR_END
            } else {
                0
            };
            (parent & CENTRAL) | anchor
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_number(fallback: f64) -> f64 {
    utf16::read(|units| path::prefix(&String::from_utf16_lossy(units)).unwrap_or(fallback))
}

fn shape(kind: u32, x: f64, y: f64, a: f64, b: f64) -> Option<Rect> {
    match kind {
        CONTAINER => Some(Rect::default()),
        LINE => Some(Rect([x.min(a), y.min(b), (a - x).abs(), (b - y).abs()])),
        RECT => Some(Rect([x, y, a.max(0.), b.max(0.)])),
        CIRCLE | ELLIPSE => {
            let ry = if kind == CIRCLE { a } else { b };
            (a >= 0. && ry >= 0.).then_some(Rect([x - a, y - ry, 2. * a, 2. * ry]))
        }
        PATH => utf16::read(|s| path::path(&String::from_utf16_lossy(s))),
        POINTS => utf16::read(|s| path::points(&String::from_utf16_lossy(s))),
        _ => None,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_shape(kind: u32, x: f64, y: f64, a: f64, b: f64) -> *const f64 {
    output(shape(kind, x, y, a, b))
}

fn text_rect(x: f64, y: f64, width: f64, font: f64, anchor: u32, central: bool) -> Rect {
    let height = font * 1.2;
    let shift = match anchor {
        ANCHOR_MIDDLE => width / 2.,
        ANCHOR_END => width,
        _ => 0.,
    };
    Rect([
        x - shift,
        y - if central { height / 2. } else { font },
        width,
        height,
    ])
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_text(
    x: f64,
    y: f64,
    width: f64,
    font: f64,
    alignment: u32,
) -> *const f64 {
    output(Some(text_rect(
        x,
        y,
        width,
        font,
        alignment & !CENTRAL,
        alignment & CENTRAL != 0,
    )))
}

/// The first child of a group establishes its origin. Merging it with
/// an artificial origin at (0, 0) could expand a translated group.
#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_child(
    have_parent: bool,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    a: f64,
    b: f64,
    c: f64,
    d: f64,
) -> *const f64 {
    let result = utf16::read(|s| {
        let child =
            transform::transform(&String::from_utf16_lossy(s), Rect([a, b, c, d]).valid()?)?;
        Some(if have_parent {
            Rect([x, y, w, h]).valid()?.union(child)
        } else {
            child
        })
    });
    output(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_geometry_has_no_pointer_to_a_prior_box() {
        utf16::write("path");
        assert_eq!(dui_svg_kind(), PATH);
        utf16::write("M1 2H3");
        assert!(!dui_svg_shape(PATH, 0., 0., 0., 0.).is_null());
        utf16::write("M1 2C3 4");
        assert!(dui_svg_shape(PATH, 0., 0., 0., 0.).is_null());
        assert!(dui_svg_shape(CIRCLE, 1., 2., -1., 0.).is_null());
        utf16::write("rotate(90)");
        assert!(!dui_svg_child(false, 0., 0., 0., 0., 0., 0., 10., 20.).is_null());
        assert!(dui_svg_child(true, 0., 0., 1., 2., 0., f64::NAN, 0., 1.).is_null());
        assert_eq!(ELEMENT_DEPTH, 64);
        assert_eq!(SPAN_DEPTH, 32);
        assert!(dui_svg_depth(ELEMENT_DEPTH, false));
        assert!(!dui_svg_depth(ELEMENT_DEPTH + 1, false));
        assert!(!dui_svg_depth(SPAN_DEPTH, true));
        assert_eq!(ATTRIBUTES[RECT as usize], ["x", "y", "width", "height"]);
        assert_eq!(UNSUPPORTED, "unsupported-svg-geometry");
        assert!(CODES.contains(&("PATH", PATH)));
    }

    #[test]
    fn only_a_single_tspan_extends_the_inherited_origin() {
        assert_eq!(dui_svg_span(0, false), DONE);
        assert_eq!(dui_svg_span(2, false), DONE);
        assert_eq!(dui_svg_span(1, false), FIRST_CHILD);
        for tag in ["", "text", "Tspan", "title"] {
            utf16::write(tag);
            assert_eq!(dui_svg_span(1, true), DONE);
        }
        utf16::write("tspan");
        assert_eq!(dui_svg_span(1, true), DESCEND);
        assert_eq!(dui_svg_span(2, true), DONE);
    }

    #[test]
    fn primitive_bounds_and_text_alignment_use_the_local_origin() {
        assert_eq!(
            shape(LINE, 4., -1., -3., 8.),
            Some(Rect([-3., -1., 7., 9.]))
        );
        assert_eq!(shape(RECT, 8., 9., -2., 3.), Some(Rect([8., 9., 0., 3.])));
        assert_eq!(shape(ELLIPSE, 5., 7., 2., 3.), Some(Rect([3., 4., 4., 6.])));
        assert_eq!(
            text_rect(5., 20., 8., 10., ANCHOR_MIDDLE, true),
            Rect([1., 14., 8., 12.])
        );
        assert!(!dui_svg_text(5., 20., 8., 10., ANCHOR_END).is_null());
        assert_eq!(OUTPUT.get(), [-3., 10., 8., 12.]);
    }

    #[test]
    fn first_child_establishes_the_box_and_later_children_expand_it() {
        utf16::write("translate(20,50)");
        assert!(!dui_svg_child(false, 0., 0., 0., 0., 1., 2., 3., 4.).is_null());
        assert_eq!(OUTPUT.get(), [21., 52., 3., 4.]);
        assert!(!dui_svg_child(true, 21., 52., 3., 4., -3., 6., 2., 1.).is_null());
        assert_eq!(OUTPUT.get(), [17., 52., 7., 5.]);
        utf16::write("invalid(2)");
        assert!(dui_svg_child(true, 21., 52., 3., 4., -3., 6., 2., 1.).is_null());
    }

    #[test]
    fn text_span_attributes_replace_each_independent_alignment() {
        utf16::write("middle");
        let align = dui_svg_alignment(0, false, true);
        assert_eq!(align, ANCHOR_MIDDLE);
        utf16::write("central");
        let align = dui_svg_alignment(align, true, true);
        assert_eq!(
            dui_svg_alignment(align, false, false),
            ANCHOR_MIDDLE | CENTRAL
        );
        utf16::write("end");
        let align = dui_svg_alignment(align, false, true);
        assert_eq!(align, ANCHOR_END | CENTRAL);
        utf16::write("auto");
        assert_eq!(dui_svg_alignment(align, true, true), ANCHOR_END);
    }
}
