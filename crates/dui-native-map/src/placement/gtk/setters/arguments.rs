//! Values of the resolved GTK 4 calls in desktop.v1.json. GTK distances
//! are integer logical pixels. Indexes, fractions and enums have no unit.
//! https://docs.gtk.org/gtk4/method.Widget.set_size_request.html
//! https://docs.gtk.org/gtk4/method.CellRenderer.set_fixed_size.html
//! https://docs.gtk.org/gtk4/method.CellRenderer.set_alignment.html
//! https://docs.gtk.org/gtk4/method.CellRenderer.set_padding.html
use super::*;

fn integer(v: &F, min: f64) -> Option<f64> {
    v.number()
        .filter(|n| n.fract() == 0. && (min..=f64::from(i32::MAX)).contains(n))
}

fn distance(key: &str, v: &F, unit: Option<&F>, reset: bool) -> Option<F> {
    if unit.is_some_and(|u| u.text() != Some("dp")) {
        return None;
    }
    let px = integer(v, if reset { -1. } else { 0. })?;
    let mut change = obj([("path", text(key)), ("value", n(px))]);
    if px >= 0. {
        change.put("unit", text("dp"));
    } else if unit.is_some() {
        return None;
    }
    Some(change)
}

fn fraction(v: &F) -> Option<F> {
    v.number().filter(|x| (0.0..=1.).contains(x)).map(n)
}

// Intermediate coordinates have no corresponding model keyword.
fn alignment(v: &F) -> Option<F> {
    v.number().filter(|x| matches!(*x, 0. | 0.5 | 1.)).map(n)
}

fn glyph(v: &F) -> Option<F> {
    let ch = if let Some(s) = v.text() {
        let mut chars = s.chars();
        let first = chars.next()?;
        if chars.next().is_some() {
            return None;
        }
        first
    } else {
        char::from_u32(integer(v, 1.)? as u32)?
    };
    (!ch.is_control()).then(|| text(ch.to_string()))
}

fn scalar(key: &str, defining: &str, v: &F) -> Option<F> {
    match defining {
        "Widget.visible"
        | "Widget.hexpand"
        | "Widget.vexpand"
        | "Entry.visibility"
        | "Label.wrap"
        | "Text.propagate-text-width"
        | "ColumnViewColumn.expand"
        | "Box.homogeneous"
        | "Grid.column-homogeneous"
        | "Grid.row-homogeneous"
        | "GraphicsOffload.black-background"
        | "Picture.can-shrink"
        | "Picture.keep-aspect-ratio"
        | "Picture.isolate-contents"
        | "TreeExpander.hide-expander"
        | "Paned.shrink-start-child"
        | "Paned.shrink-end-child" => match v.number() {
            Some(0.) => Some(F::Bool(false)),
            Some(1.) => Some(F::Bool(true)),
            None if matches!(v, F::Bool(_)) => Some(v.clone()),
            Some(_) | None => None,
        },
        "AspectFrame.xalign"
        | "AspectFrame.yalign"
        | "Editable.xalign"
        | "Label.xalign"
        | "Label.yalign"
        | "TreeViewColumn.alignment" => alignment(v),
        "Widget.opacity" => fraction(v),
        "AspectFrame.ratio" => v.number().filter(|x| x.is_finite() && *x > 0.).map(n),
        "Entry.invisible-char" => glyph(v),
        "Grid.baseline-row"
        | "GridLayout.baseline-row"
        | "GridLayoutChild.column"
        | "GridLayoutChild.row" => integer(v, 0.).map(n),
        "GridLayoutChild.column-span" | "GridLayoutChild.row-span" => integer(v, 1.).map(n),
        "Box.baseline-child" | "BoxLayout.baseline-child" | "Label.lines" => integer(v, -1.).map(n),
        _ => values::normalized(key, v),
    }
}

pub(super) fn single(fact: &F, key: &str, defining: &str) -> Option<F> {
    let v = fact.field("value")?;
    let unit = fact.field("unit");
    let name = defining.strip_prefix("GTK/")?;
    match name {
        // https://docs.gtk.org/gtk4/method.Paned.set_position.html
        "Paned.position" if unit.is_none() && integer(v, f64::from(i32::MIN))? < 0. => {
            Some(obj([("path", text(key)), ("clear", F::Bool(true))]))
        }
        "TextView.tabs" if unit.is_none() && *v == F::Null && key != "TextView.tabs" => {
            Some(obj([("path", text(key)), ("value", F::Null)]))
        }
        "CellRenderer.width"
        | "IconView.item-width"
        | "Image.pixel-size"
        | "TreeViewColumn.max-width"
        | "TreeViewColumn.min-width" => distance(key, v, unit, true),
        "Box.spacing"
        | "DrawingArea.content-height"
        | "DrawingArea.content-width"
        | "FlowBox.column-spacing"
        | "FlowBox.row-spacing"
        | "Grid.column-spacing"
        | "Grid.row-spacing"
        | "IconView.margin"
        | "Paned.position"
        | "TextView.indent"
        | "TextView.bottom-margin"
        | "TextView.left-margin"
        | "TextView.right-margin"
        | "TextView.top-margin"
        | "TextView.pixels-above-lines"
        | "TextView.pixels-below-lines"
        | "TextView.pixels-inside-wrap"
        | "Widget.margin-bottom"
        | "Widget.margin-end"
        | "Widget.margin-start"
        | "Widget.margin-top" => distance(key, v, unit, false),
        _ if unit.is_some() => None,
        _ => Some(obj([("path", text(key)), ("value", scalar(key, name, v)?)])),
    }
}

pub(super) fn pair(fact: &F, path: &str) -> Option<Vec<F>> {
    let args = fact.field("value")?;
    if fact.has("unit") || args.pairs().len() != 2 {
        return None;
    }
    let names = match path {
        "Widget.set_size_request" => [
            ("width", "Widget.width-request"),
            ("height", "Widget.height-request"),
        ],
        "CellRenderer.set_fixed_size" => [
            ("width", "CellRenderer.width"),
            ("height", "CellRenderer.height"),
        ],
        "CellRenderer.set_alignment" => [
            ("xalign", "CellRenderer.xalign"),
            ("yalign", "CellRenderer.yalign"),
        ],
        "CellRenderer.set_padding" => {
            [("xpad", "CellRenderer.xpad"), ("ypad", "CellRenderer.ypad")]
        }
        _ => return None,
    };
    names
        .into_iter()
        .map(|(arg, key)| {
            let field = args.field(arg)?;
            if field
                .pairs()
                .iter()
                .any(|(name, _)| !matches!(name.as_str(), "value" | "unit"))
            {
                return None;
            }
            let value = field.field("value").unwrap_or(field);
            let unit = field.field("unit");
            if path == "CellRenderer.set_alignment" {
                if unit.is_some() {
                    return None;
                }
                return Some(obj([("path", text(key)), ("value", alignment(value)?)]));
            }
            distance(key, value, unit, path != "CellRenderer.set_padding")
        })
        .collect()
}
