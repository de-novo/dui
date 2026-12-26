//! Only resolved, opaque gradients on a centre axis. The shared drawing
//! reader validates stop order, interpolation limits and the model output.
//! https://doc.qt.io/qt-6/qml-qtquick-gradient.html
//! https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.media.lineargradientbrush
use super::{Control, F, paint};

fn point(x: f64, y: f64) -> F {
    F::object([("x", F::numeric(x)), ("y", F::numeric(y))])
}

fn coordinates(v: &F) -> Option<F> {
    if v.pairs().len() != 2 {
        return None;
    }
    Some(point(v.at("X").number()?, v.at("Y").number()?))
}

fn axes(v: &F, qt: bool) -> Option<(F, F)> {
    if qt {
        if v.pairs()
            .iter()
            .any(|(k, _)| !matches!(k.as_str(), "orientation" | "stops" | "type"))
            || v.field("type")
                .is_some_and(|t| !matches!(t.text(), Some("Gradient" | "QtQuick.Gradient")))
        {
            return None;
        }
        // Gradient.Vertical is the documented initial orientation.
        return match v.field("orientation").map(F::text) {
            None | Some(Some("Gradient.Vertical")) => Some((point(0.5, 0.), point(0.5, 1.))),
            Some(Some("Gradient.Horizontal")) => Some((point(0., 0.5), point(1., 0.5))),
            _ => None,
        };
    }
    if !matches!(
        v.string("type"),
        Some("LinearGradientBrush" | "Microsoft.UI.Xaml.Media.LinearGradientBrush")
    ) || v.pairs().iter().any(|(k, _)| {
        !matches!(
            k.as_str(),
            "type"
                | "StartPoint"
                | "EndPoint"
                | "GradientStops"
                | "MappingMode"
                | "SpreadMethod"
                | "ColorInterpolationMode"
                | "Opacity"
        )
    }) || v.field("Opacity").is_some_and(|a| a.number() != Some(1.))
        || v.field("MappingMode")
            .is_some_and(|m| m.text() != Some("RelativeToBoundingBox"))
        || v.field("SpreadMethod")
            .is_some_and(|m| m.text() != Some("Pad"))
        || v.field("ColorInterpolationMode")
            .is_some_and(|m| m.text() != Some("SRgbLinearInterpolation"))
    {
        return None;
    }
    Some((
        coordinates(v.at("StartPoint"))?,
        coordinates(v.at("EndPoint"))?,
    ))
}

pub(super) fn read(v: &F, control: &Control<'_>) -> Option<F> {
    // The portable fact format also admits a resolved unit gradient.
    if v.has("colors") {
        crate::drawing::unit_gradient(v.to_json())?;
        return Some(v.clone());
    }
    let (begin, end) = axes(v, control.qt)?;
    let (list, position, ink) = if control.qt {
        ("stops", "position", "color")
    } else {
        ("GradientStops", "Offset", "Color")
    };
    let mut colors = vec![];
    let mut stops = vec![];
    for stop in v.at(list).items() {
        if stop.pairs().len() != 2 {
            return None;
        }
        stops.push(F::numeric(stop.at(position).number()?));
        colors.push(paint::stop(stop.at(ink), control)?);
    }
    let value = F::object([
        ("begin", begin),
        ("end", end),
        ("colors", F::List(colors)),
        ("stops", F::List(stops)),
    ]);
    crate::drawing::unit_gradient(value.to_json())?;
    Some(value)
}
