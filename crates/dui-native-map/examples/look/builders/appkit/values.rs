//! Geometry shared by AppKit controls which override only the dimensions
//! that differ from the regular size.
use super::*;
pub(super) mod forms;
pub(super) mod levels;
mod linear;
pub(super) mod marks;
mod motion;
pub(crate) mod options;
pub(super) use linear::slider;
mod progress;
mod scroll;
pub(super) mod segments;
pub(super) use scroll::build as scrollbar;

pub(super) use progress::{bar, plain_bar};

struct Sized {
    regular: F,
    entries: Vec<F>,
    changed: Vec<&'static str>,
}

pub(super) fn overlay(mut base: F, extra: &F) -> F {
    for (key, v) in extra.pairs() {
        base.put(key, v.clone())
    }
    base
}
fn sized(mut style: impl FnMut(&'static str) -> Read<F>) -> Read<Sized> {
    let regular = style("regular")?;
    let mut entries = Vec::new();
    let mut changed = Vec::new();
    for size in SIZES {
        if size == "regular" {
            continue;
        }
        let own = style(size)?;
        let mut delta = F::object([]);
        for (key, v) in own.pairs() {
            if regular.at(key) != v {
                delta.put(key, v.clone())
            }
        }
        if !delta.pairs().is_empty() {
            changed.push(size);
            entries.push(condition(
                &[&format!("size:{}", crate::marks::size_name(size))],
                delta,
            ))
        }
    }
    Ok(Sized {
        regular,
        entries,
        changed,
    })
}
fn plain(groups: &[&Sized]) -> F {
    F::List(
        SIZES
            .into_iter()
            .filter(|name| !groups.iter().any(|g| g.changed.contains(name)))
            .map(|name| text(&crate::marks::size_name(name)))
            .collect(),
    )
}
fn frame_style(height: &F) -> F {
    F::object([
        ("position", text("relative")),
        ("width", text("fill")),
        ("height", height.clone()),
    ])
}
fn hidden(geometry: &Sized) -> F {
    overlay(
        F::object([
            ("position", text("absolute")),
            ("left", number(0.)),
            ("right", number(0.)),
            ("overflow", text("hidden")),
        ]),
        &geometry.regular,
    )
}

// Occupied area can include ink from the bezel in either appearance.
fn shape_radius(f: &impl Measurements, id: &str) -> Read<f64> {
    let case = f.case(
        id,
        &["scenes/light/measured/shape", "scenes/dark/measured/shape"],
    )?;
    let radius = |scheme: &str| -> Read<f64> {
        let m = case
            .at("scenes")
            .at(scheme)
            .at("measured")
            .field("shape")
            .ok_or_else(|| format!("{id} has no shape in {scheme}"))?;
        let area = metric(m, "width")? * metric(m, "height")? - metric(m, "area")?;
        Ok((area.max(0.) / (4. - std::f64::consts::PI)).sqrt())
    };
    Ok(round(radius("light")?.min(radius("dark")?)))
}
fn only_size(size: &str) -> String {
    if size == "regular" {
        "!size:mini|small|large|extra-large".into()
    } else {
        format!("size:{}", crate::marks::size_name(size))
    }
}
fn prefixed(test: &str, group: Sized) -> Vec<F> {
    let mut out = vec![condition(&[test], group.regular)];
    for mut entry in group.entries {
        let mut tests = vec![text(test)];
        tests.extend_from_slice(entry.at("if").items());
        entry.put("if", F::List(tests));
        out.push(entry);
    }
    out
}
