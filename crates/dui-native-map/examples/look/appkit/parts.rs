//! What the AppKit builders share: styles for each control size, marks and boxes at their places,
//! and the texts of a control.
use super::*;

pub(super) const SIZES: [&str; 5] = builders::appkit::SIZES;

/// A place whose own corner the host names, in contrast to the frame of a case.
pub(super) fn place(own: &F) -> Read<Rect> {
    Ok(Rect {
        x: own.n("x")?,
        y: own.n("y")?,
        ..own.rect()?
    })
}
pub(super) fn cell<'a>(f: &'a Facts, id: &str) -> Read<&'a F> {
    Ok(f.of(id)?.at("cell"))
}
pub(super) fn title(f: &Facts, id: &str) -> Read<Rect> {
    place(cell(f, id)?.at("titleRect"))
}
pub(super) fn image(f: &Facts, id: &str) -> Read<Rect> {
    place(cell(f, id)?.at("imageRect"))
}
pub(super) fn cell_width(f: &Facts, id: &str) -> Read<f64> {
    cell(f, id)?.at("cellSize").n("width")
}
pub(super) fn font_size(f: &Facts, id: &str) -> Read<f64> {
    cell(f, id)?.at("font").n("pointSize")
}
pub(super) fn number(f: &Facts, id: &str, name: &str, scene: &str) -> Read<f64> {
    let found = f.probe_in(id, name, scene)?;
    found
        .number()
        .ok_or_else(|| format!("{id} has no number {name} in {scene}"))
}
/// A case of a control in a size and in further states.
pub(super) fn id(kind: &str, size: &str, states: &[&str]) -> String {
    let mut id = format!("{kind}-{size}");
    for state in states {
        id += "-";
        id += state;
    }
    id
}

/// The style of the regular size, and what each other size changes in it.
pub(super) struct Sized {
    pub regular: F,
    pub entries: Vec<F>,
}
pub(super) fn sized(style: impl Fn(&str) -> Read<F>) -> Read<Sized> {
    let regular = style("regular")?;
    let mut entries = Vec::new();
    for size in SIZES.into_iter().filter(|size| *size != "regular") {
        let own = style(size)?;
        let changed = own
            .pairs()
            .iter()
            .filter(|(key, value)| regular.field(key) != Some(value));
        let changed = F::Record(changed.cloned().collect());
        if !changed.pairs().is_empty() {
            entries.push(rule([only(size)], changed));
        }
    }
    Ok(Sized { regular, entries })
}
impl Sized {
    /// The entries under further conditions, which come first.
    pub fn under(&self, conditions: &[&str]) -> Vec<F> {
        under(conditions, &self.entries)
    }
}
pub(super) fn under(conditions: &[&str], entries: &[F]) -> Vec<F> {
    let add = |entry: &F| {
        rule(
            arr![Each(conditions.to_vec()), Each(entry.at("if"))],
            entry.at("style").clone(),
        )
    };
    entries.iter().map(add).collect()
}
/// The condition of a size.
pub(super) fn only(size: &str) -> String {
    let named = marks::size_name(size);
    if size != "regular" {
        return format!("size:{named}");
    }
    let others = SIZES.into_iter().filter(|size| *size != "regular");
    let others: Vec<_> = others.map(marks::size_name).collect();
    format!("!size:{}", others.join("|"))
}
/// The sizes that look like the regular one.
pub(super) fn plain<'a>(entries: impl IntoIterator<Item = &'a F>) -> Vec<String> {
    let entries: Vec<_> = entries.into_iter().collect();
    let names = SIZES.into_iter().map(marks::size_name);
    names
        .filter(|name| {
            let test = format!("size:{name}");
            !entries.iter().any(|entry| {
                let mut conditions = entry.at("if").items().iter();
                conditions.any(|one| one.text() == Some(&test))
            })
        })
        .collect()
}

pub(super) fn words(name: &str, slot: &str) -> F {
    obj! { name: name, style: obj! { whiteSpace: "nowrap" }, slot: slot }
}
/// A text that the user can choose a part of.
pub(super) fn selectable(part: F) -> F {
    let states = builders::appkit::SELECTION_STATES
        .map(|(state, key, color)| obj! { if: [state], selection: obj! { [key]: color } });
    obj! {
        _: part,
        selection: obj! { background: "$selectedText" },
        when: arr![Each(part.at("when")), Each(states)],
    }
}
pub(super) fn drawn(what: &str) -> F {
    note(&format!(
        "{what} is our own drawing from plain geometry at the measured box and stroke; the symbol AppKit draws has its own curves"
    ))
}
pub(super) fn when_drawn(conditions: impl Value, what: &str) -> F {
    obj! { if: conditions, _: drawn(what) }
}
/// A record with more entries at the end of one of its lists.
pub(super) fn extend(record: &mut F, key: &str, more: impl Value) {
    let list = arr![Each(record.at(key)), Each(more)];
    record.put(key, list);
}

