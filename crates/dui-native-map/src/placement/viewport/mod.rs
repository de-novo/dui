//! A scroll position or a measured viewport determines these values. The host
//! retains the source objects and looks up measurements only when needed.
use super::*;

mod carousel;
mod insets;
mod slivers;
#[cfg(test)]
mod tests;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    ScrollAxis,
    ScrollStart,
    ZeroOffset,
    PageEnds,
    FillRemaining,
    ShrinkingHeader,
    ClippedOverlap,
    CollapsingBackground,
    RestingBackground,
    MiddleTitle,
    ShrinkingRow,
    ColumnsByWidth,
    CrossOrder,
    SliverStack,
    CarouselItems,
    SafeArea,
    ViewLimits,
    Keyboard,
}

// A zero divisor must not turn an exceptional JS measurement into JSON null.
fn scalar(x: f64) -> F {
    if x.is_finite() {
        n(x)
    } else {
        text(js_text(x))
    }
}

fn axis(v: &F) -> Result<F> {
    let paths = v.at("paths").items();
    let axis = v
        .at("axes")
        .items()
        .iter()
        .find(|a| paths.contains(a.at("path")))
        .ok_or_else(|| {
            format!(
                "{} moves the content of a scroll view, and the facts do not include one",
                v.string("path").unwrap_or_default()
            )
        })?;
    Ok(if number(v.at("offset"), "offset")? == 0. {
        F::Null
    } else {
        axis.clone()
    })
}

fn scroll(v: &F) -> Result<F> {
    if v.string("direction") == Some("rtl") {
        return Err(
            "The content begins at the right, and the facts do not include its width".into(),
        );
    }
    let offset = number(v.at("offset"), "offset")?;
    let density = if v.string("density") == Some("-0") {
        -0.
    } else {
        number(v.at("density"), "density")?
    };
    let property = v.string("property").ok_or("Missing scroll property")?;
    let length = obj([
        ("kind", text("length")),
        ("value", scalar(six_decimals(offset / density))),
        ("unit", text("dp")),
    ]);
    Ok(obj([("property", text(property)), ("value", length)]))
}

fn anchor(v: &F) -> Result<F> {
    let side = if v.string("axis") == Some("horizontal") {
        "start"
    } else {
        "top"
    };
    let before = v
        .field(side)
        .map(|x| number(x, "padding"))
        .transpose()?
        .unwrap_or(0.);
    let room = number(v.at("share"), "anchor")? * number(v.at("viewport"), "viewport")? + before;
    Ok(obj([(side, dp(six_decimals(room)))]))
}

fn pages(v: &F) -> Result<F> {
    let share = number(v.at("share"), "viewportFraction")?;
    let room = dp(six_decimals(
        (1. - share) / 2. * number(v.at("viewport"), "viewport")?,
    ));
    let (a, b) = if v.string("axis") == Some("horizontal") {
        ("left", "right")
    } else {
        ("top", "bottom")
    };
    Ok(obj([(a, room.clone()), (b, room)]))
}

fn columns(v: &F) -> Result<F> {
    let width = number(v.at("width"), "width")?;
    let most = number(v.at("most"), "maxCrossAxisExtent")?;
    let gap = v
        .field("between")
        .map(|x| number(x, "crossAxisSpacing"))
        .transpose()?
        .unwrap_or(0.);
    let count = (width / (most + gap)).ceil();
    Ok(scalar(if count < 1. { 1. } else { count }))
}

pub(super) fn read(kind: Kind, v: &F) -> Result<F> {
    match kind {
        Kind::ScrollAxis => axis(v),
        Kind::ScrollStart => scroll(v),
        Kind::ZeroOffset => anchor(v),
        Kind::PageEnds => pages(v),
        Kind::FillRemaining => slivers::remaining(v),
        Kind::ShrinkingHeader => slivers::header(v),
        Kind::ClippedOverlap => slivers::clip(v),
        Kind::CollapsingBackground => slivers::background(v),
        Kind::RestingBackground => Ok(F::Bool(number(v.at("offset"), "offset")? <= 0.)),
        Kind::MiddleTitle => slivers::title(v),
        Kind::ShrinkingRow => slivers::row(v),
        Kind::ColumnsByWidth => columns(v),
        Kind::CrossOrder => match v.text() {
            Some("right") => Ok(text("ltr")),
            Some("left") => Ok(text("rtl")),
            _ => Err("It orders the rows of a view that scrolls sideways, and the model has no order for them".into()),
        },
        Kind::SliverStack => slivers::stack(v),
        Kind::CarouselItems => carousel::items(v),
        Kind::SafeArea => insets::safe_area(v),
        Kind::ViewLimits => insets::limits(v),
        Kind::Keyboard => insets::keyboard(v),
    }
}

// Keep one request bounded even when a measurement implies many children.
// The host can append the next group without changing source ownership.
fn batch(v: &F, count: f64, item: impl FnMut(usize) -> Option<F>) -> F {
    if count >= 4_294_967_296. {
        return obj([("invalidLength", F::Bool(true))]);
    }
    let start = val(v, "start") as usize;
    let end = start.saturating_add(256).min(count as usize);
    let mut result = obj([("items", F::List((start..end).filter_map(item).collect()))]);
    if end < count as usize {
        result.put("next", n(end as f64));
    }
    result
}
