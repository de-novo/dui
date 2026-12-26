//! Collection layouts share the same geometry in UIKit and AppKit. Keep
//! fractional positions until the last step, including badge visibility.
use super::*;
mod anchors;
mod groups;
mod order;
pub(super) fn views(v: &F) -> Result<F> {
    order::views(v)
}
type Pair = [f64; 2];
const BEFORE: [&str; 2] = ["leading", "top"];
const AFTER: [&str; 2] = ["trailing", "bottom"];
#[derive(Clone, Copy, Default)]
struct Rect {
    at: Pair,
    size: Pair,
}
impl Rect {
    fn inner(self, args: &F, omit: Option<usize>) -> Self {
        let mut frame = self;
        let inset = args.at("contentInsets");
        for i in 0..2 {
            if Some(i) != omit {
                let by = val(inset, BEFORE[i]);
                frame.at[i] += by;
                frame.size[i] = (frame.size[i] - by - val(inset, AFTER[i])).max(0.);
            }
        }
        frame
    }
    fn end(self, i: usize) -> f64 {
        self.at[i] + self.size[i]
    }
    fn pixels(self, scale: f64) -> F {
        let pixel = |x: f64| {
            let v = x * scale;
            let rounded = if v - v.floor() >= 0.5 {
                v.ceil()
            } else {
                v.floor()
            };
            n(rounded / scale)
        };
        obj([
            ("x", pixel(self.at[0])),
            ("y", pixel(self.at[1])),
            ("width", pixel(self.size[0])),
            ("height", pixel(self.size[1])),
        ])
    }
}
fn args(node: &F) -> &F {
    node.at("arguments")
}
fn kind(node: &F) -> &str {
    last(node.string("type").unwrap_or_default())
}
fn size(node: &F, room: Pair) -> Result<Pair> {
    let dims = args(args(node).at("layoutSize"));
    let side = |k: &str| -> Result<f64> {
        let dim = dims.at(k);
        let q = args(dim)
            .at("_")
            .number()
            .ok_or("A size of the layout names no length")?;
        match kind(dim) {
            "estimated" => Err(
                "The layout asks each view for its own size, which only its content decides".into(),
            ),
            "absolute" => Ok(q),
            "fractionalHeight" => Ok(q * room[1]),
            _ => Ok(q * room[0]),
        }
    };
    Ok([side("widthDimension")?, side("heightDimension")?])
}
#[derive(Default)]
struct Piece<'a> {
    custom: bool,
    frame: Rect,
    outer: Option<Rect>,
    z: Option<&'a F>,
    name: Option<&'a F>,
    badges: &'a [F],
}
impl Piece<'_> {
    fn pixels(&self, scale: f64) -> F {
        let mut out = obj([]);
        if let Some(name) = self.name.filter(|x| x.text() != Some("") && **x != F::Null) {
            out.put("kind", name.clone());
        }
        out.put(
            "z",
            self.z
                .cloned()
                .unwrap_or_else(|| n(if self.outer.is_some() { 0. } else { 1. })),
        );
        out.put("frame", self.frame.pixels(scale));
        out
    }
    fn item(&self, whole: Pair, scale: f64) -> Result<F> {
        let mut out = self.pixels(scale);
        if self.outer.is_some() && !self.custom {
            out.assign("z", None);
        }
        let mut badges = vec![];
        for node in self.badges {
            let badge = anchors::badge(node, self.frame)?;
            if (0..2).all(|i| badge.frame.at[i] < whole[i] && badge.frame.end(i) > 0.) {
                badges.push(badge.pixels(scale));
            }
        }
        out.put("badges", F::List(badges));
        Ok(out)
    }
}
struct Part<'a> {
    items: Vec<Piece<'a>>,
    headers: Vec<Piece<'a>>,
    end: f64,
}
impl Part<'_> {
    fn shift(&mut self, i: usize, by: f64) {
        for piece in self.items.iter_mut().chain(&mut self.headers) {
            piece.frame.at[i] += by;
        }
    }
    fn pixels(&self, whole: Pair, scale: f64) -> Result<F> {
        let items = self
            .items
            .iter()
            .map(|p| p.item(whole, scale))
            .collect::<Result<_>>()?;
        Ok(obj([
            ("items", F::List(items)),
            (
                "headers",
                F::List(self.headers.iter().map(|p| p.pixels(scale)).collect()),
            ),
        ]))
    }
}
fn section(node: &F, start: f64, count: usize, view: Pair, i: usize) -> Result<Part<'_>> {
    if node == &F::Null {
        return Err("The layout names no section".into());
    }
    let a = args(node);
    let cross = 1 - i;
    if !a.at("decorationItems").items().is_empty() {
        return Err("The views behind a section are not measured".into());
    }
    let area = Rect {
        size: view,
        ..Rect::default()
    }
    .inner(a, Some(i));
    let inset = a.at("contentInsets");
    let top = start + val(inset, BEFORE[i]);
    let group = a.at("group");
    let (items, last_at) = if a.has("orthogonalScrollingBehavior")
        && last(a.string("orthogonalScrollingBehavior").unwrap_or_default()) != "none"
    {
        let mut room = view;
        room[i] -= val(inset, BEFORE[i]);
        room[i] -= val(inset, AFTER[i]);
        let extent = size(group, room)?;
        let mut turned = area;
        turned.at[i] = top;
        let centered = last(a.string("orthogonalScrollingBehavior").unwrap_or_default())
            == "groupPagingCentered";
        let first = area.at[cross]
            + if centered {
                (area.size[cross] - extent[cross]) / 2.
            } else {
                0.
            };
        let (items, _) = groups::sequence(a, turned, first, count, cross, extent)?;
        (items, top + if count > 0 { extent[i] } else { 0. })
    } else {
        groups::sequence(a, area, top, count, i, size(group, area.size)?)?
    };
    let end = last_at + val(inset, AFTER[i]);
    let mut content = if a.at("supplementariesFollowContentInsets") == &F::Bool(false) {
        Rect {
            size: view,
            ..Rect::default()
        }
    } else {
        area
    };
    content.at[i] = start;
    let container = content.size;
    content.size[i] = end - start;
    let (headers, by, end) = anchors::boundaries(a, content, container, i, end)?;
    let mut part = Part {
        items,
        headers,
        end,
    };
    part.shift(i, by);
    Ok(part)
}
pub(super) fn place(v: &F) -> Result<F> {
    let a = args(v.at("layout"));
    let config = a.at("configuration");
    let cfg = config.field("arguments").unwrap_or(config);
    let i = usize::from(last(cfg.string("scrollDirection").unwrap_or_default()) != "horizontal");
    let view = [val(v.at("view"), "width"), val(v.at("view"), "height")];
    let scale = val(v, "scale");
    let mut parts = vec![];
    let mut end = 0.;
    for (k, count) in v.at("counts").items().iter().enumerate() {
        let node = if let F::List(nodes) = a.at("sectionProvider") {
            nodes.get(k).unwrap_or(&F::Null)
        } else {
            a.at("section")
        };
        let start = end
            + if k > 0 {
                val(cfg, "interSectionSpacing")
            } else {
                0.
            };
        let part = section(node, start, val_count(count), view, i)?;
        end = part.end;
        parts.push(part);
    }
    let mut content = Rect {
        size: view,
        ..Rect::default()
    };
    content.size[i] = end;
    let (mut headers, by, end) = anchors::boundaries(cfg, content, view, i, end)?;
    let mut whole = view;
    whole[i] = end;
    for header in &mut headers {
        header.frame.at[i] += by;
    }
    let mut sections = vec![];
    for mut part in parts {
        part.shift(i, by);
        sections.push(part.pixels(whole, scale)?);
    }
    Ok(obj([
        ("sections", F::List(sections)),
        (
            "headers",
            F::List(headers.iter().map(|p| p.pixels(scale)).collect()),
        ),
    ]))
}
fn val_count(value: &F) -> usize {
    value.number().unwrap_or(0.) as usize
}