/// The place of a mark, which goes to whole pixels: the glyph is drawn at the rest inside its box.
/// From the end of a control of this width, or from the place of what it stands in.
pub(super) fn placed(f: &Facts, name: &str, m: &F, shape: F, from: At) -> Read<F> {
    let own = place(m)?;
    let (x, y) = match from {
        At::Start(from) => (own.x - from.x, own.y - from.y),
        At::End(width) => (width - own.x - own.width, own.y),
    };
    let [x, width, before, after] = marks::whole(x, own.width);
    let [y, height, top, _] = marks::whole(y, own.height);
    let (side, left) = match from {
        At::Start(_) => ("left", before),
        At::End(_) => ("right", after),
    };
    let view = [-left, -top, width, height].map(|n| js_text(round(n)));
    let mut shape = shape;
    shape.put("viewBox", F::Text(view.join(" ")));
    f.draw(name, shape)?;
    Ok(obj! { position: "absolute", [side]: x, top: y, width: width, height: height })
}
#[derive(Clone, Copy)]
pub(super) enum At {
    Start(Rect),
    End(f64),
}

type Named<'a> = &'a dyn Fn(&str) -> String;
type Origin<'a> = &'a dyn Fn(&str) -> Read<Rect>;
/// A part that a control shows at its measured place in each size that has it.
pub(super) struct Part<'a> {
    pub name: &'a str,
    pub id: Named<'a>,
    pub probe: &'a str,
    pub at_end: bool,
    pub style: F,
    pub when: Vec<F>,
}
/// The same for a mark that is drawn.
pub(super) struct Mark<'a> {
    pub part: Part<'a>,
    pub draw: &'a dyn Fn(&F, &str) -> Read<F>,
    pub origin: Option<Origin<'a>>,
    pub conditions: &'a [&'a str],
}
impl Part<'_> {
    /// The sizes whose picture shows the part.
    fn shown(&self, f: &Facts) -> Read<Vec<&'static str>> {
        let mut shown = Vec::new();
        for size in SIZES {
            let id = (self.id)(size);
            if f.has(&id) && !matches!(f.seen(&id, self.probe, "light")?, F::Null) {
                shown.push(size);
            }
        }
        Ok(shown)
    }
}
pub(super) fn boxes(f: &Facts, part: Part) -> Read<Vec<F>> {
    let mut parts = Vec::new();
    for size in part.shown(f)? {
        let id = (part.id)(size);
        let m = f.probe(&id, part.probe)?;
        let own = place(&m)?;
        let side = if part.at_end {
            obj! { right: round(f.frame(&id)?.width - own.right()) }
        } else {
            obj! { left: own.x }
        };
        let style = obj! {
            position: "absolute", _: side, top: own.y, width: own.width, height: own.height,
            borderRadius: radius_of(&m)?, _: part.style,
        };
        parts.push(obj! { name: part.name, source: "measured", only: [only(size)], style: style, when: part.when.clone() });
    }
    Ok(parts)
}
pub(super) fn marked(f: &Facts, mark: Mark) -> Read<Vec<F>> {
    let part = &mark.part;
    let mut parts = Vec::new();
    for size in part.shown(f)? {
        let id = (part.id)(size);
        let m = f.probe(&id, part.probe)?;
        let glyph = format!("{}-{}", part.name, marks::size_name(size));
        let shape = (mark.draw)(&m, size)?;
        let from = if part.at_end {
            At::End(f.frame(&id)?.width)
        } else {
            At::Start(mark.origin.map_or(Ok(Rect::ZERO), |origin| origin(size))?)
        };
        let style = placed(f, &glyph, &m, shape, from)?;
        parts.push(obj! {
            name: part.name,
            source: "measured",
            only: arr![Each(mark.conditions.to_vec()), only(size)],
            glyph: &glyph,
            style: obj! { _: style, _: part.style },
            when: part.when.clone(),
        });
    }
    Ok(parts)
}

/// The radius of a filled box from the area it covers.
pub(super) fn radius(m: &F) -> Read<f64> {
    Ok(round(uncovered(m)?.sqrt()))
}
/// The same for a box that can cover all of its place.
pub(super) fn radius_of(m: &F) -> Read<f64> {
    Ok(round(uncovered(m)?.max(0.).sqrt()))
}
/// A corner with the radius r leaves (1 − π/4)r² of its place uncovered.
pub(super) fn uncovered(m: &F) -> Read<f64> {
    Ok((m.n("width")? * m.n("height")? - m.n("area")?) / (4. - std::f64::consts::PI))
}
/// A box that fills the one it stands in.
pub(super) fn cover() -> F {
    obj! { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 }
}
