//! WinUI 1.8 Thickness, CornerRadius and font values. A resolved struct
//! supplies all four members. Dotted observations can report one at a time.
//! https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.thickness
//! https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.cornerradius
//! https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.textblock.characterspacing
use super::{Control, F, field, insert, length, paint, unpack};

pub(super) fn members(value: &F, control: &Control<'_>) -> Option<F> {
    let mut out = F::object([]);
    for (key, arg) in value.pairs() {
        if key == "Background" {
            let (brush, None) = unpack(arg)? else {
                return None;
            };
            let brush = paint::resource(brush, control)?;
            let target = if matches!(
                brush.string("type"),
                Some("LinearGradientBrush" | "Microsoft.UI.Xaml.Media.LinearGradientBrush")
            ) {
                "Background.GradientStops"
            } else {
                "Background"
            };
            insert(&mut out, target, field(brush.clone()))?;
            continue;
        }
        let names = match key.as_str() {
            "Padding" | "Margin" | "BorderThickness" => ["Left", "Top", "Right", "Bottom"],
            "CornerRadius" => ["TopLeft", "TopRight", "BottomRight", "BottomLeft"],
            _ => {
                insert(&mut out, key, arg.clone())?;
                continue;
            }
        };
        let (record, unit) = unpack(arg)?;
        if record.number().is_some() {
            for name in names {
                insert(&mut out, &format!("{key}.{name}"), arg.clone())?;
            }
        } else {
            if unit.is_some() || record.pairs().len() != 4 {
                return None;
            }
            for name in names {
                insert(
                    &mut out,
                    &format!("{key}.{name}"),
                    record.field(name)?.clone(),
                )?;
            }
        }
    }
    if out.has("Background") && out.has("Background.GradientStops") {
        return None;
    }
    Some(out)
}

pub(super) fn tracking(v: &F, unit: Option<&str>) -> Option<F> {
    let n = v.number()?;
    let em = match unit {
        None if n.fract() == 0. && (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&n) => {
            n / 1000.
        }
        Some("em") => n,
        _ => return None,
    };
    Some(length(em, "em"))
}

pub(super) fn weight(v: &F) -> Option<F> {
    let n = if v.pairs().len() == 1 {
        v.at("Weight").number()?
    } else {
        v.number()?
    };
    (n.fract() == 0. && (1.0..=1000.).contains(&n)).then(|| F::numeric(n))
}

pub(super) fn family(v: &F) -> Option<F> {
    let name = if v.pairs().len() == 1 {
        v.string("Source")?
    } else {
        v.text()?
    };
    // Font URIs, composite families and fallbacks require resource resolution.
    (!name.trim().is_empty() && !name.contains(['#', '/', ':', ','])).then(|| F::Text(name.into()))
}

pub(super) fn keyword(key: &str, v: &F) -> Option<F> {
    let prefix = match key {
        "FontStyle" => "Windows.UI.Text.FontStyle",
        "TextWrapping" => "Microsoft.UI.Xaml.TextWrapping",
        "TextAlignment" => "Microsoft.UI.Xaml.TextAlignment",
        "Stretch" => "Microsoft.UI.Xaml.Media.Stretch",
        "Orientation" => "Microsoft.UI.Xaml.Controls.Orientation",
        _ => return None,
    };
    let value = v.text()?;
    let member = if let Some((ty, name)) = value.rsplit_once('.') {
        if ty != prefix && Some(ty) != prefix.rsplit('.').next() {
            return None;
        }
        name
    } else {
        value
    };
    Some(F::Text(member.into()))
}
