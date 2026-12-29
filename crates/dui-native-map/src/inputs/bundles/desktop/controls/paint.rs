//! Qt color and XAML solid brushes only. A theme key needs both a selected
//! dictionary and its resolved entry. Never substitute a system palette.
//! https://doc.qt.io/qt-6/qml-color.html
//! https://learn.microsoft.com/windows/apps/develop/platform/xaml/xaml-theme-resources
//! https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.media.solidcolorbrush
use super::{Control, F};

fn byte(v: &F) -> Option<u8> {
    let n = v.number()?;
    (n.fract() == 0. && (0.0..=255.).contains(&n)).then_some(n as u8)
}

fn hex(s: &str) -> Option<[u8; 4]> {
    let digits = s.strip_prefix('#')?;
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let at = digits.len() - 6;
    let get = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([
        get(at)?,
        get(at + 2)?,
        get(at + 4)?,
        if at == 2 { get(0)? } else { 255 },
    ])
}

fn bytes(v: &F, qt: bool) -> Option<[u8; 4]> {
    if let Some(s) = v.text() {
        return hex(s);
    }
    if let [r, g, b, a] = v.items() {
        return Some([byte(r)?, byte(g)?, byte(b)?, byte(a)?]);
    }
    if qt || v.pairs().len() != 4 {
        return None;
    }
    Some([
        byte(v.at("R"))?,
        byte(v.at("G"))?,
        byte(v.at("B"))?,
        byte(v.at("A"))?,
    ])
}

pub(super) fn resource<'a>(v: &'a F, control: &'a Control<'_>) -> Option<&'a F> {
    let v = if !control.qt && v.has("ThemeResource") {
        if v.pairs().len() != 1 {
            return None;
        }
        let key = v.string("ThemeResource")?;
        let theme = control.env.string("requestedTheme")?;
        if !matches!(theme, "Light" | "Dark") || key.is_empty() {
            return None;
        }
        let entry = control.env.at("themeDictionaries").at(theme).field(key)?;
        if entry.has("ThemeResource") || entry.has("value") {
            return None;
        }
        entry
    } else {
        v
    };
    Some(v)
}

fn channels(rgba: [u8; 4]) -> F {
    F::List(rgba.into_iter().map(|b| F::numeric(f64::from(b))).collect())
}

// GradientStop.Color has a color type even when the containing property
// accepts a brush. A SolidColorBrush is not a valid stop.
pub(super) fn stop(v: &F, control: &Control<'_>) -> Option<F> {
    bytes(resource(v, control)?, control.qt).map(channels)
}

pub(super) fn color(v: &F, control: &Control<'_>) -> Option<F> {
    let v = resource(v, control)?;
    let rgba = if !control.qt && v.has("type") {
        if !matches!(
            v.string("type")?,
            "SolidColorBrush" | "Microsoft.UI.Xaml.Media.SolidColorBrush"
        ) || v
            .pairs()
            .iter()
            .any(|(k, _)| !matches!(k.as_str(), "type" | "Color" | "Opacity"))
        {
            return None;
        }
        let mut rgba = bytes(v.at("Color"), false)?;
        if let Some(alpha) = v.field("Opacity") {
            let n = alpha.number().filter(|n| (0.0..=1.).contains(n))?;
            rgba[3] = (f64::from(rgba[3]) * n).round() as u8;
        }
        rgba
    } else {
        bytes(v, control.qt)?
    };
    Some(channels(rgba))
}
