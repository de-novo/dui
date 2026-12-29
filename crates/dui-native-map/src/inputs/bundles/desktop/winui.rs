//! Public Microsoft.UI.Xaml.UIElement property values and dependency-property aliases.
//! https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.uielement
//! https://learn.microsoft.com/dotnet/api/system.numerics.matrix4x4
use super::F;
pub(super) mod geometry;

fn enumeration(v: &F, ty: &str, words: &[(u32, &str)]) -> Option<F> {
    let name = v.text().and_then(|s| {
        let short = s.strip_prefix("Microsoft.UI.Xaml.").unwrap_or(s);
        let short = if ty == "ElementCompositeMode" {
            short.strip_prefix("Media.").unwrap_or(short)
        } else {
            short
        };
        short.strip_prefix(ty)?.strip_prefix('.')
    });
    words.iter().find_map(|(number, word)| {
        (name == Some(*word) || v.number() == Some(f64::from(*number)))
            .then(|| F::Text((*word).into()))
    })
}

fn coordinates(value: &F, fields: &[&str], wrap: bool) -> Option<F> {
    if value.pairs().len() != fields.len() {
        return None;
    }
    let mut out = F::object([]);
    for key in fields {
        let number = F::numeric(value.at(key).number()?);
        out.put(
            &key.to_ascii_lowercase(),
            if wrap {
                F::object([("value", number)])
            } else {
                number
            },
        );
    }
    Some(out)
}

fn matrix(v: &F) -> Option<F> {
    if v.pairs().len() != 16 {
        return None;
    }
    // System.Numerics multiplies row vectors. M41..M43 are translation.
    let mut entries = Vec::with_capacity(16);
    for row in 1..=4 {
        for column in 1..=4 {
            entries.push(F::numeric(v.at(&format!("M{row}{column}")).number()?));
        }
    }
    Some(F::List(entries))
}

pub(super) fn normalize(key: &str, v: &F) -> Option<F> {
    match key {
        "Visibility" => enumeration(v, "Visibility", &[(0, "Visible"), (1, "Collapsed")]),
        "CompositeMode" => enumeration(
            v,
            "ElementCompositeMode",
            &[(0, "Inherit"), (1, "SourceOver"), (2, "MinBlend")],
        ),
        "HighContrastAdjustment" => enumeration(
            v,
            "ElementHighContrastAdjustment",
            &[
                (0, "None"),
                (0x8000_0000, "Application"),
                (u32::MAX, "Auto"),
            ],
        ),
        "RenderTransformOrigin" => coordinates(v, &["X", "Y"], true),
        "Translation" | "CenterPoint" | "Scale" | "RotationAxis" => {
            coordinates(v, &["X", "Y", "Z"], false)
        }
        "Clip"
            if matches!(
                v.string("type"),
                Some("RectangleGeometry" | "Microsoft.UI.Xaml.Media.RectangleGeometry")
            ) && v.pairs().len() == 2 =>
        {
            coordinates(v.at("Rect"), &["X", "Y", "Width", "Height"], false)
        }
        "TransformMatrix" => matrix(v),
        _ => None,
    }
}
