//! Windows App SDK 1.8 UIElement geometry. Keep omission separate from a
//! reset to the documented null RenderTransform. A transform's class,
//! including each child of a group, determines its legal member names.
//! https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.uielement.rendertransform
//! https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.media.media3d.perspectivetransform3d.depth
use super::F;
use crate::inputs::declarations::defining_rule;

fn receiver(owner: &F) -> bool {
    let Some(name) = owner.text() else {
        return false;
    };
    if matches!(name, "UIElement" | "Microsoft.UI.Xaml.UIElement") {
        return true;
    }
    let short = name
        .strip_prefix("Microsoft.UI.Xaml.Controls.")
        .or_else(|| name.strip_prefix("Controls."))
        .unwrap_or(name);
    !short.contains('.') && defining_rule(&format!("WinUI/Controls.{short}")).is_some()
}

fn perspective(v: &F) -> Option<F> {
    let mut out = F::object([]);
    for (key, item) in v.pairs() {
        let arg = item.field("value").unwrap_or(item);
        if item
            .pairs()
            .iter()
            .any(|(k, _)| !matches!(k.as_str(), "unit" | "value"))
        {
            return None;
        }
        let mut member = F::object([("value", arg.clone())]);
        match key.as_str() {
            "type"
                if !item.has("unit")
                    && matches!(
                        arg.text(),
                        Some(
                            "PerspectiveTransform3D"
                                | "Microsoft.UI.Xaml.Media.Media3D.PerspectiveTransform3D"
                        )
                    ) =>
            {
                member.put("value", F::Text("PerspectiveTransform3D".into()));
            }
            "Depth" | "OffsetX" | "OffsetY" => {
                if item.field("unit").is_some_and(|u| u.text() != Some("dp")) {
                    return None;
                }
                let x = arg.number()?;
                if key == "Depth" && x > 0. {
                    member.put("unit", F::Text("dp".into()));
                } else if key == "Depth" || x != 0. {
                    // This model path has a centered perspective origin.
                    return None;
                }
            }
            _ => return None,
        }
        out.put(key, member);
    }
    (out.has("type") && out.has("Depth")).then_some(out)
}

fn transform(v: &F, depth: usize) -> Option<F> {
    let name = v.string("type")?;
    let ty = name
        .strip_prefix("Microsoft.UI.Xaml.Media.")
        .unwrap_or(name);
    let fields: &[&str] = match ty {
        "RotateTransform" => &["Angle", "CenterX", "CenterY"],
        "ScaleTransform" => &["ScaleX", "ScaleY", "CenterX", "CenterY"],
        "SkewTransform" => &["AngleX", "AngleY", "CenterX", "CenterY"],
        "TranslateTransform" => &["X", "Y"],
        "CompositeTransform" => &[
            "ScaleX",
            "ScaleY",
            "CenterX",
            "CenterY",
            "SkewX",
            "SkewY",
            "Rotation",
            "TranslateX",
            "TranslateY",
        ],
        "MatrixTransform" => &["M11", "M12", "M21", "M22", "OffsetX", "OffsetY"],
        "TransformGroup" => &[],
        _ => return None,
    };
    let mut out = F::object([("type", F::Text(ty.into()))]);
    for (key, item) in v.pairs() {
        let member = match key.as_str() {
            "type" => continue,
            "Children" if ty == "TransformGroup" => children(item, depth + 1)?,
            "Matrix"
                if ty == "MatrixTransform"
                    && v.pairs().len() == 2
                    && item.pairs().len() == fields.len()
                    && fields.iter().all(|k| item.at(k).number().is_some()) =>
            {
                item.clone()
            }
            k if fields.contains(&k) && item.number().is_some() => item.clone(),
            _ => return None,
        };
        out.put(key, member);
    }
    (ty != "TransformGroup" || out.has("Children")).then_some(out)
}

fn children(v: &F, depth: usize) -> Option<F> {
    let F::List(items) = v else { return None };
    if items.len() > 64 || depth > 64 {
        return None;
    }
    items
        .iter()
        .map(|item| transform(item, depth))
        .collect::<Option<Vec<_>>>()
        .map(F::List)
}

fn normalize(key: &str, value: &F) -> Option<F> {
    match key {
        "Transform3D" => perspective(value),
        "RenderTransform" => match value {
            F::Null => Some(F::List(vec![])),
            F::List(_) => children(value, 0),
            F::Record(_) => transform(value, 0),
            F::Bool(_) | F::Text(_) | F::Number(_) => None,
        },
        _ => None,
    }
}

pub(in crate::inputs::bundles::desktop) fn prepare(fact: &mut F, key: &str) -> bool {
    if !matches!(key, "Transform3D" | "RenderTransform") {
        return false;
    }
    let member = fact
        .field("value")
        .filter(|_| fact.field("owner").is_none_or(receiver))
        .and_then(|v| normalize(key, v));
    if let Some(value) = member {
        fact.put("value", value);
    } else {
        fact.assign("value", None);
        fact.put(
            "problem",
            F::Text(format!(
                "Invalid or missing UIElement.{key} receiver or transform"
            )),
        );
    }
    true
}

#[cfg(test)]
mod tests;
